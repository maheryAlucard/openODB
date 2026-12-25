package com.openobd.app.ui.home

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.openobd.app.core.DeviceFormFactor
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.PairedDeviceUi
import com.openobd.app.model.SimScenarioUi
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    isCarDashboardActive: Boolean = false,
    detectedFormFactor: DeviceFormFactor = DeviceFormFactor.PHONE,
    onToggleCarMode: () -> Unit = {},
    onOpenFinder: () -> Unit,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
    onOpenGuidedCheck: (String) -> Unit,
    onOpenConnectionDiagnostics: () -> Unit = {},
    onOpenTuning: () -> Unit = {},
) {
    val context = LocalContext.current
    val status by bridge.connectionStatus.collectAsState()
    val transportName by bridge.activeTransportName.collectAsState()
    val lastError by bridge.lastError.collectAsState()
    val vin by bridge.vin.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val readiness by bridge.readiness.collectAsState()
    val supportedPidCount by bridge.supportedPidCount.collectAsState()
    val activeScenario by bridge.activeScenario.collectAsState()
    val lastAdapter by bridge.lastAdapter.collectAsState()
    val activeFaultCount = dtcs.count { it.group == DtcGroup.ACTIVE }
    val isSimulator = status == ConnectionStatus.CONNECTED_SIMULATOR
    val connected = isSimulator || status == ConnectionStatus.CONNECTED_ADAPTER

    var showConnectSheet by remember { mutableStateOf(false) }
    var wifiHost by remember { mutableStateOf("192.168.0.10") }
    var wifiPort by remember { mutableStateOf("35000") }
    var btMac by remember { mutableStateOf("") }
    var pairedDevices by remember { mutableStateOf<List<PairedDeviceUi>>(emptyList()) }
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

    val btPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) { grants ->
        val granted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            grants[Manifest.permission.BLUETOOTH_CONNECT] == true
        } else {
            true
        }
        hasBtPermission = granted
        if (granted) {
            pairedDevices = bridge.listPairedBluetoothDevices(context)
        }
    }

    if (showConnectSheet) {
        ModalBottomSheet(onDismissRequest = { showConnectSheet = false }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = "Connect OBD-II Adapter",
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                )

                Button(
                    onClick = {
                        showConnectSheet = false
                        bridge.toggleSimulatorConnection()
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Virtual ECU (Offline Demo)")
                }

                OutlinedButton(
                    onClick = {
                        showConnectSheet = false
                        bridge.connectUsb(context)
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Connect USB OTG Cable")
                }

                Text("Wi-Fi ELM327 (TCP)", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = wifiHost,
                        onValueChange = { wifiHost = it },
                        label = { Text("Host") },
                        singleLine = true,
                        modifier = Modifier.weight(2f),
                    )
                    OutlinedTextField(
                        value = wifiPort,
                        onValueChange = { wifiPort = it },
                        label = { Text("Port") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }
                OutlinedButton(
                    onClick = {
                        showConnectSheet = false
                        bridge.connectWifi(wifiHost, wifiPort.toIntOrNull() ?: 35000)
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Connect Wi-Fi Adapter")
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        "Bluetooth (Classic & BLE)",
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                    )
                    TextButton(
                        onClick = {
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !hasBtPermission) {
                                btPermissionLauncher.launch(
                                    arrayOf(
                                        Manifest.permission.BLUETOOTH_CONNECT,
                                        Manifest.permission.BLUETOOTH_SCAN,
                                    ),
                                )
                            } else {
                                pairedDevices = bridge.listPairedBluetoothDevices(context)
                            }
                        },
                    ) {
                        Text(if (hasBtPermission) "Load Paired" else "Grant BT")
                    }
                }

                pairedDevices.forEach { device ->
                    OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier.padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(device.name, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold)
                                    Text(device.address, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                                if (device.isLikelyObd) {
                                    AssistChip(onClick = {}, label = { Text("OBD") })
                                }
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                OutlinedButton(
                                    onClick = {
                                        showConnectSheet = false
                                        bridge.connectBluetooth(context, device.address)
                                    },
                                    modifier = Modifier.weight(1f),
                                ) {
                                    Text("Classic")
                                }
                                OutlinedButton(
                                    onClick = {
                                        showConnectSheet = false
                                        bridge.connectBle(context, device.address)
                                    },
                                    modifier = Modifier.weight(1f),
                                ) {
                                    Text("BLE")
                                }
                            }
                        }
                    }
                }

                OutlinedTextField(
                    value = btMac,
                    onValueChange = { btMac = it },
                    label = { Text("Manual MAC (AA:BB:CC:DD:EE:FF)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = {
                            if (btMac.isNotBlank()) {
                                showConnectSheet = false
                                bridge.connectBluetooth(context, btMac)
                            }
                        },
                        enabled = btMac.isNotBlank(),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("BT Classic")
                    }
                    OutlinedButton(
                        onClick = {
                            if (btMac.isNotBlank()) {
                                showConnectSheet = false
                                bridge.connectBle(context, btMac)
                            }
                        },
                        enabled = btMac.isNotBlank(),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("BLE GATT")
                    }
                }
            }
        }
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        text = "OpenOBD",
                        style = MaterialTheme.typography.headlineMedium,
                        fontWeight = FontWeight.Bold,
                    )
                    if (isCarDashboardActive) {
                        Text(
                            text = "Car Mode · ${detectedFormFactor.label}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                AssistChip(
                    onClick = onToggleCarMode,
                    label = { Text(if (isCarDashboardActive) "Car UI" else "Phone UI") },
                )
            }
        }

        // Persistent Smart Finder trigger
        item {
            OutlinedCard(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onOpenFinder),
            ) {
                Row(
                    modifier = Modifier.padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Icon(Icons.Outlined.Search, contentDescription = "Search")
                    Text(
                        text = "Search sensor, fault code (P0301), or symptom…",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }

        // 1-Tap Connect / Vehicle Health Card
        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant,
                ),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = when (status) {
                                ConnectionStatus.CONNECTED_SIMULATOR -> "Connected · Virtual ECU"
                                ConnectionStatus.CONNECTED_ADAPTER -> "Connected · $transportName"
                                ConnectionStatus.CONNECTING -> "Connecting…"
                                ConnectionStatus.RECONNECTING -> transportName
                                ConnectionStatus.ERROR -> "Connection error"
                                else -> "Not connected"
                            },
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        if (connected && readiness != null) {
                            val milOn = readiness!!.milOn
                            AssistChip(
                                onClick = onOpenDiagnose,
                                label = { Text(if (milOn) "MIL ON" else "MIL OFF") },
                                colors = AssistChipDefaults.assistChipColors(
                                    labelColor = if (milOn) {
                                        MaterialTheme.colorScheme.error
                                    } else {
                                        MaterialTheme.colorScheme.secondary
                                    },
                                ),
                            )
                        }
                    }

                    Text(
                        text = if (connected) {
                            "VIN $vin · $activeFaultCount active fault(s)"
                        } else {
                            "Tap below to start offline demo mode or connect an ELM327 adapter."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                    )

                    if (status == ConnectionStatus.ERROR && !lastError.isNullOrBlank()) {
                        Text(
                            text = lastError!!,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }

                    if (!connected) {
                        OutlinedButton(
                            onClick = onOpenConnectionDiagnostics,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Connection diagnostics")
                        }
                    }

                    OutlinedButton(
                        onClick = onOpenTuning,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Performance & Tuning")
                    }

                    if (connected && readiness != null) {
                        val r = readiness!!
                        Text(
                            text = "Readiness: ${r.readyCount}/${r.supportedCount} monitors ready · $supportedPidCount PIDs discovered",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (!connected && lastAdapter != null) {
                            Button(onClick = { bridge.reconnectLastAdapter(context) }) {
                                Text("Reconnect · ${lastAdapter!!.label}")
                            }
                        } else {
                            Button(onClick = { bridge.toggleSimulatorConnection() }) {
                                Text(if (connected) "Disconnect" else "Try Demo ECU")
                            }
                        }
                        if (!connected) {
                            OutlinedButton(
                                onClick = {
                                    if (hasBtPermission) {
                                        pairedDevices = bridge.listPairedBluetoothDevices(context)
                                    }
                                    showConnectSheet = true
                                },
                            ) {
                                Text("Connect Adapter")
                            }
                        } else if (activeFaultCount > 0) {
                            Button(onClick = onOpenDiagnose) {
                                Text("Inspect Faults")
                            }
                        }
                    }
                }
            }
        }

        // Demo Scenario Switcher when connected to Virtual ECU
        if (isSimulator) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        text = "Demo Scenario",
                        style = MaterialTheme.typography.labelLarge,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(SimScenarioUi.entries) { scenario ->
                            FilterChip(
                                selected = activeScenario == scenario,
                                onClick = { bridge.selectSimScenario(scenario) },
                                label = { Text(scenario.label) },
                            )
                        }
                    }
                }
            }
        }

        // Pinned Quick Sensors
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Pinned Sensors",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                TextButton(onClick = onOpenLive) { Text("View all") }
            }
        }

        items(sensors.take(3)) { s ->
            OutlinedCard(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(onClick = onOpenLive),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text(s.plainName, style = MaterialTheme.typography.bodyLarge)
                        Text(s.shortName, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Text(
                        text = "${formatHomeValue(s)} ${s.unit}",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        color = if (s.isWarning) {
                            MaterialTheme.colorScheme.error
                        } else {
                            MaterialTheme.colorScheme.onSurface
                        },
                    )
                }
            }
        }

        // Guided Checks
        item {
            Text(
                text = "Guided Checks",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
        }

        items(bridge.guidedChecks) { check ->
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onOpenGuidedCheck(check.id) },
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(check.title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    Text(check.summary, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

private fun formatHomeValue(s: LiveSensorUi): String = when (s.pid) {
    0x0C, 0x0D -> String.format(Locale.US, "%.0f", s.value)
    else -> String.format(Locale.US, "%.1f", s.value)
}
