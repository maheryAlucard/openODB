package com.openobd.app.core

import android.app.UiModeManager
import android.content.res.Configuration
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import com.openobd.app.model.LiveSensorUi

enum class DeviceFormFactor(val label: String) {
    PHONE("Phone"),
    TABLET_OR_HEAD_UNIT("Tablet / Head Unit"),
    CAR_MODE("Car Mode"),
}

enum class DisplayMode(val label: String) {
    AUTO("Auto"),
    PHONE("Phone"),
    CAR_DASHBOARD("Car Dashboard"),
}

enum class ThemeOverride(val label: String) {
    AUTO("System"),
    DARK("Dark"),
    LIGHT("Light"),
}

data class CarDashboardPrefs(
    val displayMode: DisplayMode = DisplayMode.AUTO,
    val themeOverride: ThemeOverride = ThemeOverride.AUTO,
    val keepScreenOnInCarMode: Boolean = true,
    val autoReconnectOnLaunch: Boolean = true,
    val perVinLayoutsEnabled: Boolean = false,
)

fun detectDeviceFormFactor(
    uiModeType: Int,
    smallestScreenWidthDp: Int,
    screenWidthDp: Int,
    screenHeightDp: Int,
): DeviceFormFactor {
    return when {
        uiModeType == Configuration.UI_MODE_TYPE_CAR -> DeviceFormFactor.CAR_MODE
        smallestScreenWidthDp >= 600 -> DeviceFormFactor.TABLET_OR_HEAD_UNIT
        screenWidthDp > screenHeightDp && screenWidthDp >= 720 && screenHeightDp >= 400 ->
            DeviceFormFactor.TABLET_OR_HEAD_UNIT
        else -> DeviceFormFactor.PHONE
    }
}

fun shouldUseCarDashboard(
    displayMode: DisplayMode,
    detected: DeviceFormFactor,
): Boolean {
    return when (displayMode) {
        DisplayMode.CAR_DASHBOARD -> true
        DisplayMode.PHONE -> false
        DisplayMode.AUTO -> detected != DeviceFormFactor.PHONE
    }
}

@Composable
fun rememberDetectedFormFactor(): DeviceFormFactor {
    val config = LocalConfiguration.current
    val context = LocalContext.current
    val uiModeManager = context.getSystemService(UiModeManager::class.java)
    val uiModeType = uiModeManager?.currentModeType ?: (config.uiMode and Configuration.UI_MODE_TYPE_MASK)
    return detectDeviceFormFactor(
        uiModeType = uiModeType,
        smallestScreenWidthDp = config.smallestScreenWidthDp,
        screenWidthDp = config.screenWidthDp,
        screenHeightDp = config.screenHeightDp,
    )
}

const val DRIVING_SPEED_THRESHOLD_KMH = 3.0

fun isVehicleMoving(sensors: List<LiveSensorUi>): Boolean {
    val speedKmh = sensors.firstOrNull { it.pid == 0x0D }?.value ?: 0.0
    return speedKmh > DRIVING_SPEED_THRESHOLD_KMH
}
