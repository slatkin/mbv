package io.github.slatkin.mbv

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.foundation.focusable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.tv.material3.Button
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import androidx.compose.ui.text.font.FontWeight
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Which track picker is open on the transport overlay, if any. */
private enum class TrackMenu { None, Audio, Subtitles }

/** One selectable entry in a track picker panel. */
private data class TrackOption(val trackId: Long, val label: String, val selected: Boolean)

/** D-pad keys that summon the transport overlay when it is hidden. */
private val SUMMON_KEYS: Set<Key> = setOf(
    Key.DirectionUp,
    Key.DirectionDown,
    Key.DirectionLeft,
    Key.DirectionRight,
    Key.DirectionCenter,
    Key.Enter,
    Key.Spacebar,
    Key.MediaPlayPause,
)

private const val OVERLAY_TIMEOUT_MS = 5_000L

/** Deep Everforest backdrop for audio-only playback and video overlay scrims. */
private val PLAYER_BACKDROP_COLOR = Color(0xFF15191B)

/**
 * The Now Playing / Full-screen Video destination (design D7).
 *
 * The shared video `SurfaceView` lives behind the whole app shell
 * (`MainActivity`), so this screen stays transparent while video is active and
 * lets the surface show through; for audio-only items it paints an opaque
 * artwork and metadata view. Any D-pad key summons the transport overlay
 * (play/pause, seek -15s/+15s, next/prev, audio/subtitle track pickers); it
 * auto-hides after a short idle period. Back dismisses the track picker, then
 * the overlay, then returns to the previous browse destination while playback
 * continues.
 *
 * Transport goes to the Player owner through [CtrlClient]: [PlayerCmd] for
 * pause and seek, and slot jumps in the canonical queue for next/prev, so the
 * daemon stays the single source of truth.
 */
