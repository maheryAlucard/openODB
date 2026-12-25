package com.openobd.app.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Automotive-grade high-contrast palette for quick glance readability day and night.
// Secondary text tones (onSurfaceVariant/outline) are tuned to stay >= 4.5:1 on their surfaces.
private val DarkColors = darkColorScheme(
    primary = Color(0xFF5CC8F8),
    onPrimary = Color(0xFF00212F),
    primaryContainer = Color(0xFF0B3A52),
    onPrimaryContainer = Color(0xFFCDEBFF),
    secondary = Color(0xFF86D08A),
    onSecondary = Color(0xFF05250A),
    tertiary = Color(0xFFFFBE5C),
    onTertiary = Color(0xFF2E1B00),
    background = Color(0xFF0B0F14),
    surface = Color(0xFF131922),
    surfaceVariant = Color(0xFF1D2633),
    surfaceContainer = Color(0xFF161D28),
    surfaceContainerHigh = Color(0xFF1D2633),
    surfaceContainerHighest = Color(0xFF232E3D),
    secondaryContainer = Color(0xFF0B3A52),
    onSecondaryContainer = Color(0xFFCDEBFF),
    onBackground = Color(0xFFF1F6FA),
    onSurface = Color(0xFFF1F6FA),
    onSurfaceVariant = Color(0xFFB4C0CD),
    outline = Color(0xFF7F8C9A),
    outlineVariant = Color(0xFF2E3A49),
    error = Color(0xFFFF8080),
    onError = Color(0xFF3A0000),
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF005F8D),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFCDEBFF),
    onPrimaryContainer = Color(0xFF00212F),
    secondary = Color(0xFF2A7430),
    tertiary = Color(0xFFB34000),
    background = Color(0xFFF6F8FB),
    surface = Color.White,
    surfaceVariant = Color(0xFFE7EDF4),
    surfaceContainer = Color(0xFFEEF2F7),
    surfaceContainerHigh = Color(0xFFE7EDF4),
    surfaceContainerHighest = Color(0xFFDDE5EE),
    secondaryContainer = Color(0xFFCDEBFF),
    onSecondaryContainer = Color(0xFF00212F),
    onBackground = Color(0xFF101820),
    onSurface = Color(0xFF101820),
    onSurfaceVariant = Color(0xFF414E5C),
    outline = Color(0xFF66737F),
    outlineVariant = Color(0xFFC5CED8),
    error = Color(0xFFB3261E),
)

private val Base = Typography()

// Clear scale with obvious weight steps; larger body/label sizes for glanceability in a car.
// Tabular figures keep live numbers from jittering as values change.
private val AppTypography = Typography(
    displayLarge = Base.displayLarge.copy(fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
    displayMedium = Base.displayMedium.copy(fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
    displaySmall = Base.displaySmall.copy(fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
    headlineLarge = Base.headlineLarge.copy(fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
    headlineMedium = Base.headlineMedium.copy(fontWeight = FontWeight.Bold, fontFeatureSettings = "tnum"),
    headlineSmall = Base.headlineSmall.copy(fontWeight = FontWeight.SemiBold),
    titleLarge = Base.titleLarge.copy(fontWeight = FontWeight.SemiBold),
    titleMedium = Base.titleMedium.copy(fontWeight = FontWeight.SemiBold),
    titleSmall = Base.titleSmall.copy(fontWeight = FontWeight.SemiBold),
    bodyLarge = TextStyle(
        fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal,
        fontSize = 17.sp, lineHeight = 26.sp, letterSpacing = 0.1.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal,
        fontSize = 15.sp, lineHeight = 22.sp, letterSpacing = 0.15.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal,
        fontSize = 13.sp, lineHeight = 18.sp, letterSpacing = 0.2.sp,
    ),
    labelLarge = Base.labelLarge.copy(fontWeight = FontWeight.SemiBold, fontSize = 15.sp),
    labelMedium = Base.labelMedium.copy(fontWeight = FontWeight.Medium, fontSize = 13.sp),
    labelSmall = Base.labelSmall.copy(fontWeight = FontWeight.Medium, fontSize = 12.sp),
)

private val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(14.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

@Composable
fun OpenObdTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        typography = AppTypography,
        shapes = AppShapes,
        content = content,
    )
}
