package io.github.slatkin.mbv

import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.util.Log
import java.io.BufferedReader
import java.io.File
import java.io.IOException
import java.io.InputStreamReader
import java.io.OutputStream
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineName
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** The ctrl protocol version `mbv-ctrl` speaks (`CTRL_PROTOCOL_VERSION`). */
const val CTRL_PROTOCOL_VERSION: Int = 10

/** Ticks per second, the queue's runtime/position unit across the ctrl wire. */
const val TICKS_PER_SECOND: Long = 10_000_000L

/**
 * The connection lifecycle of a [CtrlClient], exposed as a `StateFlow`.
 */
sealed interface CtrlConnectionState {
    data object Disconnected : CtrlConnectionState
    data object Connecting : CtrlConnectionState
    data object Connected : CtrlConnectionState
}

/**
 * The daemon's `CtrlHello` handshake reply.
 */
data class CtrlHello(
    val protocolVersion: Int,
    val appVersion: String,
    val buildId: String,
    val wireId: String,
    val capabilities: List<String>,
) {
    /** Whether the daemon advertised `capability`. */
    fun supports(capability: String): Boolean = capability in capabilities

    companion object {
        fun fromJson(obj: JSONObject): CtrlHello = CtrlHello(
            protocolVersion = obj.optInt("protocol_version", 0),
            appVersion = obj.optString("app_version"),
            buildId = obj.optString("build_id"),
            wireId = obj.optString("wire_id"),
            capabilities = buildList {
                val list = obj.optJSONArray("capabilities") ?: return@buildList
                for (i in 0 until list.length()) add(list.optString(i))
            },
        )
    }
}

/** One mpv audio track: the mpv track id and its display label. */
data class AudioTrack(val id: Long, val label: String)

/** One mpv subtitle track: the mpv track id, its display label, and `forced`. */
data class SubTrack(val id: Long, val label: String, val forced: Boolean)

/**
 * The daemon's `PlayerStatus`: the playback position/state and the available
 * tracks the TV UI and `MediaSession` mirror. Field defaults follow
 * `PlayerStatus::default()` in `crates/mbv-ctrl/src/player.rs`.
 */
data class PlayerStatus(
    val positionTicks: Long,
    val runtimeTicks: Long,
    val paused: Boolean,
    val volume: Long,
    val volumeMax: Long,
    val currentIdx: Int,
    val queueLen: Int,
    val active: Boolean,
    val title: String,
    val artist: String,
    val album: String,
    val audioTracks: List<AudioTrack>,
    val subTracks: List<SubTrack>,
    val audioId: Long,
    val subId: Long,
    val muted: Boolean,
    val videoHeight: Long,
) {
    companion object {
        fun fromJson(obj: JSONObject): PlayerStatus {
            fun idLabelTracks(name: String): List<AudioTrack> = buildList {
                val arr = obj.optJSONArray(name) ?: return@buildList
                for (i in 0 until arr.length()) {
                    val entry = arr.optJSONArray(i) ?: continue
                    if (entry.length() >= 2) add(AudioTrack(entry.optLong(0), entry.optString(1)))
                }
            }
            val subs = buildList {
                val arr = obj.optJSONArray("sub_tracks") ?: return@buildList
                for (i in 0 until arr.length()) {
                    val entry = arr.optJSONArray(i) ?: continue
                    if (entry.length() >= 3) {
                        add(SubTrack(entry.optLong(0), entry.optString(1), entry.optBoolean(2)))
                    }
                }
            }
            return PlayerStatus(
                positionTicks = obj.optLong("position_ticks", 0),
                runtimeTicks = obj.optLong("runtime_ticks", 0),
                paused = obj.optBoolean("paused", false),
                volume = obj.optLong("volume", 100),
                volumeMax = obj.optLong("volume_max", 130),
                currentIdx = obj.optInt("current_idx", 0),
                queueLen = obj.optInt("queue_len", 0),
                active = obj.optBoolean("active", false),
                title = obj.optString("title"),
                artist = obj.optString("artist"),
                album = obj.optString("album"),
                audioTracks = idLabelTracks("audio_tracks"),
                subTracks = subs,
                audioId = obj.optLong("audio_id", 0),
                subId = obj.optLong("sub_id", 0),
                muted = obj.optBoolean("muted", false),
                videoHeight = obj.optLong("video_height", 0),
            )
        }
    }
}

