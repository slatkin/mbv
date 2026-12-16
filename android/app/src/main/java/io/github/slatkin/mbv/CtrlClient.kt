package io.github.slatkin.mbv

import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.util.Log
import java.io.BufferedReader
import java.io.File
import java.io.IOException
import java.io.InputStreamReader
import java.io.OutputStream
import java.util.concurrent.atomic.AtomicLong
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
    data class Incompatible(val message: String) : CtrlConnectionState
}

/**
 * The parts of the daemon's `PlayerStatus` the TV UI mirrors. Other fields are
 * not read, so an unchanged value does not recompose the UI on each tick.
 */
data class PlayerStatus(
    val active: Boolean,
    val paused: Boolean = false,
    val videoHeight: Long = 0,
    val videoIsImage: Boolean = false,
    val sequenceGeneration: Long = 0,
) {
    companion object {
        fun fromJson(obj: JSONObject): PlayerStatus = PlayerStatus(
            active = obj.optBoolean("active", false),
            paused = obj.optBoolean("paused", false),
            videoHeight = obj.optLong("video_height", 0),
            videoIsImage = obj.optBoolean("video_is_image", false),
            sequenceGeneration = obj.optLong("sequence_generation", 0),
        )
    }
}

/**
 * The display fields of a provider-qualified queue item. The Rust wire shape
 * is internally tagged (`kind`) with flat per-provider fields, so they are
 * read per kind.
 */
data class QueueItem(val title: String, val subtitle: String, val runtimeTicks: Long) {
    companion object {
        fun fromJson(obj: JSONObject): QueueItem {
            val title = obj.optString("title")
            val duration = obj.optLong("duration_ticks", 0)
            return when (obj.optString("kind")) {
                "Emby" -> QueueItem(
                    obj.optString("name"),
                    obj.optString("artist"),
                    obj.optLong("runtime_ticks", 0),
                )
                "Feed" -> QueueItem(title, "", duration)
                "Audiobookshelf" -> QueueItem(
                    title,
                    obj.optString("show_title").ifEmpty { obj.optString("author") },
                    duration,
                )
                "AudiobookshelfBook" -> QueueItem(title, obj.optString("author"), duration)
                "Twitch" -> QueueItem(title, "", 0)
                "Subsonic" -> QueueItem(
                    title,
                    obj.optString("artist"),
                    obj.optLong("duration_secs", 0) * TICKS_PER_SECOND,
                )
                else -> QueueItem("", "", 0)
            }
        }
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

/** The queue state payload: the status, the slots, and the active slot. */
data class QueueStateData(
    val status: PlayerStatus,
    val slots: List<QueueSlot>,
    val activeSlotId: Long?,
)

/**
 * An inbound `CtrlEvent`. Unknown variants are surfaced as [CtrlEvent.Unknown]
 * and ignored, matching the daemon's own rule for events it does not know.
 */
sealed interface CtrlEvent {
    data class Hello(val protocolVersion: Int) : CtrlEvent
    data class UnifiedQueueState(val data: QueueStateData) : CtrlEvent
    data class StatusOnly(val status: PlayerStatus) : CtrlEvent
    data class Player(val event: PlayerEvent) : CtrlEvent
    data class CommandRejected(val reason: String) : CtrlEvent
    data class Disconnected(val reason: String) : CtrlEvent
    data class Unknown(val tag: String) : CtrlEvent
}

/** The `Player`-shaped events the TV client reacts to. */
sealed interface PlayerEvent {
    data class TrackChanged(val slotId: Long) : PlayerEvent
    data object Stopped : PlayerEvent
    data class UnifiedQueueUpdated(val data: QueueStateData) : PlayerEvent
    data class CommandRejected(val reason: String) : PlayerEvent
    data class Unknown(val tag: String) : PlayerEvent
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
data class HelloCmd(val appVersion: String) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "Hello",
        JSONObject()
            .put("protocol_version", CTRL_PROTOCOL_VERSION)
            .put("app_version", appVersion)
            .put("build_id", "")
            .put("wire_id", "")
            .put("capabilities", JSONArray(CtrlCmd.CLIENT_CAPABILITIES)),
    )
}

/** Begin playback of an existing slot. */
data class UnifiedQueuePlaySlotCmd(val slotId: Long) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueuePlaySlot", JSONObject().put("slot_id", slotId))
}

/** Remove the slot identified by [slotId]. */
data class UnifiedQueueRemoveSlotCmd(val slotId: Long) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("UnifiedQueueRemoveSlot", JSONObject().put("slot_id", slotId))
}

