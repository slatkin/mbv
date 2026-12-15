package io.github.slatkin.mbv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.tv.material3.Text

/**
 * The Settings destination (design D7): Service subscription management and
 * the LAN address readout. Placeholder until row 4.4.
 */
@Composable
fun SettingsScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    Box(modifier = modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text("Settings")
    }
}