/**
 * A provider-qualified queue item. The Rust wire shape is internally tagged
 * (`kind`) with flat per-provider fields, so the display fields are read
 * per kind; [raw] keeps the untouched payload for anything the typed fields
 * do not surface yet.
 */
data class QueueItem(
    val kind: String,
    val itemId: String,
    val title: String,
    val subtitle: String,
    val runtimeTicks: Long,
    val positionTicks: Long,
    val raw: JSONObject,
) {
    companion object {
        fun fromJson(obj: JSONObject): QueueItem {
            val kind = obj.optString("kind")
            val (id, title, subtitle, runtimeTicks, positionTicks) = when (kind) {
                "Emby" -> Quad(
                    obj.optString("id"),
                    obj.optString("name"),
                    obj.optString("artist"),
                    obj.optLong("runtime_ticks", 0),
                    obj.optLong("playback_position_ticks", 0),
                )
                "Feed" -> Quad(
                    obj.optString("guid"),
                    obj.optString("title"),
                    "",
                    obj.optLong("duration_ticks", 0),
                    obj.optLong("position_ticks", 0),
                )
                "Audiobookshelf" -> Quad(
                    obj.optString("library_item_id"),
                    obj.optString("title"),
                    obj.optString("show_title").ifEmpty { obj.optString("author") },
                    obj.optLong("duration_ticks", 0),
                    obj.optLong("position_ticks", 0),
                )
                "AudiobookshelfBook" -> Quad(
                    obj.optString("library_item_id"),
                    obj.optString("title"),
                    obj.optString("author"),
                    obj.optLong("duration_ticks", 0),
                    obj.optLong("position_ticks", 0),
                )
                "Twitch" -> Quad(obj.optString("url"), obj.optString("title"), "", 0, 0)
                "Subsonic" -> Quad(
                    obj.optString("track_id"),
                    obj.optString("title"),
                    obj.optString("artist"),
                    obj.optLong("duration_secs", 0) * TICKS_PER_SECOND,
                    0,
                )
                else -> Quad("", "", "", 0, 0)
            }
            return QueueItem(kind, id, title, subtitle, runtimeTicks, positionTicks, obj)
        }

        private data class Quad(
            val first: String,
            val second: String,
            val third: String,
            val fourth: Long,
            val fifth: Long,
        )
    }
}

/** One slot in the canonical queue: the owner-assigned identity plus its item. */
data class QueueSlot(val slotId: Long, val item: QueueItem) {
    companion object {
        fun fromJson(obj: JSONObject): QueueSlot = QueueSlot(
            slotId = obj.optLong("slot_id", 0),
            item = QueueItem.fromJson(obj.optJSONObject("item") ?: JSONObject()),
        )
    }
}

/**
 * The canonical queue as one `UnifiedQueueState` snapshot: the slots, the
 * active slot, the queue revision, the source tag, and the start slot.
 */
data class QueueSnapshot(
    val slots: List<QueueSlot>,
    val activeSlotId: Long?,
    val revision: Long,
    val sourceJson: String,
    val startSlotId: Long?,
)

/** The full queue state payload: the status and the snapshot travel together. */
data class QueueStateData(val status: PlayerStatus, val snapshot: QueueSnapshot)

/**
 * An inbound `CtrlEvent`. Unknown variants are surfaced as [CtrlEvent.Unknown]
 * and ignored, matching the daemon's own rule for events it does not know.
 */
sealed interface CtrlEvent {
    data class Hello(val hello: CtrlHello) : CtrlEvent
    data class UnifiedQueueState(val data: QueueStateData) : CtrlEvent
    data class StatusOnly(val status: PlayerStatus) : CtrlEvent
    data class Player(val event: PlayerEvent) : CtrlEvent
    data class CommandRejected(val reason: String) : CtrlEvent
    data class QueueOpResult(val op: Long, val outcome: QueueOpOutcome) : CtrlEvent
    data class Disconnected(val reason: String) : CtrlEvent
    data class Unknown(val tag: String) : CtrlEvent
}

/** The `Player`-shaped events the TV client reacts to. */
sealed interface PlayerEvent {
    data class TrackChanged(val slotId: Long) : PlayerEvent
    data class PausedChanged(val paused: Boolean) : PlayerEvent
    data class Stopped(
        val slotId: Long?,
        val positionTicks: Long,
        val played: Boolean,
        val error: String?,
    ) : PlayerEvent

