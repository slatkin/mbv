package io.github.slatkin.mbv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.tv.material3.Text

/**
 * The Library destination (design D7): the Service switcher and the media
 * rows. Placeholder until row 4.2.
 */
@Composable
fun LibraryScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Library")
    }
}
