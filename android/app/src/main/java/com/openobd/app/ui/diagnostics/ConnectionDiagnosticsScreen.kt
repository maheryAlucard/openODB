package com.openobd.app.ui.diagnostics

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Clear
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.ExpandLess
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material.icons.outlined.RadioButtonUnchecked
import androidx.compose.material.icons.outlined.Share
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.openobd.app.core.ConnectionDiagnostics
import com.openobd.app.core.DiagLevel
import com.openobd.app.core.DiagSnapshot
import com.openobd.app.core.DiagStep
import com.openobd.app.core.FaultDomain
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.PairedDeviceUi
import com.openobd.app.ui.components.ActionResultBanner
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConnectionDiagnosticsScreen(
    bridge: ObdCoreBridge,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    val last by bridge.lastAdapter.collectAsState()
    var address by remember { mutableStateOf("") }
    var snapshot by remember { mutableStateOf<DiagSnapshot?>(null) }
    var job by remember { mutableStateOf<Job?>(null) }
    var showRawLog by remember { mutableStateOf(false) }
    var showPairedDevices by remember { mutableStateOf(true) }
    var paired by remember { mutableStateOf(bridge.listPairedBluetoothDevices(context)) }
    var hasBtPermission by remember {
        mutableStateOf(
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                ContextCompat.checkSelfPermission(context, Manifest.permission.BLUETOOTH_CONNECT) ==
                    PackageManager.PERMISSION_GRANTED
            } else {
                true
            },
        )
    }

    BackHandler { onClose() }

    DisposableEffect(Unit) {
        onDispose { job?.cancel() }
    }

    LaunchedEffect(last) {
        if (address.isBlank()) address = last?.addressOrHost.orEmpty()
    }

    val permLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        val granted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            grants[Manifest.permission.BLUETOOTH_CONNECT] == true
        } else {
            true
        }
        hasBtPermission = granted
        if (granted) {
            paired = bridge.listPairedBluetoothDevices(context)
        }
    }

    fun startDiagnostics() {
        // Free the adapter: only one RFCOMM client can hold it.
        bridge.disconnect()
        job?.cancel()
        showRawLog = false
        showPairedDevices = false
        scope.launch { listState.animateScrollToItem(0) }
        job = scope.launch {
            ConnectionDiagnostics(context.applicationContext).run(address) { snapshot = it }
        }
    }

    val running = snapshot?.running == true

    val setupCard: @Composable () -> Unit = {
        SetupControlsCard(
            address = address,
            running = running,
            hasSnapshot = snapshot != null,
            onAddressChange = { address = it },
            onRun = { startDiagnostics() },
            onStop = { job?.cancel() },
            onShare = { snapshot?.let { share(context, ConnectionDiagnostics.report(it)) } },
        )
    }

    val pairedCard: @Composable () -> Unit = {
        PairedDevicesCard(
            paired = paired,
            selectedAddress = address,
            running = running,
            expanded = showPairedDevices,
            needsBtPermission = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !hasBtPermission,
            onToggleExpanded = { showPairedDevices = !showPairedDevices },
            onSelectDevice = { address = it },
            onLoadOrGrant = {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !hasBtPermission) {
                    permLauncher.launch(
                        arrayOf(
                            Manifest.permission.BLUETOOTH_CONNECT,
                            Manifest.permission.BLUETOOTH_SCAN,
                        ),
                    )
                } else {
                    paired = bridge.listPairedBluetoothDevices(context)
                    showPairedDevices = true
                }
            },
        )
    }

    Scaffold(
        modifier = modifier,
        topBar = {
            TopAppBar(
                title = { Text("Connection Diagnostics") },
                navigationIcon = {
                    IconButton(onClick = onClose) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                            contentDescription = "Back",
                        )
                    }
                },
                actions = {
                    snapshot?.let { snap ->
                        IconButton(onClick = { share(context, ConnectionDiagnostics.report(snap)) }) {
                            Icon(
                                imageVector = Icons.Outlined.Share,
                                contentDescription = "Share diagnostic report",
                            )
                        }
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            item { Spacer(Modifier.height(2.dp)) }

            val currentSnapshot = snapshot
            if (currentSnapshot != null) {
                // Results always appear first at the top of the screen.
                diagnosticResultsItems(
                    snap = currentSnapshot,
                    showRawLog = showRawLog,
                    onToggleRawLog = { showRawLog = !showRawLog },
                    onStop = { job?.cancel() },
                )

                item(key = "setup_controls") { setupCard() }
                item(key = "paired_devices") { pairedCard() }
            } else {
                item(key = "setup_controls") { setupCard() }
                item(key = "paired_devices") { pairedCard() }
            }

            item { Spacer(Modifier.height(16.dp)) }
        }
    }
}