    data class UnifiedQueueUpdated(val data: QueueStateData) : PlayerEvent
    data class CommandRejected(val reason: String) : PlayerEvent
    data class Unknown(val tag: String) : PlayerEvent
}

/** The outcome half of `CtrlEvent::QueueOpResult`. */
sealed interface QueueOpOutcome {
    data class Applied(val data: QueueStateData) : QueueOpOutcome
    data class Rejected(val reason: String) : QueueOpOutcome
}

/**
 * An outbound `CtrlCmd`. `toWire` returns the payload exactly as the daemon's
 * serde externally-tagged enum expects: a bare JSON string for unit variants
 * and a one-key object for the rest.
 */
sealed interface CtrlCmd {
    fun toWire(): Any

    companion object {
        /** The capabilities the TV client decodes and may receive events for. */
        val CLIENT_CAPABILITIES: List<String> = listOf(
            "queue-state",
            "play-items-start-idx",
            "status-only",
            "unified-queue",
            "answered-queue-ops",
            "abs-queue",
            "abs-book-queue",
            "subsonic-queue",
            "twitch-queue",
            "emby-person-images",
        )
    }
}

private fun tagged(tag: String, value: Any): JSONObject = JSONObject().put(tag, value)

/** `CtrlCmd::Hello` — the handshake every connection opens with. */
data class HelloCmd(
    val appVersion: String,
    val capabilities: List<String> = CtrlCmd.CLIENT_CAPABILITIES,
) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "Hello",
        JSONObject()
            .put("protocol_version", CTRL_PROTOCOL_VERSION)
            .put("app_version", appVersion)
            .put("build_id", "")
            .put("wire_id", "")
            .put("capabilities", JSONArray(capabilities)),
    )
}

/** A `CtrlCmd::PlayerCmd` transport command (`WireCommand` on the wire). */
sealed interface PlayerWireCommand {
    fun toWire(): Any

    data object TogglePause : PlayerWireCommand {
        override fun toWire(): String = "TogglePause"
    }

    data class SetVolume(val volume: Long) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("SetVolume", volume)
    }

    /** Relative seek, in seconds (may be negative). */
    data class Seek(val offsetSeconds: Double) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("Seek", offsetSeconds)
    }

    data class SeekAbsolute(val positionSeconds: Double) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("SeekAbsolute", positionSeconds)
    }

    data class SetAudio(val trackId: Long) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("SetAudio", trackId)
    }

    /** Selects a subtitle track; 0 turns subtitles off. */
    data class SetSub(val trackId: Long) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("SetSub", trackId)
    }

    data class SetMute(val muted: Boolean) : PlayerWireCommand {
        override fun toWire(): JSONObject = tagged("SetMute", muted)
    }
}

data class PlayerCmd(val cmd: PlayerWireCommand) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("PlayerCmd", cmd.toWire())
}

/** `CtrlCmd::Stop` — stop playback and clear the owner's slot-jump state. */
data object StopCmd : CtrlCmd {
    override fun toWire(): String = "Stop"
}

/** `CtrlCmd::RequestShutdown` — coordinated daemon shutdown, local Unix only. */
data object RequestShutdownCmd : CtrlCmd {
    override fun toWire(): String = "RequestShutdown"
}

/** A `CtrlCmd::PlaybackIntent` action that needs no `QueueSource` payload. */
sealed interface PlaybackIntentAction {
    fun toWire(): Any

    data object Stop : PlaybackIntentAction {
        override fun toWire(): String = "Stop"
    }

    data class SetPaused(val paused: Boolean) : PlaybackIntentAction {
        override fun toWire(): JSONObject = tagged("SetPaused", JSONObject().put("paused", paused))
    }

    data object Next : PlaybackIntentAction {
        override fun toWire(): String = "Next"
    }

    data object Previous : PlaybackIntentAction {
        override fun toWire(): String = "Previous"
    }
}

/**
 * `CtrlCmd::PlaybackIntent` — correlated playback control. The daemon answers
 * through `CtrlEvent::PlaybackIntent` and the confirmed `PlayerStatus`.
 */
data class PlaybackIntentCmd(
    val requestId: Long,
    val generation: Long,
    val action: PlaybackIntentAction,
) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "PlaybackIntent",
        JSONObject()
            .put("request_id", requestId)
            .put("generation", generation)
            .put("action", action.toWire()),
    )
}

/** Begin playback of an existing slot. */
data class UnifiedQueuePlaySlotCmd(val slotId: Long, val op: Long? = null) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueuePlaySlot", JSONObject().put("slot_id", slotId).putOp(op))
}

