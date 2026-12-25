package com.openobd.app.ui.navigation

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.WindowManager
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Assessment
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import com.openobd.app.core.CarDashboardPreferences
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.rememberDetectedFormFactor
import com.openobd.app.core.shouldUseCarDashboard
import com.openobd.app.ui.diagnose.DiagnoseScreen
import com.openobd.app.ui.diagnostics.ConnectionDiagnosticsScreen
import com.openobd.app.ui.finder.SmartFinderScreen
import com.openobd.app.ui.guided.GuidedCheckScreen
import com.openobd.app.ui.home.CarDashboardHomeScreen
import com.openobd.app.ui.home.HomeScreen
import com.openobd.app.ui.live.LiveDashboardScreen
import com.openobd.app.ui.sessions.SessionsScreen
import com.openobd.app.ui.tuning.EcuFlashScreen
import com.openobd.app.ui.tuning.TuningScreen

private enum class AppTab(val label: String, val icon: ImageVector) {
    HOME("Home", Icons.Outlined.Home),
    LIVE("Live", Icons.Outlined.Speed),
    DIAGNOSE("Diagnose", Icons.Outlined.Build),
    SESSIONS("Sessions", Icons.Outlined.Assessment),
}

@Composable
fun AppNavHost(bridge: ObdCoreBridge, dashboardPrefs: CarDashboardPreferences) {
    var currentTab by remember { mutableStateOf(AppTab.HOME) }
    var showSmartFinder by remember { mutableStateOf(false) }
    var showConnDiag by remember { mutableStateOf(false) }
    var showTuning by remember { mutableStateOf(false) }
    var showEcuFlash by remember { mutableStateOf(false) }
    var activeGuidedCheckId by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val carPrefs by dashboardPrefs.prefs.collectAsState()
    val detectedFormFactor = rememberDetectedFormFactor()
    val isCarDashboardActive = shouldUseCarDashboard(carPrefs.displayMode, detectedFormFactor)
    val useNavigationRail = isCarDashboardActive || LocalConfiguration.current.screenWidthDp >= 600

    DisposableEffect(context, isCarDashboardActive, carPrefs.keepScreenOnInCarMode) {
        val window = context.findActivity()?.window
        val shouldKeepOn = isCarDashboardActive && carPrefs.keepScreenOnInCarMode
        if (shouldKeepOn) {
            window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        onDispose {
            if (shouldKeepOn) {
                window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
    }

    if (showConnDiag) {
        ConnectionDiagnosticsScreen(bridge = bridge, onClose = { showConnDiag = false })
        return
    }

    if (showEcuFlash) {
        EcuFlashScreen(bridge = bridge, onClose = { showEcuFlash = false })
        return
    }

    if (showTuning) {
        TuningScreen(
            bridge = bridge,
            onClose = { showTuning = false },
            onOpenEcuFlash = { showEcuFlash = true },
        )
        return
    }

    if (showSmartFinder) {
        SmartFinderScreen(
            bridge = bridge,
            onClose = { showSmartFinder = false },
            onSelectSensor = {
                showSmartFinder = false
                activeGuidedCheckId = null
                currentTab = AppTab.LIVE
            },
            onSelectFault = {
                showSmartFinder = false
                activeGuidedCheckId = null
                currentTab = AppTab.DIAGNOSE
            },
            onSelectCheck = { checkId ->
                showSmartFinder = false
                activeGuidedCheckId = checkId
            },
        )
        return
    }

    val guidedCheck = activeGuidedCheckId?.let { bridge.findGuidedCheck(it) }
    if (guidedCheck != null) {
        GuidedCheckScreen(
            check = guidedCheck,
            bridge = bridge,
            onBack = { activeGuidedCheckId = null },
            onOpenLive = {
                activeGuidedCheckId = null
                currentTab = AppTab.LIVE
            },
            onOpenDiagnose = {
                activeGuidedCheckId = null
                currentTab = AppTab.DIAGNOSE
            },
        )
        return
    }

    val renderActiveTab: @Composable (Modifier) -> Unit = { mod ->
        when (currentTab) {
            AppTab.HOME -> if (isCarDashboardActive) {
                CarDashboardHomeScreen(
                    bridge = bridge,
                    dashboardPrefs = dashboardPrefs,
                    modifier = mod,
                    detectedFormFactor = detectedFormFactor,
                    onToggleCarMode = { dashboardPrefs.toggleQuickCarMode(isCarDashboardActive) },
                    onOpenFinder = { showSmartFinder = true },
                    onOpenLive = { currentTab = AppTab.LIVE },
                    onOpenDiagnose = { currentTab = AppTab.DIAGNOSE },
                    onOpenTuning = { showTuning = true },
                    onOpenConnectionDiagnostics = { showConnDiag = true },
                )
            } else {
                HomeScreen(
                    bridge = bridge,
                    modifier = mod,
                    isCarDashboardActive = isCarDashboardActive,
                    detectedFormFactor = detectedFormFactor,
                    onToggleCarMode = { dashboardPrefs.toggleQuickCarMode(isCarDashboardActive) },
                    onOpenFinder = { showSmartFinder = true },
                    onOpenConnectionDiagnostics = { showConnDiag = true },
                    onOpenTuning = { showTuning = true },
                    onOpenLive = { currentTab = AppTab.LIVE },
                    onOpenDiagnose = { currentTab = AppTab.DIAGNOSE },
                    onOpenGuidedCheck = { checkId -> activeGuidedCheckId = checkId },
                )
            }
            AppTab.LIVE -> LiveDashboardScreen(
                bridge = bridge,
                modifier = mod,
                onOpenFinder = { showSmartFinder = true },
            )
            AppTab.DIAGNOSE -> DiagnoseScreen(
                bridge = bridge,
                modifier = mod,
                onOpenFinder = { showSmartFinder = true },
                onOpenLive = { currentTab = AppTab.LIVE },
            )
            AppTab.SESSIONS -> SessionsScreen(
                bridge = bridge,
                modifier = mod,
                dashboardPrefs = dashboardPrefs,
                detectedFormFactor = detectedFormFactor,
            )
        }
    }

    if (useNavigationRail) {
        Row(modifier = Modifier.fillMaxSize()) {
            NavigationRail {
                AppTab.entries.forEach { tab ->
                    NavigationRailItem(
                        selected = currentTab == tab,
                        onClick = { currentTab = tab },
                        icon = { Icon(tab.icon, contentDescription = tab.label) },
                        label = { Text(tab.label) },
                    )
                }
            }
            Box(modifier = Modifier.weight(1f).fillMaxSize()) {
                renderActiveTab(Modifier)
            }
        }
    } else {
        Scaffold(
            bottomBar = {
                NavigationBar {
                    AppTab.entries.forEach { tab ->
                        NavigationBarItem(
                            selected = currentTab == tab,
                            onClick = { currentTab = tab },
                            icon = { Icon(tab.icon, contentDescription = tab.label) },
                            label = { Text(tab.label) },
                        )
                    }
                }
            },
        ) { innerPadding ->
            renderActiveTab(Modifier.padding(innerPadding))
        }
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
