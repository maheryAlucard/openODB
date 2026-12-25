package com.openobd.app.core

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Persistent user preferences for device display mode, theme override, and head-unit behavior.
 */
class CarDashboardPreferences(context: Context) {
    private val sharedPrefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private val _prefs = MutableStateFlow(load())
    val prefs: StateFlow<CarDashboardPrefs> = _prefs.asStateFlow()

    private val _layoutVersion = MutableStateFlow(0)
    val layoutVersion: StateFlow<Int> = _layoutVersion.asStateFlow()

    private fun load(): CarDashboardPrefs {
        val displayMode = runCatching {
            DisplayMode.valueOf(sharedPrefs.getString(KEY_DISPLAY_MODE, DisplayMode.AUTO.name) ?: DisplayMode.AUTO.name)
        }.getOrDefault(DisplayMode.AUTO)

        val themeOverride = runCatching {
            ThemeOverride.valueOf(sharedPrefs.getString(KEY_THEME_OVERRIDE, ThemeOverride.AUTO.name) ?: ThemeOverride.AUTO.name)
        }.getOrDefault(ThemeOverride.AUTO)

        return CarDashboardPrefs(
            displayMode = displayMode,
            themeOverride = themeOverride,
            keepScreenOnInCarMode = sharedPrefs.getBoolean(KEY_KEEP_SCREEN_ON, true),
            autoReconnectOnLaunch = sharedPrefs.getBoolean(KEY_AUTO_RECONNECT, true),
            perVinLayoutsEnabled = sharedPrefs.getBoolean(KEY_PER_VIN_LAYOUTS, false),
        )
    }

    fun setDisplayMode(mode: DisplayMode) {
        sharedPrefs.edit().putString(KEY_DISPLAY_MODE, mode.name).apply()
        _prefs.value = _prefs.value.copy(displayMode = mode)
    }

    fun setThemeOverride(override: ThemeOverride) {
        sharedPrefs.edit().putString(KEY_THEME_OVERRIDE, override.name).apply()
        _prefs.value = _prefs.value.copy(themeOverride = override)
    }

    fun setKeepScreenOnInCarMode(enabled: Boolean) {
        sharedPrefs.edit().putBoolean(KEY_KEEP_SCREEN_ON, enabled).apply()
        _prefs.value = _prefs.value.copy(keepScreenOnInCarMode = enabled)
    }

    fun setAutoReconnectOnLaunch(enabled: Boolean) {
        sharedPrefs.edit().putBoolean(KEY_AUTO_RECONNECT, enabled).apply()
        _prefs.value = _prefs.value.copy(autoReconnectOnLaunch = enabled)
    }

    fun setPerVinLayoutsEnabled(enabled: Boolean) {
        sharedPrefs.edit().putBoolean(KEY_PER_VIN_LAYOUTS, enabled).apply()
        _prefs.value = _prefs.value.copy(perVinLayoutsEnabled = enabled)
        _layoutVersion.value += 1
    }

    fun toggleQuickCarMode(currentlyInCarMode: Boolean) {
        setDisplayMode(if (currentlyInCarMode) DisplayMode.PHONE else DisplayMode.CAR_DASHBOARD)
    }

    private fun layoutKey(vin: String?): String {
        return if (_prefs.value.perVinLayoutsEnabled && !vin.isNullOrBlank() && vin != "UNKNOWN") {
            "layout_vin_$vin"
        } else {
            KEY_LAYOUT_DEFAULT
        }
    }

    fun loadLayout(vin: String?): CarDashboardLayout {
        val key = layoutKey(vin)
        val raw = sharedPrefs.getString(key, null)
            ?: if (key != KEY_LAYOUT_DEFAULT) sharedPrefs.getString(KEY_LAYOUT_DEFAULT, null) else null
        return parseCarDashboardLayout(raw)
    }

    fun saveLayout(layout: CarDashboardLayout, vin: String?) {
        val key = layoutKey(vin)
        sharedPrefs.edit().putString(key, layout.normalized().toJsonString()).apply()
        _layoutVersion.value += 1
    }

    fun applyPreset(preset: DashboardPreset, vin: String?) {
        saveLayout(preset.layout, vin)
    }

    companion object {
        private const val PREFS_NAME = "openobd_car_dashboard"
        private const val KEY_DISPLAY_MODE = "display_mode"
        private const val KEY_THEME_OVERRIDE = "theme_override"
        private const val KEY_KEEP_SCREEN_ON = "keep_screen_on_in_car_mode"
        private const val KEY_AUTO_RECONNECT = "auto_reconnect_on_launch"
        private const val KEY_PER_VIN_LAYOUTS = "per_vin_layouts_enabled"
        private const val KEY_LAYOUT_DEFAULT = "layout_default"
    }
}