/** Remove the slot identified by [slotId]. */
data class UnifiedQueueRemoveSlotCmd(val slotId: Long, val op: Long? = null) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueueRemoveSlot", JSONObject().put("slot_id", slotId).putOp(op))
}

/** Remove every listed slot as one queue edit; unknown ids are skipped. */
data class UnifiedQueueRemoveSlotsCmd(val slotIds: List<Long>, val op: Long? = null) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "UnifiedQueueRemoveSlots",
        JSONObject().put("slot_ids", JSONArray(slotIds)).putOp(op),
    )
}

/** Move [slotId] to the ordinal destination [toIndex]. */
data class UnifiedQueueMoveSlotCmd(val slotId: Long, val toIndex: Int, val op: Long? = null) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "UnifiedQueueMoveSlot",
        JSONObject().put("slot_id", slotId).put("to_index", toIndex).putOp(op),
    )
}

/** Append queue items before [beforeSlotId], or to the tail when it is null. */
data class UnifiedQueueAppendCmd(
    val items: JSONArray,
    val beforeSlotId: Long? = null,
    val op: Long? = null,
) : CtrlCmd {
    override fun toWire(): JSONObject {
        val payload = JSONObject().put("items", items)
        if (beforeSlotId != null) payload.put("before", beforeSlotId)
        return tagged("UnifiedQueueAppend", payload.putOp(op))
    }
}

/** Clear all slots and stop playback. */
data object UnifiedQueueClearCmd : CtrlCmd {
    override fun toWire(): String = "UnifiedQueueClear"
}

/** Correlated form of the queue clear. */
data class UnifiedQueueClearOpCmd(val op: Long) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueueClearOp", JSONObject().put("op", op))
}

/** Refresh the owner's queue enrichment. */
data class UnifiedQueueRefreshCmd(val op: Long) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueueRefresh", JSONObject().put("op", op))
}

/**
 * Escape hatch for a `CtrlCmd` this API does not model yet: [payload] is a
 * one-key `JSONObject` in the daemon's externally-tagged shape, or a bare
 * string for a unit variant.
 */
data class RawCmd(val payload: Any) : CtrlCmd {
    override fun toWire(): Any = payload
}

private fun JSONObject.putOp(op: Long?): JSONObject {
    if (op != null) put("op", op)
    return this
}

private fun parseQueueStateData(obj: JSONObject): QueueStateData {
    val slots = buildList {
        val arr = obj.optJSONArray("slots") ?: return@buildList
        for (i in 0 until arr.length()) {
            val slot = arr.optJSONObject(i) ?: continue
            add(QueueSlot.fromJson(slot))
        }
    }
    val snapshot = QueueSnapshot(
        slots = slots,
        activeSlotId = if (obj.isNull("active_slot")) null else obj.optLong("active_slot", 0),
        revision = obj.optLong("revision", 0),
        sourceJson = obj.opt("source")?.toString().orEmpty(),
        startSlotId = if (obj.isNull("start_slot")) null else obj.optLong("start_slot", 0),
    )
    return QueueStateData(
        status = PlayerStatus.fromJson(obj.optJSONObject("status") ?: JSONObject()),
        snapshot = snapshot,
    )
}

private fun parsePlayerEvent(obj: JSONObject): PlayerEvent {
    val tag = obj.keys().next() ?: return PlayerEvent.Unknown("")
    return when (tag) {
        "TrackChanged" -> PlayerEvent.TrackChanged(obj.getJSONObject(tag).optLong("slot_id", 0))
        "PausedChanged" -> PlayerEvent.PausedChanged(obj.getBoolean(tag))
        "Stopped" -> {
            val data = obj.getJSONObject(tag)
            PlayerEvent.Stopped(
                slotId = if (data.isNull("slot_id")) null else data.optLong("slot_id", 0),
                positionTicks = data.optLong("position_ticks", 0),
                played = data.optBoolean("played", false),
                error = if (data.isNull("error")) null else data.optString("error"),
            )
        }
        "UnifiedQueueUpdated" -> PlayerEvent.UnifiedQueueUpdated(parseQueueStateData(obj.getJSONObject(tag)))
        "CommandRejected" -> PlayerEvent.CommandRejected(obj.getString(tag))
        else -> PlayerEvent.Unknown(tag)
    }
}

