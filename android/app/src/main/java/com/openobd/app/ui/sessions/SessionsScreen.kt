package com.openobd.app.ui.sessions

import android.content.Intent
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
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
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
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.ConnectionStatus

@Composable
fun SessionsScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val status by bridge.connectionStatus.collectAsState()
    val vin by bridge.vin.collectAsState()
    val transportName by bridge.activeTransportName.collectAsState()
    val recording by bridge.recordingState.collectAsState()
    val savedVehicles by bridge.savedVehicles.collectAsState()
    var exportStatus by remember { mutableStateOf<String?>(null) }
    var editingVin by remember { mutableStateOf<String?>(null) }
    var editingLabel by remember { mutableStateOf("") }

    if (editingVin != null) {
        AlertDialog(
            onDismissRequest = { editingVin = null },
            title = { Text("Rename Vehicle") },
            text = {
                OutlinedTextField(
                    value = editingLabel,
                    onValueChange = { editingLabel = it },
                    label = { Text("Vehicle nickname") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        bridge.renameVehicle(editingVin!!, editingLabel)
                        editingVin = null
                    },
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(onClick = { editingVin = null }) {
                    Text("Cancel")
                }
            },
        )
    }

    val csvExporter = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/csv"),
    ) { uri ->
        if (uri != null) {
            runCatching {
                val csv = bridge.buildSessionCsv()
                context.contentResolver.openOutputStream(uri)?.use { stream ->
                    stream.write(csv.toByteArray(Charsets.UTF_8))
                }
                exportStatus = "Exported ${recording.sampleCount} row(s) to CSV."
            }.onFailure { err ->
                exportStatus = "Export failed: ${err.message}"
            }
        }
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Text(
                text = "Garage & Sessions",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
            )
        }

        // Live Telemetry Recorder & Export
        item {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant,
                ),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(
                                text = "Telemetry Recorder",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = if (recording.isRecording) {
                                    "Recording live samples…"
                                } else if (recording.sampleCount > 0) {
                                    "Ready to export ${recording.sampleCount} captured sample(s)."
                                } else {
                                    "Capture live sensor snapshots to CSV."
                                },
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                        AssistChip(
                            onClick = {},
                            label = {
                                Text(if (recording.isRecording) "REC · ${recording.sampleCount}" else "${recording.sampleCount} pts")
                            },
                        )
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = { bridge.toggleRecording() },
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (recording.isRecording) "Stop" else "Start Recording")
                        }
                        OutlinedButton(
                            onClick = { csvExporter.launch("openobd-session-${vin.take(8)}.csv") },
                            enabled = recording.sampleCount > 0,
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Export CSV")
                        }
                    }

                    OutlinedButton(
                        onClick = {
                            val report = bridge.buildHealthReportText()
                            val sendIntent = Intent(Intent.ACTION_SEND).apply {
                                type = "text/plain"
                                putExtra(Intent.EXTRA_SUBJECT, "OpenOBD Health Report · $vin")
                                putExtra(Intent.EXTRA_TEXT, report)
                            }
                            context.startActivity(Intent.createChooser(sendIntent, "Share Vehicle Health Report"))
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Share Health Report")
                    }

                    exportStatus?.let { msg ->
                        Text(
                            text = msg,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.secondary,
                        )
                    }
                }
            }
        }

        if (status == ConnectionStatus.CONNECTED_SIMULATOR || status == ConnectionStatus.CONNECTED_ADAPTER) {
            item {
                Text(
                    text = "Active Vehicle",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }
            item {
                OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text("Connected Session", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                        Text("VIN: $vin", style = MaterialTheme.typography.bodySmall)
                        Text("Adapter: $transportName", style = MaterialTheme.typography.labelSmall)
                    }
                }
            }
        }

        item {
            Text(
                text = "Saved Vehicles",
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
        }

        items(savedVehicles, key = { it.vin }) { v ->
            Card(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable {
                        editingVin = v.vin
                        editingLabel = v.label
                    },
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(v.label, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    Text("VIN: ${v.vin}", style = MaterialTheme.typography.bodySmall)
                    Text("${v.adapterName} · ${v.lastConnected} (tap to rename)", style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}
