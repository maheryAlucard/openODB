package com.openobd.app.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Automotive-grade high-contrast palette for quick glance readability day and night.
private val DarkColors = darkColorScheme(
    primary = Color(0xFF4FC3F7),
    onPrimary = Color(0xFF002433),
    secondary = Color(0xFF81C784),
    tertiary = Color(0xFFFFB74D),
    background = Color(0xFF0B0F14),
    surface = Color(0xFF131922),
    surfaceVariant = Color(0xFF1D2633),
    onBackground = Color(0xFFEBF2F7),
    onSurface = Color(0xFFEBF2F7),
    error = Color(0xFFFF6B6B),
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF006494),
    onPrimary = Color.White,
    secondary = Color(0xFF2E7D32),
    tertiary = Color(0xFFE65100),
    background = Color(0xFFF6F8FB),
    surface = Color.White,
    surfaceVariant = Color(0xFFE7EDF4),
    onBackground = Color(0xFF101820),
    onSurface = Color(0xFF101820),
    error = Color(0xFFC62828),
)

@Composable
fun OpenObdTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        content = content,
    )
}