private fun parseQueueOpOutcome(obj: JSONObject): QueueOpOutcome {
    val tag = obj.keys().next() ?: return QueueOpOutcome.Rejected("empty outcome")
    return when (tag) {
        "Applied" -> QueueOpOutcome.Applied(parseQueueStateData(obj.getJSONObject(tag)))
        else -> QueueOpOutcome.Rejected(if (obj.isNull(tag)) "" else obj.optString(tag))
    }
}

private fun parseEvent(line: String): CtrlEvent {
    if (!line.startsWith("{")) return CtrlEvent.Unknown(line.trim('"'))
    val obj = JSONObject(line)
    val tag = obj.keys().next() ?: return CtrlEvent.Unknown(line)
    return when (tag) {
        "Hello" -> CtrlEvent.Hello(CtrlHello.fromJson(obj.getJSONObject(tag)))
        "UnifiedQueueState" -> CtrlEvent.UnifiedQueueState(parseQueueStateData(obj.getJSONObject(tag)))
        "StatusOnly" -> CtrlEvent.StatusOnly(PlayerStatus.fromJson(obj.getJSONObject(tag)))
        "Player" -> CtrlEvent.Player(parsePlayerEvent(obj.getJSONObject(tag)))
        "CommandRejected" -> CtrlEvent.CommandRejected(obj.getString(tag))
        "QueueOpResult" -> {
            val data = obj.getJSONObject(tag)
            CtrlEvent.QueueOpResult(
                op = data.optLong("op", 0),
                outcome = parseQueueOpOutcome(data.optJSONObject("outcome") ?: JSONObject()),
            )
        }
        "Disconnected" -> CtrlEvent.Disconnected(
            obj.getJSONObject(tag).optString("reason"),
        )
        else -> CtrlEvent.Unknown(tag)
    }
}

/**
 * The Android TV Client's `mbvd` ctrl connection (design D6): one
 * `android.net.LocalSocket` to the daemon's local Unix ctrl socket
 * (`filesDir/run/mbv-ctrl.sock`), newline-delimited JSON in both directions.
 *
 * A background connection loop owns the socket: it connects, sends the
 * `CtrlCmd::Hello` handshake, and folds every inbound `CtrlEvent` line into
 * the StateFlows below — the canonical queue, the active slot, and the
 * playback position/state/tracks — so the UI and `MediaSession` observe
 * daemon-pushed state with zero polling. Mutations go the other way through
 * [send] and [sendAsync], callable from both the UI and `MediaSession`
 * callbacks.
 */
