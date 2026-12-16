package io.github.slatkin.mbv

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.tv.material3.LocalContentColor
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.darkColorScheme

/**
 * mbv's canonical Everforest Dark Hard color scheme, matching `crates/mbv-theme`
 * and `crates/mbv-gui/assets/app.css`.
 */
private val MbvDarkColorScheme = darkColorScheme(
    background = Color(0xFF1E2326),         // BgDim / --ef-bg-dim
    onBackground = Color(0xFFD3C6AA),       // --canvas-text / --ef-fg
    surface = Color(0xFF272E33),            // Bg0 / --ef-bg0
    onSurface = Color(0xFFD3C6AA),          // --canvas-text / --ef-fg
    surfaceVariant = Color(0xFF343F44),     // --canvas-library-raise
    onSurfaceVariant = Color(0xFF9DA9A0),   // --canvas-muted / --ef-grey2
    primary = Color(0xFFA7C080),            // Green / --canvas-accent
    onPrimary = Color(0xFF1E2326),          // BgDim
    primaryContainer = Color(0xFF3C4841),   // --ef-bg-green
    onPrimaryContainer = Color(0xFFE9E1CC), // --canvas-heading
    secondary = Color(0xFF7FBBB3),          // --canvas-source (Everforest aqua-blue)
    onSecondary = Color(0xFF1E2326),        // BgDim
    inverseSurface = Color(0xFFE9E1CC),     // --canvas-heading (high-contrast TV focus)
    inverseOnSurface = Color(0xFF1E2326),   // BgDim
    border = Color(0xFF475258),             // --canvas-menu-border
    error = Color(0xFFE67E80),              // --canvas-destructive / --ef-red
    onError = Color(0xFF1E2326),            // BgDim
)

@Composable
fun MbvTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = MbvDarkColorScheme) {
        CompositionLocalProvider(
            LocalContentColor provides MbvDarkColorScheme.onBackground,
            content = content,
        )
    }
}
