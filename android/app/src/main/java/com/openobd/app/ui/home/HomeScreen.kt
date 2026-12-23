package com.openobd.app.ui.home

import androidx.compose.foundation.clickable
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
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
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

@Composable
fun HomeScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    onOpenFinder: () -> Unit,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
) {
    val status by bridge.connectionStatus.collectAsState()
    val vin by bridge.vin.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val activeFaultCount = dtcs.count { it.group == DtcGroup.ACTIVE }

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
                    val connected = status == ConnectionStatus.CONNECTED_SIMULATOR
                    Text(
                        text = if (connected) "Connected · Virtual ECU" else "Not connected",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = if (connected) {
                            "VIN $vin · $activeFaultCount active fault(s)"
                        } else {
                            "Tap below to start offline demo mode or pair an ELM327 adapter."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = { bridge.toggleSimulatorConnection() }) {
                            Text(if (connected) "Disconnect" else "Try Demo ECU")
                        }
                        if (activeFaultCount > 0) {
                            Button(onClick = onOpenDiagnose) {
                                Text("Inspect Faults")
                            }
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
                        text = "${s.value} ${s.unit}",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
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
                    .clickable(onClick = onOpenDiagnose),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Text(check.title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    Text(check.summary, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