class CtrlClient(
    private val socketFile: File,
    private val appVersion: String,
) : AutoCloseable {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + CoroutineName("mbv-ctrl"))
    private val sendMutex = Mutex()
    private var socket: LocalSocket? = null
    private var output: OutputStream? = null

    private val _connectionState =
        MutableStateFlow<CtrlConnectionState>(CtrlConnectionState.Disconnected)
    val connectionState: StateFlow<CtrlConnectionState> = _connectionState.asStateFlow()

    private val _hello = MutableStateFlow<CtrlHello?>(null)
    val hello: StateFlow<CtrlHello?> = _hello.asStateFlow()

    private val _status = MutableStateFlow<PlayerStatus?>(null)
    val status: StateFlow<PlayerStatus?> = _status.asStateFlow()

    private val _activeSlotId = MutableStateFlow<Long?>(null)
    val activeSlotId: StateFlow<Long?> = _activeSlotId.asStateFlow()

    private val _queue = MutableStateFlow<List<QueueSlot>>(emptyList())
    val queue: StateFlow<List<QueueSlot>> = _queue.asStateFlow()

    private val _queueRevision = MutableStateFlow<Long?>(null)
    val queueRevision: StateFlow<Long?> = _queueRevision.asStateFlow()

    private val _lastQueueOpResult = MutableStateFlow<CtrlEvent.QueueOpResult?>(null)
    val lastQueueOpResult: StateFlow<CtrlEvent.QueueOpResult?> = _lastQueueOpResult.asStateFlow()

    /** Starts the connection loop; safe to call once per client. */
    fun start() {
        scope.launch { runConnectionLoop() }
    }

    /**
     * Sends one `CtrlCmd` mutation on the ctrl socket. Suspends until the
     * line is written; throws [IOException] when the socket is not connected.
     */
    suspend fun send(cmd: CtrlCmd) {
        val line = when (val payload = cmd.toWire()) {
            is String -> payload
            else -> payload.toString()
        }
        sendMutex.withLock {
            val stream = output ?: throw IOException("ctrl socket is not connected")
            stream.write((line + "\n").toByteArray(Charsets.UTF_8))
            stream.flush()
        }
    }

    /**
     * Fire-and-forget [send] for callers without a suspend context, such as
     * the `MediaSession` callback threads: failures are logged, never thrown.
     */
    fun sendAsync(cmd: CtrlCmd) {
        scope.launch {
            try {
                send(cmd)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                Log.w(TAG, "ctrl send failed", error)
            }
        }
    }

    override fun close() {
        scope.cancel()
        // Closing the socket unblocks the connection loop's blocked read.
        closeSocket()
    }

    private suspend fun runConnectionLoop() {
        while (currentCoroutineContext().isActive) {
            try {
                _connectionState.value = CtrlConnectionState.Connecting
                val socket = LocalSocket()
                socket.connect(
                    LocalSocketAddress(socketFile.absolutePath, LocalSocketAddress.Namespace.FILESYSTEM),
                )
                this.socket = socket
                output = socket.outputStream
                send(HelloCmd(appVersion = appVersion))
                _connectionState.value = CtrlConnectionState.Connected
                readEvents(socket)
                Log.w(TAG, "ctrl socket closed by the daemon")
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                Log.w(TAG, "ctrl connection failed; retrying", error)
            }
            closeSocket()
            _connectionState.value = CtrlConnectionState.Disconnected
            delay(RECONNECT_DELAY_MS)
        }
    }

    private suspend fun readEvents(socket: LocalSocket) {
        val reader = BufferedReader(InputStreamReader(socket.inputStream, Charsets.UTF_8))
        while (currentCoroutineContext().isActive) {
            val line = reader.readLine() ?: return
            if (line.isBlank()) continue
            try {
                onEvent(parseEvent(line))
            } catch (error: JSONException) {
                Log.w(TAG, "unparsable ctrl line: $line", error)
            }
        }
    }

    private fun onEvent(event: CtrlEvent) {
        when (event) {
            is CtrlEvent.Hello -> _hello.value = event.hello
            is CtrlEvent.UnifiedQueueState -> adoptQueueState(event.data)
            is CtrlEvent.StatusOnly -> _status.value = event.status
            is CtrlEvent.Player -> onPlayerEvent(event.event)
            is CtrlEvent.QueueOpResult -> _lastQueueOpResult.value = event
            is CtrlEvent.CommandRejected -> Log.w(TAG, "command rejected: ${event.reason}")
            is CtrlEvent.Disconnected -> Log.i(TAG, "daemon disconnected this client: ${event.reason}")
            is CtrlEvent.Unknown -> Log.d(TAG, "unhandled ctrl event: ${event.tag}")
        }
    }

    private fun onPlayerEvent(event: PlayerEvent) {
        when (event) {
            is PlayerEvent.TrackChanged -> _activeSlotId.value = event.slotId
            is PlayerEvent.PausedChanged -> _status.value = _status.value?.copy(paused = event.paused)
            is PlayerEvent.Stopped -> _activeSlotId.value = null
            is PlayerEvent.UnifiedQueueUpdated -> adoptQueueState(event.data)
            is PlayerEvent.CommandRejected -> Log.w(TAG, "player command rejected: ${event.reason}")
            is PlayerEvent.Unknown -> Log.d(TAG, "unhandled player event: ${event.tag}")
        }
    }

    private fun adoptQueueState(data: QueueStateData) {
        _status.value = data.status
        _activeSlotId.value = data.snapshot.activeSlotId
        _queue.value = data.snapshot.slots
        _queueRevision.value = data.snapshot.revision
    }

    private fun closeSocket() {
        val socket = socket
        this.socket = null
        output = null
        try {
            socket?.close()
        } catch (error: IOException) {
            Log.w(TAG, "ctrl socket close failed", error)
        }
    }

    companion object {
        private const val TAG = "mbv"
        private const val RUN_DIR = "run"
        private const val SOCKET_NAME = "mbv-ctrl.sock"
        private const val RECONNECT_DELAY_MS = 1_000L

        /**
         * The daemon's local Unix ctrl socket under the app's runtime dir,
         * matching `MpvService`'s run dir and `mbv-config`'s
         * `ctrl_socket_path` (`<runtime_dir>/mbv-ctrl.sock`).
         */
        fun socketFileFor(filesDir: File): File = File(File(filesDir, RUN_DIR), SOCKET_NAME)
    }
}