/** Clear all slots and stop playback. */
data object UnifiedQueueClearCmd : CtrlCmd {
    override fun toWire(): String = "UnifiedQueueClear"
}

/** A `PlaybackIntent` transport action the Player owner resolves. */
sealed interface PlaybackAction {
    fun toWire(): Any

    data class SetPaused(val paused: Boolean) : PlaybackAction {
        override fun toWire(): JSONObject = tagged("SetPaused", JSONObject().put("paused", paused))
    }

    data object Stop : PlaybackAction {
        override fun toWire(): String = "Stop"
    }

    data object Next : PlaybackAction {
        override fun toWire(): String = "Next"
    }

    data object Previous : PlaybackAction {
        override fun toWire(): String = "Previous"
    }
}

/** `CtrlCmd::PlaybackIntent`: correlated transport control. */
data class PlaybackIntentCmd(val requestId: Long, val action: PlaybackAction) : CtrlCmd {
    override fun toWire(): JSONObject = tagged(
        "PlaybackIntent",
        JSONObject()
            .put("request_id", requestId)
            .put("generation", requestId)
            .put("action", action.toWire()),
    )
}

/** Seek the active item to [positionSeconds]. */
data class SeekAbsoluteCmd(val positionSeconds: Double) : CtrlCmd {
    override fun toWire(): JSONObject = tagged("PlayerCmd", tagged("SeekAbsolute", positionSeconds))
}

private fun parseQueueStateData(obj: JSONObject): QueueStateData {
    val slots = buildList {
        val arr = obj.optJSONArray("slots") ?: return@buildList
        for (i in 0 until arr.length()) {
            val slot = arr.optJSONObject(i) ?: continue
            add(QueueSlot.fromJson(slot))
        }
    }
    return QueueStateData(
        status = PlayerStatus.fromJson(obj.optJSONObject("status") ?: JSONObject()),
        slots = slots,
        activeSlotId = if (obj.isNull("active_slot")) null else obj.optLong("active_slot", 0),
    )
}

private fun parsePlayerEvent(obj: JSONObject): PlayerEvent {
    val tag = obj.keys().next() ?: return PlayerEvent.Unknown("")
    return when (tag) {
        "TrackChanged" -> PlayerEvent.TrackChanged(obj.getJSONObject(tag).optLong("slot_id", 0))
        "Stopped" -> PlayerEvent.Stopped
        "UnifiedQueueUpdated" -> PlayerEvent.UnifiedQueueUpdated(parseQueueStateData(obj.getJSONObject(tag)))
        "CommandRejected" -> PlayerEvent.CommandRejected(obj.getString(tag))
        else -> PlayerEvent.Unknown(tag)
    }
}

