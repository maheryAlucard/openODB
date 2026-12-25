package com.openobd.app.ui.diagnose

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.isVehicleMoving
import com.openobd.app.ui.components.ActionResultBanner
import java.util.Locale

@Composable
fun DiagnoseScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    onOpenFinder: () -> Unit,
    onOpenLive: () -> Unit,
) {
    val dtcs by bridge.dtcs.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val isMoving = isVehicleMoving(sensors)
    val freezeFrame by bridge.freezeFrame.collectAsState()
    val mode06Tests by bridge.mode06Tests.collectAsState()
    val moduleScanResults by bridge.moduleScanResults.collectAsState()
    val isScanningModules by bridge.isScanningModules.collectAsState()
    var confirmClear by remember { mutableStateOf(false) }
    var clearBanner by remember { mutableStateOf<String?>(null) }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            title = { Text("Clear Fault Codes?") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Clearing codes turns off the Check Engine Light and resets emissions readiness monitors. Permanent codes stay until the ECU confirms the repair."
                    )
                    if (isMoving) {
                        Text(
                            text = "Vehicle is moving. Stop and park before clearing fault codes.",
                            color = MaterialTheme.colorScheme.error,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        bridge.clearActiveAndPendingDtcs()
                        clearBanner = "Fault codes cleared. Readiness monitors have been reset."
                        confirmClear = false
                    },
                    enabled = !isMoving,
                ) {
                    Text("Clear Codes")
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) {
                    Text("Cancel")
                }
            },
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Diagnose",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                IconButton(onClick = onOpenFinder) {
                    Icon(Icons.Outlined.Search, contentDescription = "Smart Finder")
                }
                OutlinedButton(
                    onClick = { bridge.scanAllModules() },
                    enabled = !isScanningModules,
                ) {
                    Text(if (isScanningModules) "Scanning…" else "Scan All")
                }
                OutlinedButton(onClick = { confirmClear = true }) {
                    Text("Clear")
                }
            }
        }

        clearBanner?.let { msg ->
            ActionResultBanner(
                title = "Codes Cleared",
                message = msg,
                isError = false,
                onDismiss = { clearBanner = null },
            )
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (freezeFrame != null) {
                item(key = "freeze_frame") {
                    val ff = freezeFrame!!
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.surfaceVariant,
                        ),
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Freeze Frame Snapshot · ${ff.dtcCode}",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = "Engine state captured when the fault first triggered:",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text("RPM: ${ff.rpm?.let { String.format(Locale.US, "%.0f", it) } ?: "—"}")
                                Text("Coolant: ${ff.coolantTempC?.let { String.format(Locale.US, "%.0f°C", it) } ?: "—"}")
                                Text("Speed: ${ff.speedKmh?.let { String.format(Locale.US, "%.0f km/h", it) } ?: "—"}")
                            }
                        }
                    }
                }
            }

            if (dtcs.isEmpty()) {
                item(key = "empty_dtcs") {
                    OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier.padding(20.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Text(
                                text = "No fault codes detected — all clear!",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.secondary,
                            )
                            Text(
                                text = "Connect to the Virtual ECU on Home or switch scenarios to inspect sample codes.",
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                    }
                }
            }

            items(dtcs, key = { "${it.group}-${it.code}" }) { dtc ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = dtc.code,
                                style = MaterialTheme.typography.titleLarge,
                                fontWeight = FontWeight.Bold,
                                color = if (dtc.isCritical) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.tertiary,
                            )
                            AssistChip(onClick = {}, label = { Text(dtc.group.label) })
                        }
                        Text(dtc.title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                        Text(dtc.explanation, style = MaterialTheme.typography.bodySmall)
                        if (dtc.likelyCauses.isNotEmpty()) {
                            Text(
                                text = "Likely causes: ${dtc.likelyCauses.joinToString(" · ")}",
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                        if (dtc.relatedPids.isNotEmpty()) {
                            TextButton(onClick = onOpenLive) {
                                Text("Monitor Related Live Sensors →")
                            }
                        }
                    }
                }
            }

            if (moduleScanResults.isNotEmpty()) {
                item(key = "module_scan_report") {
                    val respondingCount = moduleScanResults.count { it.responding }
                    val totalModuleDtcs = moduleScanResults.sumOf { it.dtcs.size }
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
                                    text = "Full-Vehicle Module Scan",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                AssistChip(
                                    onClick = {},
                                    label = { Text("$respondingCount/${moduleScanResults.size} ECUs · $totalModuleDtcs DTC") },
                                )
                            }
                            moduleScanResults.forEach { mod ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = "${mod.shortName} (${mod.txHeaderHex}) · ${mod.name}",
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium,
                                        )
                                        Text(
                                            text = if (!mod.responding) {
                                                "No response"
                                            } else if (mod.dtcs.isEmpty()) {
                                                "OK — no fault codes"
                                            } else {
                                                mod.dtcs.joinToString(" · ") { d ->
                                                    val tag = when {
                                                        d.active -> "Active"
                                                        d.pending -> "Pending"
                                                        else -> "Stored"
                                                    }
                                                    "${d.code} ($tag)"
                                                }
                                            },
                                            style = MaterialTheme.typography.bodySmall,
                                            color = if (mod.dtcs.isNotEmpty()) {
                                                MaterialTheme.colorScheme.error
                                            } else {
                                                MaterialTheme.colorScheme.onSurfaceVariant
                                            },
                                        )
                                    }
                                    Text(
                                        text = when {
                                            !mod.responding -> "OFF"
                                            mod.dtcs.isEmpty() -> "OK"
                                            else -> "${mod.dtcs.size} DTC"
                                        },
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.Bold,
                                        color = when {
                                            !mod.responding -> MaterialTheme.colorScheme.onSurfaceVariant
                                            mod.dtcs.isEmpty() -> MaterialTheme.colorScheme.secondary
                                            else -> MaterialTheme.colorScheme.error
                                        },
                                    )
                                }
                            }
                        }
                    }
                }
            }

            if (mode06Tests.isNotEmpty()) {
                item(key = "mode06_monitoring") {
                    val failCount = mode06Tests.count { !it.passed }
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
                                    text = "On-Board Monitoring (Mode 06)",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                AssistChip(
                                    onClick = {},
                                    label = {
                                        Text(
                                            if (failCount == 0) {
                                                "All ${mode06Tests.size} Pass"
                                            } else {
                                                "$failCount Failed"
                                            },
                                        )
                                    },
                                )
                            }
                            mode06Tests.forEach { t ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = t.monitorName,
                                            style = MaterialTheme.typography.bodyMedium,
                                            fontWeight = FontWeight.Medium,
                                        )
                                        Text(
                                            text = "${t.testName} · ${t.value} (limits ${t.min}–${t.max})",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                    Text(
                                        text = if (t.passed) "PASS" else "FAIL",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.Bold,
                                        color = if (t.passed) {
                                            MaterialTheme.colorScheme.secondary
                                        } else {
                                            MaterialTheme.colorScheme.error
                                        },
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
