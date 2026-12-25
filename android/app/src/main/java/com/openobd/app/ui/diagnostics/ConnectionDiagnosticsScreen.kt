package com.openobd.app.ui.diagnostics

import android.Manifest
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.openobd.app.core.ConnectionDiagnostics
import com.openobd.app.core.DiagLevel
import com.openobd.app.core.DiagSnapshot
import com.openobd.app.core.ObdCoreBridge
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

@Composable
fun ConnectionDiagnosticsScreen(
    bridge: ObdCoreBridge,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val last by bridge.lastAdapter.collectAsState()
    var address by remember { mutableStateOf("") }
    var snapshot by remember { mutableStateOf<DiagSnapshot?>(null) }
    var job by remember { mutableStateOf<Job?>(null) }
    var paired by remember { mutableStateOf(bridge.listPairedBluetoothDevices(context)) }

    BackHandler { onClose() }

    LaunchedEffect(last) {
        if (address.isBlank()) address = last?.addressOrHost.orEmpty()
    }

    val permLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        paired = bridge.listPairedBluetoothDevices(context)
    }

    fun start() {
        // Free the adapter: only one RFCOMM client can hold it.
        bridge.disconnect()
        job?.cancel()
        job = scope.launch {
            ConnectionDiagnostics(context.applicationContext).run(address) { snapshot = it }
        }
    }

    LazyColumn(
        modifier = modifier.fillMaxSize(),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text("Connection Diagnostics", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                TextButton(onClick = onClose) { Text("Close") }
            }
            Text(
                "Tests each link: phone → Bluetooth → adapter → car → ECU. Turn the ignition ON first. " +
                    "This disconnects any active session.",
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        item {
            OutlinedTextField(
                value = address,
                onValueChange = { address = it },
                label = { Text("Adapter MAC (AA:BB:CC:DD:EE:FF)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (paired.isEmpty() && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            item {
                OutlinedButton(onClick = {
                    permLauncher.launch(arrayOf(Manifest.permission.BLUETOOTH_CONNECT, Manifest.permission.BLUETOOTH_SCAN))
                }) { Text("Grant Bluetooth permission / load paired devices") }
            }
        }
        items(paired) { d ->
            OutlinedButton(onClick = { address = d.address }, modifier = Modifier.fillMaxWidth()) {
                Text("${d.name}  ${d.address}${if (d.isLikelyObd) "  (OBD?)" else ""}")
            }
        }
        item {
            val running = snapshot?.running == true
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = { start() }, enabled = !running && address.isNotBlank()) {
                    Text(if (snapshot == null) "Run diagnostics" else "Run again")
                }
                if (running) OutlinedButton(onClick = { job?.cancel() }) { Text("Stop") }
                snapshot?.let { s ->
                    OutlinedButton(onClick = { share(context, ConnectionDiagnostics.report(s)) }) { Text("Share report") }
                }
            }
        }
        snapshot?.let { snap ->
            items(snap.steps) { step ->
                val color = when (step.level) {
                    DiagLevel.OK -> Color(0xFF2E7D32)
                    DiagLevel.WARN -> Color(0xFFEF6C00)
                    DiagLevel.FAIL -> MaterialTheme.colorScheme.error
                    DiagLevel.RUNNING -> MaterialTheme.colorScheme.primary
                    else -> MaterialTheme.colorScheme.outline
                }
                Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant)) {
                    Column(Modifier.padding(12.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                            Text(step.title, fontWeight = FontWeight.SemiBold)
                            Text(step.level.name, color = color, fontWeight = FontWeight.Bold)
                        }
                        if (step.detail.isNotBlank()) Text(step.detail, style = MaterialTheme.typography.bodySmall)
                        step.hint?.let { Text("Fix: $it", style = MaterialTheme.typography.bodySmall, color = color) }
                    }
                }
            }
            snap.verdict?.let { v ->
                item {
                    Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer)) {
                        Text("Verdict: $v", Modifier.padding(12.dp), fontWeight = FontWeight.SemiBold)
                    }
                }
            }
            item { Text("Raw log", fontWeight = FontWeight.SemiBold) }
            items(snap.log) { line ->
                Text(line, fontFamily = FontFamily.Monospace, fontSize = 11.sp)
            }
        }
    }
}

private fun share(context: Context, text: String) {
    val send = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_TEXT, text)
    }
    context.startActivity(Intent.createChooser(send, "Share diagnostics").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}
