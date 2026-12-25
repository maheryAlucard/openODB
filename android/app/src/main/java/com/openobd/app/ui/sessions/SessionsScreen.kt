package com.openobd.app.ui.sessions

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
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
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.openobd.app.core.CarDashboardPreferences
import com.openobd.app.core.DeviceFormFactor
import com.openobd.app.core.DisplayMode
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.ThemeOverride
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.ui.components.ActionResultBanner
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun SessionsScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    dashboardPrefs: CarDashboardPreferences? = null,
    detectedFormFactor: DeviceFormFactor = DeviceFormFactor.PHONE,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    val status by bridge.connectionStatus.collectAsState()
    val vin by bridge.vin.collectAsState()
    val transportName by bridge.activeTransportName.collectAsState()
    val recording by bridge.recordingState.collectAsState()
    val savedVehicles by bridge.savedVehicles.collectAsState()
    val savedSessions by bridge.savedSessions.collectAsState()
    val savedTrips by bridge.savedTrips.collectAsState()
    val dtcHistory by bridge.dtcHistory.collectAsState()
    val gpsEnabled by bridge.gpsEnabled.collectAsState()
    val gpsFix by bridge.latestGpsFix.collectAsState()
    val webhookConfig by bridge.webhookConfig.collectAsState()
    var webhookUrl by remember(webhookConfig.url) { mutableStateOf(webhookConfig.url) }
    var webhookToken by remember(webhookConfig.bearerToken) { mutableStateOf(webhookConfig.bearerToken) }
    var bannerMessage by remember { mutableStateOf<String?>(null) }
    var bannerIsError by remember { mutableStateOf(false) }
    val prevWebhookStatus = remember { mutableStateOf(webhookConfig.lastStatus) }

    fun showBanner(message: String, isError: Boolean = false) {
        bannerMessage = message
        bannerIsError = isError
        scope.launch { listState.animateScrollToItem(0) }
    }

    LaunchedEffect(webhookConfig.lastStatus) {
        val st = webhookConfig.lastStatus
        if (!st.isNullOrBlank() && st != prevWebhookStatus.value) {
            prevWebhookStatus.value = st
            val isErr = st.startsWith("Failed", ignoreCase = true) || st.startsWith("Enter ", ignoreCase = true)
            showBanner("Webhook: $st", isError = isErr)
        }
    }

    val gpsPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            bridge.setGpsEnabled(context, true)
            showBanner("GPS route correlation enabled.", isError = false)
        } else {
            showBanner("Location permission denied; GPS stays disabled.", isError = true)
        }
    }
    var pendingExportSessionId by remember { mutableStateOf<Long?>(null) }
    var editingVin by remember { mutableStateOf<String?>(null) }
    var editingLabel by remember { mutableStateOf("") }

    val dateFormatter = remember {
        SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US)
    }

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
        val sessionId = pendingExportSessionId
        pendingExportSessionId = null
        if (uri != null) {
            runCatching {
                val csv = bridge.buildSessionCsv(sessionId)
                context.contentResolver.openOutputStream(uri)?.use { stream ->
                    stream.write(csv.toByteArray(Charsets.UTF_8))
                }
                showBanner(
                    if (sessionId != null) {
                        "Exported saved session #$sessionId to CSV."
                    } else {
                        "Exported ${recording.sampleCount} row(s) to CSV."
                    },
                    isError = false,
                )
            }.onFailure { err ->
                showBanner("CSV export failed: ${err.message}", isError = true)
            }
        }
    }

    val jsonExporter = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/json"),
    ) { uri ->
        val sessionId = pendingExportSessionId
        pendingExportSessionId = null
        if (uri != null) {
            runCatching {
                val json = bridge.buildSessionJson(sessionId)
                context.contentResolver.openOutputStream(uri)?.use { stream ->
                    stream.write(json.toByteArray(Charsets.UTF_8))
                }
                showBanner(
                    if (sessionId != null) {
                        "Exported saved session #$sessionId to JSON."
                    } else {
                        "Exported ${recording.sampleCount} row(s) to JSON."
                    },
                    isError = false,
                )
            }.onFailure { err ->
                showBanner("JSON export failed: ${err.message}", isError = true)
            }
        }
    }

    val tripsCsvExporter = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/csv"),
    ) { uri ->
        if (uri != null) {
            runCatching {
                val csv = bridge.buildTripHistoryCsv()
                context.contentResolver.openOutputStream(uri)?.use { stream ->
                    stream.write(csv.toByteArray(Charsets.UTF_8))
                }
                showBanner("Exported ${savedTrips.size} trip(s) to CSV.", isError = false)
            }.onFailure { err ->
                showBanner("Trip CSV export failed: ${err.message}", isError = true)
            }
        }
    }

    LazyColumn(
        state = listState,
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

        bannerMessage?.let { msg ->
            item(key = "banner") {
                ActionResultBanner(
                    title = if (bannerIsError) "Action Failed" else "Action Complete",
                    message = msg,
                    isError = bannerIsError,
                    onDismiss = { bannerMessage = null },
                )
            }
        }

        if (dashboardPrefs != null) {
            item(key = "display_head_unit_mode") {
                val carPrefs by dashboardPrefs.prefs.collectAsState()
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
                        Text(
                            text = "Display & Head-Unit Mode",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "Detected: ${detectedFormFactor.label}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(
                            text = "Layout mode",
                            style = MaterialTheme.typography.labelLarge,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            DisplayMode.entries.forEach { mode ->
                                FilterChip(
                                    selected = carPrefs.displayMode == mode,
                                    onClick = { dashboardPrefs.setDisplayMode(mode) },
                                    label = { Text(mode.label) },
                                )
                            }
                        }
                        Text(
                            text = "Theme",
                            style = MaterialTheme.typography.labelLarge,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            ThemeOverride.entries.forEach { theme ->
                                FilterChip(
                                    selected = carPrefs.themeOverride == theme,
                                    onClick = { dashboardPrefs.setThemeOverride(theme) },
                                    label = { Text(theme.label) },
                                )
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Keep screen awake in Car Mode",
                                style = MaterialTheme.typography.bodyMedium,
                            )
                            Switch(
                                checked = carPrefs.keepScreenOnInCarMode,
                                onCheckedChange = { dashboardPrefs.setKeepScreenOnInCarMode(it) },
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Auto-reconnect last adapter on launch",
                                style = MaterialTheme.typography.bodyMedium,
                            )
                            Switch(
                                checked = carPrefs.autoReconnectOnLaunch,
                                onCheckedChange = { dashboardPrefs.setAutoReconnectOnLaunch(it) },
                            )
                        }
                    }
                }
            }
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
                                    "Recording live samples to local SQLite…"
                                } else if (recording.sampleCount > 0) {
                                    "Ready to export ${recording.sampleCount} captured sample(s)."
                                } else {
                                    "Capture live sensor snapshots to SQLite, CSV, or JSON."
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

                    Button(
                        onClick = { bridge.toggleRecording() },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(if (recording.isRecording) "Stop Recording" else "Start Recording")
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = {
                                pendingExportSessionId = null
                                csvExporter.launch("openobd-session-${vin.take(8)}.csv")
                            },
                            enabled = recording.sampleCount > 0,
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Export CSV")
                        }
                        OutlinedButton(
                            onClick = {
                                pendingExportSessionId = null
                                jsonExporter.launch("openobd-session-${vin.take(8)}.json")
                            },
                            enabled = recording.sampleCount > 0,
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Export JSON")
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
                }
            }
        }

        // Optional Telemetry Extensions (GPS + Home Assistant / Webhook)
        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = "Telemetry Extensions",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "GPS Route Correlation",
                                style = MaterialTheme.typography.titleSmall,
                            )
                            Text(
                                text = if (gpsEnabled) {
                                    gpsFix?.let {
                                        "Speed ${String.format(Locale.US, "%.1f", it.speedKmh)} km/h · Alt ${String.format(Locale.US, "%.0f", it.altitudeM)} m"
                                    } ?: "Waiting for GPS fix…"
                                } else {
                                    "Opt-in: append GPS speed, altitude & coords to logs"
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = gpsEnabled,
                            onCheckedChange = { enable ->
                                if (!enable) {
                                    bridge.setGpsEnabled(context, false)
                                } else if (ContextCompat.checkSelfPermission(
                                        context,
                                        Manifest.permission.ACCESS_FINE_LOCATION,
                                    ) == PackageManager.PERMISSION_GRANTED
                                ) {
                                    bridge.setGpsEnabled(context, true)
                                } else {
                                    gpsPermissionLauncher.launch(Manifest.permission.ACCESS_FINE_LOCATION)
                                }
                            },
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Home Assistant / Webhook",
                                style = MaterialTheme.typography.titleSmall,
                            )
                            Text(
                                text = "POST JSON telemetry every 5s while streaming",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = webhookConfig.enabled,
                            onCheckedChange = { enable ->
                                bridge.updateWebhookConfig(enable, webhookUrl, webhookToken)
                            },
                        )
                    }

                    OutlinedTextField(
                        value = webhookUrl,
                        onValueChange = { webhookUrl = it },
                        label = { Text("Webhook URL") },
                        placeholder = { Text("https://ha.local/api/webhook/openobd") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = webhookToken,
                        onValueChange = { webhookToken = it },
                        label = { Text("Bearer Token (optional)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(
                            onClick = {
                                bridge.updateWebhookConfig(webhookConfig.enabled, webhookUrl, webhookToken)
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Save")
                        }
                        Button(
                            onClick = {
                                bridge.updateWebhookConfig(webhookConfig.enabled, webhookUrl, webhookToken)
                                bridge.testWebhookPublish()
                            },
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Test Publish")
                        }
                    }
                    webhookConfig.lastStatus?.let { st ->
                        Text(
                            text = st,
                            style = MaterialTheme.typography.bodySmall,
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
                        Text("Adapter: $transportName", style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
        }

        if (savedTrips.isNotEmpty()) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Trip History",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    TextButton(onClick = { tripsCsvExporter.launch("openobd-trips.csv") }) {
                        Text("Export CSV")
                    }
                }
            }

            items(savedTrips, key = { "trip-${it.id}" }) { trip ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = String.format(
                                    Locale.US,
                                    "%.2f km · %.2f L · $%.2f",
                                    trip.distanceKm,
                                    trip.fuelUsedL,
                                    trip.tripCost,
                                ),
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                            val eco = trip.avgLPer100Km?.let { l100 ->
                                String.format(Locale.US, "%.1f L/100km", l100)
                            } ?: "—"
                            Text(
                                text = "${trip.vin.takeLast(6)} · $eco · ${dateFormatter.format(Date(trip.endedAtMs))}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        TextButton(onClick = { bridge.deleteSavedTrip(trip.id) }) {
                            Text("Delete", color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
        }

        if (savedSessions.isNotEmpty()) {
            item {
                Text(
                    text = "Recorded Sessions",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            items(savedSessions, key = { "session-${it.id}" }) { session ->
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
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "Session #${session.id} · ${session.vin.takeLast(6)}",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Text(
                                    text = "${session.adapterName} · ${dateFormatter.format(Date(session.startedAtMs))}",
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                            AssistChip(
                                onClick = {},
                                label = { Text("${session.sampleCount} pts") },
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            TextButton(
                                onClick = {
                                    pendingExportSessionId = session.id
                                    csvExporter.launch("openobd-session-${session.id}.csv")
                                },
                                enabled = session.sampleCount > 0,
                            ) {
                                Text("CSV")
                            }
                            TextButton(
                                onClick = {
                                    pendingExportSessionId = session.id
                                    jsonExporter.launch("openobd-session-${session.id}.json")
                                },
                                enabled = session.sampleCount > 0,
                            ) {
                                Text("JSON")
                            }
                            TextButton(
                                onClick = { bridge.deleteSavedSession(session.id) },
                            ) {
                                Text("Delete", color = MaterialTheme.colorScheme.error)
                            }
                        }
                    }
                }
            }
        }

        if (dtcHistory.isNotEmpty()) {
            item {
                Text(
                    text = "DTC Scan History",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            items(dtcHistory, key = { "dtc-${it.id}" }) { entry ->
                OutlinedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "${entry.code} · ${entry.status}",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                            )
                            Text(
                                text = dateFormatter.format(Date(entry.seenAtMs)),
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                        Text(entry.title, style = MaterialTheme.typography.bodySmall)
                        Text(
                            text = "VIN: ${entry.vin}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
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
                    Text("${v.adapterName} · ${v.lastConnected} (tap to rename)", style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
