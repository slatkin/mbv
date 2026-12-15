package io.github.slatkin.mbv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.tv.material3.Text

/**
 * The Queue destination (design D7): the canonical queue from `mbvd` with the
 * active slot highlight. Placeholder until row 4.3.
 */
@Composable
fun QueueScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Queue")
    }
}
