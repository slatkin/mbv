package io.github.slatkin.mbv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.tv.material3.Text

/**
 * The Now Playing destination (design D7): full-screen video over the shared
 * [MpvSurface] surface, or artwork and metadata for audio-only, with the
 * transport overlay. Placeholder until row 4.3.
 */
@Composable
fun NowPlayingScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Now Playing")
    }
}
