package io.github.slatkin.mbv

import android.graphics.BitmapFactory
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.PlayArrow
import androidx.tv.material3.Button
import androidx.tv.material3.Icon
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Text
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Deep Everforest backdrop for audio-only playback without visible art. */
private val PLAYER_BACKDROP_COLOR = Color(0xFF15191B)

/** Inactivity duration before audio playback fades the TV display to black. */
private const val AUDIO_DISPLAY_SLEEP_MS = 5L * 60L * 1000L

/** Fade duration when entering or waking from audio display sleep. */
private const val DISPLAY_SLEEP_FADE_MS = 600

/**
 * The full-screen playback destination on a dumb receiver: only the video
 * surface or the active audio item's stage artwork shows. When real video is
 * active, the shared `SurfaceView` behind the app shell stays visible through
 * this transparent composable. For audio playback, this fetches and displays
 * the same stage artwork the desktop app shows (Emby, Audiobookshelf, or
 * Subsonic) via [MbvBridge.activeArtworkBytes], falling back to embedded cover
 * art on the surface or a minimal placeholder when no artwork is available.
 * No navigation, metadata, or transport controls appear.
 */
@Composable
fun PlaybackScreen(
    status: PlayerStatus?,
    activeSlotId: Long?,
    userInteractionNonce: Long,
    modifier: Modifier = Modifier,
) {
    val hasSurfaceVideo = (status?.videoHeight ?: 0L) > 0L
    val isRealVideo = hasSurfaceVideo && !(status?.videoIsImage ?: false)
    val sequenceGeneration = status?.sequenceGeneration ?: 0L

    var displayAsleep by remember { mutableStateOf(false) }
    LaunchedEffect(isRealVideo, userInteractionNonce) {
        displayAsleep = false
        if (!isRealVideo) {
            delay(AUDIO_DISPLAY_SLEEP_MS)
            displayAsleep = true
        }
    }
    val sleepOverlayAlpha by animateFloatAsState(
        targetValue = if (displayAsleep && !isRealVideo) 1f else 0f,
        animationSpec = tween(durationMillis = DISPLAY_SLEEP_FADE_MS),
        label = "audioDisplaySleep",
    )

    var artwork by remember { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(activeSlotId, sequenceGeneration, isRealVideo) {
        if (isRealVideo) {
            artwork = null
            return@LaunchedEffect
        }
        val bytes = withContext(Dispatchers.IO) {
            runCatching { MbvBridge.activeArtworkBytes(activeSlotId ?: 0L) }.getOrNull()
        }
        val decoded = withContext(Dispatchers.Default) {
            bytes?.takeIf { it.isNotEmpty() }?.let { data ->
                BitmapFactory.decodeByteArray(data, 0, data.size)?.asImageBitmap()
            }
        }
        artwork = decoded
    }

    val currentArtwork = artwork
    val showSurfaceThrough = isRealVideo || (currentArtwork == null && hasSurfaceVideo)
    Box(
        modifier = modifier.background(
            if (showSurfaceThrough) Color.Transparent else PLAYER_BACKDROP_COLOR,
        ),
    ) {
        when {
            isRealVideo -> Unit
            currentArtwork != null -> Image(
                bitmap = currentArtwork,
                contentDescription = null,
                contentScale = ContentScale.Fit,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(48.dp),
            )
            !hasSurfaceVideo -> AudioArtworkView(modifier = Modifier.align(Alignment.Center))
        }
        if (sleepOverlayAlpha > 0f) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = sleepOverlayAlpha)),
            )
        }
    }
}

/**
 * The idle Now Playing destination: the `mbvd` receiver status, LAN `ctrl`
 * address, Emby configuration status, the status of the snapclient process and
 * its server, and the Settings / Web setup button.
 *
 * While playback is active the receiver shows [PlaybackScreen] instead, so the
 * idle navigation shell is not composed.
 */
@Composable
fun NowPlayingScreen(
    connectionState: CtrlConnectionState,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var listen by remember { mutableStateOf("") }
    var emby by remember { mutableStateOf<EmbyStatusUi?>(null) }
    val snapclientStatus by Snapclient.status.collectAsState()
    val lanIp = rememberLanIp()
    val connectionError = (connectionState as? CtrlConnectionState.Incompatible)?.message

    LaunchedEffect(connectionState) {
        val snapshot = configRequest(SNAPSHOT_REQUEST).getOrElse { JSONObject() }
        listen = daemonListen().ifEmpty { snapshot.optString("daemonTcpListen") }
        emby = parseEmbyStatus(snapshot)
    }

    val ctrlAddress = lanCtrlAddress(lanIp, listen)
        ?: listen.ifEmpty { "Address unavailable" }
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
    Box(
        modifier = modifier.fillMaxSize().background(MaterialTheme.colorScheme.background),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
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
                Text(
                    "Snapcast: ${snapclientStatusText(snapclientStatus)}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
                if (connectionError != null) {
                    Text(
                        connectionError,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.error,
                        textAlign = TextAlign.Center,
                    )
                }
            }
            Button(onClick = onOpenSettings) {
                Text("Settings / Web setup")
            }
        }
    }
}

/** The audio-only artwork placeholder: album art only, with no metadata text. */
@Composable
private fun AudioArtworkView(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(240.dp)
            .background(MaterialTheme.colorScheme.surfaceVariant, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            Icons.Default.PlayArrow,
            contentDescription = null,
            modifier = Modifier.size(96.dp),
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
