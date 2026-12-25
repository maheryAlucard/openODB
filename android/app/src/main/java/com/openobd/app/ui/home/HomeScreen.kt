package com.openobd.app.ui.home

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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.SimScenarioUi
import java.util.Locale

@Composable
fun HomeScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    onOpenFinder: () -> Unit,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
    onOpenGuidedCheck: (String) -> Unit,
) {
    val status by bridge.connectionStatus.collectAsState()
    val vin by bridge.vin.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val readiness by bridge.readiness.collectAsState()
    val supportedPidCount by bridge.supportedPidCount.collectAsState()
    val activeScenario by bridge.activeScenario.collectAsState()
    val activeFaultCount = dtcs.count { it.group == DtcGroup.ACTIVE }
    val connected = status == ConnectionStatus.CONNECTED_SIMULATOR

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item {
            Text(
                text = "OpenOBD",
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
            )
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
                    Icon(Icons.Outlined.Search, contentDescription = null)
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
                                ConnectionStatus.CONNECTING -> "Connecting…"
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
                            "Tap below to start offline demo mode or pair an ELM327 adapter."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                    )

                    if (connected && readiness != null) {
                        val r = readiness!!
                        Text(
                            text = "Readiness: ${r.readyCount}/${r.supportedCount} monitors ready · $supportedPidCount PIDs discovered",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = { bridge.toggleSimulatorConnection() }) {
                            Text(if (connected) "Disconnect" else "Try Demo ECU")
                        }
                        if (connected && activeFaultCount > 0) {
                            Button(onClick = onOpenDiagnose) {
                                Text("Inspect Faults")
                            }
                        }
                    }
                }
            }
        }

        // Demo Scenario Switcher when connected to Virtual ECU
        if (connected) {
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
                Text(
                    text = "View all",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.clickable(onClick = onOpenLive),
                )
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
                        Text(s.shortName, style = MaterialTheme.typography.labelSmall)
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
                    Text(check.summary, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}

private fun formatHomeValue(s: LiveSensorUi): String = when (s.pid) {
    0x0C, 0x0D -> String.format(Locale.US, "%.0f", s.value)
    else -> String.format(Locale.US, "%.1f", s.value)
}