private fun parseEvent(line: String): CtrlEvent {
    if (!line.startsWith("{")) return CtrlEvent.Unknown(line.trim('"'))
    val obj = JSONObject(line)
    val tag = obj.keys().next() ?: return CtrlEvent.Unknown(line)
    return when (tag) {
        "Hello" -> CtrlEvent.Hello(obj.getJSONObject(tag).optInt("protocol_version", -1))
        "UnifiedQueueState" -> CtrlEvent.UnifiedQueueState(parseQueueStateData(obj.getJSONObject(tag)))
        "StatusOnly" -> CtrlEvent.StatusOnly(PlayerStatus.fromJson(obj.getJSONObject(tag)))
        "Player" -> CtrlEvent.Player(parsePlayerEvent(obj.getJSONObject(tag)))
        "CommandRejected" -> CtrlEvent.CommandRejected(obj.getString(tag))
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
 * [send] and [sendAsync].
 */
class CtrlClient(
    private val socketFile: File,
    private val appVersion: String,
) : AutoCloseable {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO + CoroutineName("mbv-ctrl"))
    private val sendMutex = Mutex()
    private val stateLock = Any()
    private val nextRequestId = AtomicLong(1)
    private var socket: LocalSocket? = null
    private var output: OutputStream? = null

    private val _connectionState =
        MutableStateFlow<CtrlConnectionState>(CtrlConnectionState.Disconnected)
    val connectionState: StateFlow<CtrlConnectionState> = _connectionState.asStateFlow()

    private val _status = MutableStateFlow<PlayerStatus?>(null)
    val status: StateFlow<PlayerStatus?> = _status.asStateFlow()

    private val _activeSlotId = MutableStateFlow<Long?>(null)
    val activeSlotId: StateFlow<Long?> = _activeSlotId.asStateFlow()

    private val _queue = MutableStateFlow<List<QueueSlot>>(emptyList())
    val queue: StateFlow<List<QueueSlot>> = _queue.asStateFlow()

    /** Starts the connection loop; safe to call once per client. */
    fun start() {
        scope.launch { runConnectionLoop() }
    }

    /**
     * Sends one `CtrlCmd` mutation on the ctrl socket. Suspends until the
     * line is written; throws [IOException] when the socket is not connected.
     */
    suspend fun send(cmd: CtrlCmd) {
        val line = cmd.toWire().toString()
        sendMutex.withLock {
            synchronized(stateLock) {
                val stream = output ?: throw IOException("ctrl socket is not connected")
                stream.write((line + "\n").toByteArray(Charsets.UTF_8))
                stream.flush()
            }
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

    /** Sends one transport action with a fresh request identity. */
    fun sendIntent(action: PlaybackAction) {
        sendAsync(PlaybackIntentCmd(nextRequestId.getAndIncrement(), action))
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
                synchronized(stateLock) { this.socket = socket }
                socket.connect(
                    LocalSocketAddress(socketFile.absolutePath, LocalSocketAddress.Namespace.FILESYSTEM),
                )
                val reader = BufferedReader(
                    InputStreamReader(socket.inputStream, Charsets.UTF_8),
                )
                synchronized(stateLock) { output = socket.outputStream }
                send(HelloCmd(appVersion = appVersion))
                val greeting = readNextLine(reader)
                    ?: throw IOException("daemon closed before its Hello")
                val hello = parseEvent(greeting)
                if (hello !is CtrlEvent.Hello) {
                    throw IOException("daemon sent an unexpected ctrl greeting")
                }
                if (hello.protocolVersion != CTRL_PROTOCOL_VERSION) {
                    val message =
                        "mbvd ctrl protocol v${hello.protocolVersion} does not match app v$CTRL_PROTOCOL_VERSION"
                    Log.e(TAG, message)
                    _connectionState.value = CtrlConnectionState.Incompatible(message)
                    closeSocket()
                    return
                }
                _connectionState.value = CtrlConnectionState.Connected
                readEvents(reader)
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

    private fun readNextLine(reader: BufferedReader): String? {
        while (true) {
            val line = reader.readLine() ?: return null
            if (line.isNotBlank()) return line
        }
    }

    private suspend fun readEvents(reader: BufferedReader) {
        while (currentCoroutineContext().isActive) {
            val line = readNextLine(reader) ?: return
            try {
                onEvent(parseEvent(line))
            } catch (error: JSONException) {
                Log.w(TAG, "unparsable ctrl line: $line", error)
            }
        }
    }

    private fun onEvent(event: CtrlEvent) {
        when (event) {
            is CtrlEvent.Hello -> Log.d(TAG, "duplicate ctrl Hello v${event.protocolVersion}")
            is CtrlEvent.UnifiedQueueState -> adoptQueueState(event.data)
            is CtrlEvent.StatusOnly -> _status.value = event.status
            is CtrlEvent.Player -> onPlayerEvent(event.event)
            is CtrlEvent.CommandRejected -> Log.w(TAG, "command rejected: ${event.reason}")
            is CtrlEvent.Disconnected -> Log.i(TAG, "daemon disconnected this client: ${event.reason}")
            is CtrlEvent.Unknown -> Log.d(TAG, "unhandled ctrl event: ${event.tag}")
        }
    }

    private fun onPlayerEvent(event: PlayerEvent) {
        when (event) {
            is PlayerEvent.TrackChanged -> _activeSlotId.value = event.slotId
            PlayerEvent.Stopped -> _activeSlotId.value = null
            is PlayerEvent.UnifiedQueueUpdated -> adoptQueueState(event.data)
            is PlayerEvent.CommandRejected -> Log.w(TAG, "player command rejected: ${event.reason}")
            is PlayerEvent.Unknown -> Log.d(TAG, "unhandled player event: ${event.tag}")
        }
    }

    private fun adoptQueueState(data: QueueStateData) {
        _status.value = data.status
        _activeSlotId.value = data.activeSlotId
        _queue.value = data.slots
    }

    private fun closeSocket() {
        val socket = synchronized(stateLock) {
            val current = this.socket
            this.socket = null
            output = null
            current
        }
        try {
            socket?.close()
        } catch (error: IOException) {
            Log.w(TAG, "ctrl socket close failed", error)
        }
    }

    companion object {
        private const val TAG = "mbv"
        /** The daemon's runtime directory under `filesDir`. */
        const val RUN_DIR = "run"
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
