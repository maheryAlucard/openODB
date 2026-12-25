package com.openobd.app.ui.navigation

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.PackageManager
import android.os.Build
import android.view.WindowManager
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Assessment
import androidx.compose.material.icons.outlined.Build
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.openobd.app.core.AdapterKind
import com.openobd.app.core.CarDashboardPreferences
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.isVehicleMoving
import com.openobd.app.core.rememberDetectedFormFactor
import com.openobd.app.core.shouldUseCarDashboard
import com.openobd.app.model.ConnectionStatus
import kotlinx.coroutines.delay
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
    var showDrivingSafetyDialog by remember { mutableStateOf(false) }
    var drivingSafetyReason by remember { mutableStateOf("") }
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val sensors by bridge.sensors.collectAsState()
    val isMoving = isVehicleMoving(sensors)
    val carPrefs by dashboardPrefs.prefs.collectAsState()
    val detectedFormFactor = rememberDetectedFormFactor()
    val isCarDashboardActive = shouldUseCarDashboard(carPrefs.displayMode, detectedFormFactor)
    val useNavigationRail = isCarDashboardActive || LocalConfiguration.current.screenWidthDp >= 600
    var resumeEpoch by remember { mutableStateOf(0) }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                resumeEpoch += 1
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    LaunchedEffect(resumeEpoch, carPrefs.autoReconnectOnLaunch) {
        if (!carPrefs.autoReconnectOnLaunch) return@LaunchedEffect
        val last = bridge.lastAdapter.value ?: return@LaunchedEffect
        val needsBtPermission = (last.kind == AdapterKind.BT_CLASSIC || last.kind == AdapterKind.BLE) &&
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
        if (needsBtPermission &&
            ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return@LaunchedEffect
        }
        val backoffDelays = listOf(1500L, 4000L, 8000L)
        for (waitMs in backoffDelays) {
            delay(waitMs)
            when (bridge.connectionStatus.value) {
                ConnectionStatus.DISCONNECTED, ConnectionStatus.ERROR -> {
                    bridge.reconnectLastAdapter(context)
                }
                ConnectionStatus.CONNECTED_ADAPTER,
                ConnectionStatus.CONNECTED_SIMULATOR,
                ConnectionStatus.CONNECTING,
                ConnectionStatus.RECONNECTING -> break
            }
        }
    }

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

    if (showDrivingSafetyDialog) {
        AlertDialog(
            onDismissRequest = { showDrivingSafetyDialog = false },
            title = { Text("Parked Only") },
            text = { Text(drivingSafetyReason) },
            confirmButton = {
                Button(onClick = { showDrivingSafetyDialog = false }) {
                    Text("OK")
                }
            },
        )
    }

    if (showTuning) {
        TuningScreen(
            bridge = bridge,
            onClose = { showTuning = false },
            onOpenEcuFlash = {
                if (isMoving) {
                    drivingSafetyReason = "Stop and park the vehicle before opening ECU Flash."
                    showDrivingSafetyDialog = true
                } else {
                    showEcuFlash = true
                }
            },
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
            NavigationRail(
                modifier = Modifier
                    .statusBarsPadding()
                    .navigationBarsPadding(),
            ) {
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
