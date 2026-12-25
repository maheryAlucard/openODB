package com.openobd.app.ui.guided

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.GuidedCheckUi
import java.util.Locale

@Composable
fun GuidedCheckScreen(
    check: GuidedCheckUi,
    bridge: ObdCoreBridge,
    onBack: () -> Unit,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
) {
    val sensors by bridge.sensors.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val activeFaults = dtcs.count { it.group == DtcGroup.ACTIVE }
    val monitoredSensors = sensors.filter { it.pid in check.relatedPids }
    val completedSteps = remember(check.id) { mutableStateMapOf<Int, Boolean>() }

    Scaffold { innerPadding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "Back")
                    }
                    Column {
                        Text(
                            text = check.title,
                            style = MaterialTheme.typography.headlineSmall,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = check.summary,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }

            item {
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text("Active Fault Summary", style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            Text(
                                text = if (activeFaults == 0) "No active DTCs" else "$activeFaults active DTC(s) detected",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        AssistChip(
                            onClick = onOpenDiagnose,
                            label = { Text(if (activeFaults == 0) "PASS" else "CHECK") },
                            colors = AssistChipDefaults.assistChipColors(
                                labelColor = if (activeFaults == 0) {
                                    MaterialTheme.colorScheme.secondary
                                } else {
                                    MaterialTheme.colorScheme.error
                                },
                            ),
                        )
                    }
                }
            }

            item {
                Text(
                    text = "Step-by-Step Checklist · ${completedSteps.values.count { it }}/${check.steps.size} done",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            itemsIndexed(check.steps) { index, stepText ->
                val checked = completedSteps[index] == true
                OutlinedCard(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { completedSteps[index] = !checked },
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Checkbox(
                            checked = checked,
                            onCheckedChange = { completedSteps[index] = it },
                        )
                        Text(
                            text = "${index + 1}. $stepText",
                            style = MaterialTheme.typography.bodyLarge,
                            color = if (checked) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
                            textDecoration = if (checked) androidx.compose.ui.text.style.TextDecoration.LineThrough else null,
                        )
                    }
                }
            }

            if (monitoredSensors.isNotEmpty()) {
                item {
                    Text(
                        text = "Live Monitored Sensors",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                }

                items(monitoredSensors, key = { it.pid }) { s ->
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column {
                                Text(s.plainName, style = MaterialTheme.typography.bodyLarge)
                                Text(
                                    text = "${String.format(Locale.US, if (s.pid == 0x0C || s.pid == 0x0D) "%.0f" else "%.1f", s.value)} ${s.unit}",
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                            AssistChip(
                                onClick = onOpenLive,
                                label = { Text(if (s.isWarning) "WARN" else "OK") },
                                colors = AssistChipDefaults.assistChipColors(
                                    labelColor = if (s.isWarning) {
                                        MaterialTheme.colorScheme.error
                                    } else {
                                        MaterialTheme.colorScheme.secondary
                                    },
                                ),
                            )
                        }
                    }
                }
            }

            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Button(onClick = onOpenDiagnose, modifier = Modifier.weight(1f)) {
                        Text("Inspect Faults")
                    }
                    OutlinedButton(onClick = onOpenLive, modifier = Modifier.weight(1f)) {
                        Text("Live Charts")
                    }
                }
            }
        }
    }
}
