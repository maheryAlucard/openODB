package com.openobd.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.openobd.app.core.CarDashboardPreferences
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.ThemeOverride
import com.openobd.app.ui.navigation.AppNavHost
import com.openobd.app.ui.theme.OpenObdTheme

class MainActivity : ComponentActivity() {
    private val coreBridge by lazy { ObdCoreBridge(applicationContext) }
    private val dashboardPrefs by lazy { CarDashboardPreferences(applicationContext) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val carPrefs by dashboardPrefs.prefs.collectAsState()
            val darkTheme = when (carPrefs.themeOverride) {
                ThemeOverride.AUTO -> isSystemInDarkTheme()
                ThemeOverride.DARK -> true
                ThemeOverride.LIGHT -> false
            }
            OpenObdTheme(darkTheme = darkTheme) {
                AppNavHost(bridge = coreBridge, dashboardPrefs = dashboardPrefs)
            }
        }
    }

    override fun onDestroy() {
        coreBridge.close()
        super.onDestroy()
    }
}
