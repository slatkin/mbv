package io.github.slatkin.mbv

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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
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
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Deep Everforest backdrop for audio-only playback without visible art. */
private val PLAYER_BACKDROP_COLOR = Color(0xFF15191B)

/**
 * The idle Now Playing destination: the `mbvd` receiver status, LAN `ctrl`
 * address, Emby configuration status, and the Settings / Web setup button.
 *
 * While playback is active the receiver shows [PlaybackScreen] instead, so the
 * idle navigation shell is not composed.
 */
@Composable
fun NowPlayingScreen(
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier,
) {
    IdleReceiverView(
        onOpenSettings = onOpenSettings,
        modifier = modifier.fillMaxSize(),
    )
}

/**
 * The full-screen playback destination on a dumb receiver: only the video
 * surface or album art shows. The shared video `SurfaceView` behind the app
 * shell stays visible through this transparent composable when the active item
 * has video or attached cover art; otherwise only the audio artwork backdrop
 * paints. No navigation, metadata, or transport controls appear.
 */
@Composable
fun PlaybackScreen(status: PlayerStatus?, modifier: Modifier = Modifier) {
    val videoActive = (status?.videoHeight ?: 0L) > 0L
    Box(
        modifier = modifier.background(
            if (videoActive) Color.Transparent else PLAYER_BACKDROP_COLOR,
        ),
    ) {
        if (!videoActive) {
            AudioArtworkView(modifier = Modifier.align(Alignment.Center))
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
    Box(
        modifier = modifier.background(MaterialTheme.colorScheme.background),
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
