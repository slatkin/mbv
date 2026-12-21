package io.github.slatkin.mbv

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import kotlinx.coroutines.delay

/** Inactivity duration before the receiver fades its own display to black. */
private const val DISPLAY_SLEEP_MS = 5L * 60L * 1000L

/** Fade duration when entering or waking from display sleep. */
private const val DISPLAY_SLEEP_FADE_MS = 600

/**
 * Fades the receiver's whole display to black after [DISPLAY_SLEEP_MS] without
 * user interaction, and restores it on the next remote input.
 *
 * A receiver sits on the TV permanently, so nothing else blanks it: idle
 * playback and a snapclient stream keep the screen live while the TV's own
 * display timeout stays cancelled. This overlay is the receiver's own sleep. It
 * is laid over the app content and touches no playback state, so audio — an
 * active item or a snapclient stream — keeps playing while the display sleeps.
 *
 * [enabled] is `false` while real video plays, which must never be hidden.
 */
@Composable
fun DisplaySleepOverlay(
    enabled: Boolean,
    userInteractionNonce: Long,
    modifier: Modifier = Modifier,
) {
    var asleep by remember { mutableStateOf(false) }
    LaunchedEffect(enabled, userInteractionNonce) {
        asleep = false
        if (enabled) {
            delay(DISPLAY_SLEEP_MS)
            asleep = true
        }
    }
    val alpha by animateFloatAsState(
        targetValue = if (asleep) 1f else 0f,
        animationSpec = tween(durationMillis = DISPLAY_SLEEP_FADE_MS),
        label = "displaySleep",
    )
    if (alpha > 0f) {
        Box(
            modifier = modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = alpha)),
        )
    }
}