@Composable
fun NowPlayingScreen(
    ctrlClient: CtrlClient,
    onBrowseBack: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val status by ctrlClient.status.collectAsState()
    val activeSlotId by ctrlClient.activeSlotId.collectAsState()
    val queue by ctrlClient.queue.collectAsState()

    var overlayVisible by remember { mutableStateOf(false) }
    var menu by remember { mutableStateOf(TrackMenu.None) }
    var interactionTick by remember { mutableIntStateOf(0) }
    val rootFocusRequester = remember { FocusRequester() }
    val playPauseFocusRequester = remember { FocusRequester() }

    val paused = status?.paused ?: true
    val videoActive = (status?.videoHeight ?: 0L) > 0L
    val playbackActive = activeSlotId != null || (status?.active ?: false)
    val activeSession = playbackActive || videoActive

    fun bump() {
        interactionTick++
    }

    fun playSlot(slotId: Long) {
        bump()
        ctrlClient.sendAsync(UnifiedQueuePlaySlotCmd(slotId))
    }

    fun togglePause() {
        bump()
        ctrlClient.sendAsync(PlayerCmd(PlayerWireCommand.TogglePause))
    }

    fun seek(offsetSeconds: Double) {
        bump()
        ctrlClient.sendAsync(PlayerCmd(PlayerWireCommand.Seek(offsetSeconds)))
    }

    /** Jumps [steps] slots forward or back within the canonical queue. */
    fun skip(steps: Int) {
        bump()
        if (queue.isEmpty()) return
        val index = queue.indexOfFirst { it.slotId == activeSlotId }
        val target = if (index < 0) queue[0] else queue[(index + steps).coerceIn(0, queue.size - 1)]
        playSlot(target.slotId)
    }

    BackHandler(enabled = activeSession || overlayVisible || menu != TrackMenu.None) {
        when {
            menu != TrackMenu.None -> menu = TrackMenu.None
            overlayVisible -> overlayVisible = false
            else -> onBrowseBack()
        }
    }

    LaunchedEffect(activeSession) {
        if (!activeSession) {
            overlayVisible = false
            menu = TrackMenu.None
        }
    }

    // Idle timer: any overlay interaction bumps the tick and restarts the
    // countdown; with the overlay hidden during active playback, the root box
    // keeps focus so the next D-pad key can re-summon it. When idle, normal
    // D-pad navigation reaches the receiver screen controls and side drawer.
    LaunchedEffect(activeSession, overlayVisible, menu, interactionTick) {
        if (!activeSession) return@LaunchedEffect
        if (!overlayVisible) {
            runCatching { rootFocusRequester.requestFocus() }
        } else {
            delay(OVERLAY_TIMEOUT_MS)
            overlayVisible = false
            menu = TrackMenu.None
        }
    }

    LaunchedEffect(overlayVisible) {
        if (overlayVisible) runCatching { playPauseFocusRequester.requestFocus() }
    }

    val backdropColor = when {
        videoActive -> Color.Transparent
        playbackActive -> PLAYER_BACKDROP_COLOR
        else -> MaterialTheme.colorScheme.background
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(backdropColor)
            .focusRequester(rootFocusRequester)
            .focusable(enabled = activeSession)
            .onPreviewKeyEvent { event ->
                if (
                    activeSession &&
                    event.type == KeyEventType.KeyDown &&
                    !overlayVisible &&
                    event.key in SUMMON_KEYS
                ) {
                    overlayVisible = true
                    true
                } else {
                    false
                }
            },
    ) {
        if (!videoActive) {
            if (playbackActive) {
                AudioOnlyView(status = status, modifier = Modifier.align(Alignment.Center))
            } else {
                IdleReceiverView(
                    onOpenSettings = onOpenSettings,
                    modifier = Modifier.align(Alignment.Center),
                )
            }
        }

        if (overlayVisible) {
            TransportOverlay(
                status = status,
                paused = paused,
                playPauseFocusRequester = playPauseFocusRequester,
                onTogglePause = ::togglePause,
                onSeek = ::seek,
                onSkip = ::skip,
                onOpenTracks = { opened ->
                    bump()
                    menu = opened
                },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }

        when (menu) {
            TrackMenu.None -> Unit
            TrackMenu.Audio -> TrackMenuPanel(
                title = "Audio track",
                options = status?.audioTracks.orEmpty().map { track ->
                    TrackOption(track.id, track.label, track.id == status?.audioId)
                },
                onSelect = { option ->
                    bump()
                    ctrlClient.sendAsync(PlayerCmd(PlayerWireCommand.SetAudio(option.trackId)))
                    menu = TrackMenu.None
                },
                modifier = Modifier.align(Alignment.Center),
            )

            TrackMenu.Subtitles -> TrackMenuPanel(
                title = "Subtitles",
                options = buildList {
                    add(TrackOption(0L, "Off", (status?.subId ?: 0L) == 0L))
                    status?.subTracks.orEmpty().forEach { track ->
                        val label = if (track.forced) "${track.label} (forced)" else track.label
                        add(TrackOption(track.id, label, track.id == status?.subId))
                    }
                },
                onSelect = { option ->
                    bump()
                    ctrlClient.sendAsync(PlayerCmd(PlayerWireCommand.SetSub(option.trackId)))
                    menu = TrackMenu.None
                },
                modifier = Modifier.align(Alignment.Center),
            )
        }
    }
}

@Composable
private fun IdleReceiverView(
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var listen by remember { mutableStateOf("") }
    var emby by remember { mutableStateOf<EmbyStatusUi?>(null) }
    val lanIp = remember { lanIpv4() }

    LaunchedEffect(Unit) {
        listen = runCatching {
            withContext(Dispatchers.IO) { MbvBridge.daemonStatusJson() }
        }.map { statusJson -> JSONObject(statusJson).optString("listen") }.getOrDefault("")
        emby = runCatching {
            withContext(Dispatchers.IO) {
                val json = JSONObject(MbvBridge.configJson("{\"op\":\"snapshot\"}"))
                if (json.optString("error").isNotEmpty()) {
                    EmbyStatusUi(configured = false, serverUrl = "", account = "")
                } else {
                    parseEmbyStatus(json)
                }
            }
        }.getOrElse { EmbyStatusUi(configured = false, serverUrl = "", account = "") }
    }

    val port = listen.substringAfterLast(':')
    val ctrlAddress = when {
        lanIp != null && port.isNotEmpty() -> "$lanIp:$port"
        listen.isNotEmpty() -> listen
        else -> "Address unavailable"
    }
    val embyStatusText = when (val current = emby) {
        null -> "Checking Emby status…"
        else -> if (current.configured) {
            if (current.account.isNotEmpty()) {
                "Emby: ${current.serverUrl} (${current.account})"
            } else {
                "Emby: ${current.serverUrl}"
            }
        } else {
            "Emby not configured — open Settings to connect"
        }
    }

    val cardShape = RoundedCornerShape(12.dp)
    Column(
        modifier = modifier
            .widthIn(max = 560.dp)
            .padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            "mbvd",
            style = MaterialTheme.typography.headlineLarge,
            fontWeight = FontWeight.Bold,
            color = MaterialTheme.colorScheme.onBackground,
        )
        Text(
            "Ready to receive",
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(MaterialTheme.colorScheme.surface, cardShape)
                .border(1.dp, MaterialTheme.colorScheme.border, cardShape)
                .padding(horizontal = 24.dp, vertical = 20.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                "LAN ctrl address",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                ctrlAddress,
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
                textAlign = TextAlign.Center,
            )
            Text(
                embyStatusText,
                style = MaterialTheme.typography.bodyMedium,
                color = if (emby?.configured == true) {
                    MaterialTheme.colorScheme.secondary
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
                textAlign = TextAlign.Center,
            )
        }
        Button(onClick = onOpenSettings) {
            Text("Settings / Web setup")
        }
    }
}

@Composable
private fun AudioOnlyView(status: PlayerStatus?, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .size(160.dp)
                .background(MaterialTheme.colorScheme.surfaceVariant, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                Icons.Default.PlayArrow,
                contentDescription = null,
                modifier = Modifier.size(72.dp),
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.height(24.dp))
        Text(
            status?.title?.takeIf { it.isNotEmpty() } ?: "Now Playing",
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        val line = listOfNotNull(
            status?.artist?.takeIf { it.isNotEmpty() },
            status?.album?.takeIf { it.isNotEmpty() },
        ).joinToString(" - ")
        if (line.isNotEmpty()) {
            Spacer(Modifier.height(8.dp))
            Text(
                line,
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun TransportOverlay(
    status: PlayerStatus?,
    paused: Boolean,
    playPauseFocusRequester: FocusRequester,
    onTogglePause: () -> Unit,
    onSeek: (Double) -> Unit,
    onSkip: (Int) -> Unit,
    onOpenTracks: (TrackMenu) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(PLAYER_BACKDROP_COLOR.copy(alpha = 0.75f))
            .padding(24.dp),
    ) {
        val position = status?.positionTicks ?: 0L
        val runtime = status?.runtimeTicks ?: 0L
        if (runtime > 0) {
            val fraction = (position.toDouble() / runtime).coerceIn(0.0, 1.0).toFloat()
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(4.dp)
                    .background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(2.dp)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(fraction)
                        .height(4.dp)
                        .background(MaterialTheme.colorScheme.primary, RoundedCornerShape(2.dp)),
                )
            }
        }
        Text(
            "${formatTicks(position)} / ${formatTicks(runtime)}",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(12.dp))
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            TransportButton("Prev", onClick = { onSkip(-1) })
            TransportButton("-15s", onClick = { onSeek(-15.0) })
            TransportButton(
                label = if (paused) "Play" else "Pause",
                focusRequester = playPauseFocusRequester,
                onClick = onTogglePause,
            )
            TransportButton("+15s", onClick = { onSeek(15.0) })
            TransportButton("Next", onClick = { onSkip(1) })
        }
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TransportButton("Audio", onClick = { onOpenTracks(TrackMenu.Audio) })
            TransportButton("Subtitles", onClick = { onOpenTracks(TrackMenu.Subtitles) })
        }
    }
}

@Composable
private fun TransportButton(
    label: String,
    modifier: Modifier = Modifier,
    focusRequester: FocusRequester? = null,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        modifier = modifier.then(
            if (focusRequester != null) Modifier.focusRequester(focusRequester) else Modifier,
        ),
    ) {
        Text(
            label,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            style = MaterialTheme.typography.labelLarge,
        )
    }
}

@Composable
private fun TrackMenuPanel(
    title: String,
    options: List<TrackOption>,
    onSelect: (TrackOption) -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .width(320.dp)
            .background(MaterialTheme.colorScheme.surface, RoundedCornerShape(12.dp))
            .padding(16.dp),
    ) {
        Column(Modifier.fillMaxWidth()) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(8.dp))
            if (options.isEmpty()) {
                Text(
                    "No tracks",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    items(options, key = { "${it.trackId}-${it.label}" }) { option ->
                        Surface(
                            onClick = { onSelect(option) },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(
                                option.label,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = if (option.selected) FontWeight.Bold else FontWeight.Normal,
                                color = if (option.selected) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurface
                                },
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}