private fun LazyListScope.diagnosticResultsItems(
    snap: DiagSnapshot,
    showRawLog: Boolean,
    onToggleRawLog: () -> Unit,
    onStop: () -> Unit,
) {
    val verdict = snap.verdict
    if (verdict != null) {
        val hasFailure = snap.steps.any { it.level == DiagLevel.FAIL }
        val isError = (snap.faultDomain != null && snap.faultDomain != FaultDomain.NONE) || hasFailure
        val title = snap.faultDomain?.let { domain ->
            if (domain == FaultDomain.NONE) domain.label else "Root Cause: ${domain.label}"
        } ?: if (hasFailure) "Issue Found" else "Diagnostics Complete"
        item(key = "verdict") {
            ActionResultBanner(
                title = title,
                message = verdict,
                isError = isError,
            )
        }
    } else if (snap.running) {
        item(key = "running_banner") {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.primaryContainer,
                ),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(20.dp),
                        strokeWidth = 2.dp,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                    Text(
                        text = "Running connection diagnostics…",
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = onStop) {
                        Text("Stop", color = MaterialTheme.colorScheme.onPrimaryContainer)
                    }
                }
            }
        }
    }

    item(key = "steps_header") {
        Text(
            text = "Diagnostic Checks",
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
        )
    }

    items(snap.steps, key = { it.id }) { step ->
        DiagStepCard(step = step)
    }

    item(key = "raw_log") {
        Card(
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            ),
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onToggleRawLog() }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Raw Diagnostic Log (${snap.log.size})",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Icon(
                        imageVector = if (showRawLog) Icons.Outlined.ExpandLess else Icons.Outlined.ExpandMore,
                        contentDescription = if (showRawLog) "Collapse log" else "Expand log",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                if (showRawLog) {
                    HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                    Surface(
                        color = MaterialTheme.colorScheme.surface,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                        ) {
                            snap.log.forEach { line ->
                                Text(
                                    text = line,
                                    fontFamily = FontFamily.Monospace,
                                    fontSize = 11.sp,
                                    lineHeight = 15.sp,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SetupControlsCard(
    address: String,
    running: Boolean,
    hasSnapshot: Boolean,
    onAddressChange: (String) -> Unit,
    onRun: () -> Unit,
    onStop: () -> Unit,
    onShare: () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainer,
        ),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Tests each link: Phone → Bluetooth → Adapter → Car → ECU. Turn ignition ON first. Running disconnects any active session.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedTextField(
                value = address,
                onValueChange = onAddressChange,
                label = { Text("Adapter MAC (AA:BB:CC:DD:EE:FF)") },
                singleLine = true,
                trailingIcon = {
                    if (address.isNotEmpty() && !running) {
                        IconButton(onClick = { onAddressChange("") }) {
                            Icon(
                                imageVector = Icons.Outlined.Clear,
                                contentDescription = "Clear address",
                            )
                        }
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Button(
                    onClick = onRun,
                    enabled = !running && address.isNotBlank(),
                    modifier = Modifier.weight(1f),
                ) {
                    Text(if (hasSnapshot) "Run Again" else "Run Diagnostics")
                }
                if (running) {
                    OutlinedButton(onClick = onStop) {
                        Text("Stop")
                    }
                } else if (hasSnapshot) {
                    OutlinedButton(onClick = onShare) {
                        Text("Share Report")
                    }
                }
            }
        }
    }
}

@Composable
private fun PairedDevicesCard(
    paired: List<PairedDeviceUi>,
    selectedAddress: String,
    running: Boolean,
    expanded: Boolean,
    needsBtPermission: Boolean,
    onToggleExpanded: () -> Unit,
    onSelectDevice: (String) -> Unit,
    onLoadOrGrant: () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainer,
        ),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onToggleExpanded() },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Paired Devices (${paired.size})",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(onClick = onLoadOrGrant) {
                        Text(if (needsBtPermission) "Grant Bluetooth" else "Load Paired")
                    }
                    Icon(
                        imageVector = if (expanded) Icons.Outlined.ExpandLess else Icons.Outlined.ExpandMore,
                        contentDescription = if (expanded) "Collapse paired devices" else "Expand paired devices",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            if (expanded) {
                if (paired.isEmpty()) {
                    Text(
                        text = if (needsBtPermission) {
                            "Grant Bluetooth permission to pick from paired OBD-II adapters."
                        } else {
                            "No paired Bluetooth devices found. Pair your adapter in Android Settings or enter its MAC address above."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    paired.forEach { device ->
                        val isSelected = device.address.equals(selectedAddress.trim(), ignoreCase = true)
                        OutlinedCard(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable(enabled = !running) { onSelectDevice(device.address) },
                            colors = CardDefaults.outlinedCardColors(
                                containerColor = if (isSelected) {
                                    MaterialTheme.colorScheme.secondaryContainer
                                } else {
                                    MaterialTheme.colorScheme.surface
                                },
                            ),
                            border = BorderStroke(
                                width = if (isSelected) 1.5.dp else 1.dp,
                                color = if (isSelected) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.outlineVariant
                                },
                            ),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = device.name,
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = FontWeight.SemiBold,
                                        color = if (isSelected) {
                                            MaterialTheme.colorScheme.onSecondaryContainer
                                        } else {
                                            MaterialTheme.colorScheme.onSurface
                                        },
                                    )
                                    Text(
                                        text = device.address,
                                        style = MaterialTheme.typography.bodySmall,
                                        fontFamily = FontFamily.Monospace,
                                        color = if (isSelected) {
                                            MaterialTheme.colorScheme.onSecondaryContainer.copy(alpha = 0.8f)
                                        } else {
                                            MaterialTheme.colorScheme.onSurfaceVariant
                                        },
                                    )
                                }
                                if (device.isLikelyObd) {
                                    AssistChip(
                                        onClick = { if (!running) onSelectDevice(device.address) },
                                        label = { Text("OBD") },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DiagStepCard(step: DiagStep) {
    val accentColor = when (step.level) {
        DiagLevel.OK -> MaterialTheme.colorScheme.secondary
        DiagLevel.WARN -> MaterialTheme.colorScheme.tertiary
        DiagLevel.FAIL -> MaterialTheme.colorScheme.error
        DiagLevel.RUNNING -> MaterialTheme.colorScheme.primary
        DiagLevel.PENDING, DiagLevel.SKIPPED -> MaterialTheme.colorScheme.outline
    }

    Card(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainer,
        ),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.Top,
        ) {
            when (step.level) {
                DiagLevel.RUNNING -> CircularProgressIndicator(
                    modifier = Modifier
                        .padding(top = 2.dp)
                        .size(20.dp),
                    strokeWidth = 2.dp,
                    color = accentColor,
                )
                DiagLevel.OK -> Icon(
                    imageVector = Icons.Outlined.CheckCircle,
                    contentDescription = "OK",
                    tint = accentColor,
                    modifier = Modifier.size(22.dp),
                )
                DiagLevel.WARN -> Icon(
                    imageVector = Icons.Outlined.WarningAmber,
                    contentDescription = "Warning",
                    tint = accentColor,
                    modifier = Modifier.size(22.dp),
                )
                DiagLevel.FAIL -> Icon(
                    imageVector = Icons.Outlined.ErrorOutline,
                    contentDescription = "Failed",
                    tint = accentColor,
                    modifier = Modifier.size(22.dp),
                )
                DiagLevel.PENDING, DiagLevel.SKIPPED -> Icon(
                    imageVector = Icons.Outlined.RadioButtonUnchecked,
                    contentDescription = step.level.name,
                    tint = accentColor,
                    modifier = Modifier.size(22.dp),
                )
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = step.title,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = step.level.name,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        color = accentColor,
                    )
                }
                if (step.detail.isNotBlank()) {
                    Text(
                        text = step.detail,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                step.hint?.let { hint ->
                    Text(
                        text = "Fix: $hint",
                        style = MaterialTheme.typography.bodySmall,
                        color = accentColor,
                    )
                }
            }
        }
    }
}

private fun share(context: Context, text: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
    }
    context.startActivity(
        Intent.createChooser(send, "Share diagnostics").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    )
}
