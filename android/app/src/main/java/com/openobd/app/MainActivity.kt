package com.openobd.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.ui.navigation.AppNavHost
import com.openobd.app.ui.theme.OpenObdTheme

class MainActivity : ComponentActivity() {
    private val coreBridge by lazy { ObdCoreBridge(applicationContext) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            OpenObdTheme {
                AppNavHost(bridge = coreBridge)
            }
        }
    }

    override fun onDestroy() {
        coreBridge.close()
        super.onDestroy()
    }
}
