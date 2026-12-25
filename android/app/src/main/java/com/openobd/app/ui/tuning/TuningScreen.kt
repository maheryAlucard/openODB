package com.openobd.app.ui.tuning

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.ExpandLess
import androidx.compose.material.icons.outlined.ExpandMore
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DynoPointUi
import com.openobd.app.model.ServiceRoutineUi
import com.openobd.app.model.VehicleDynamicsUi
import com.openobd.app.ui.components.ActionResultBanner
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.max

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TuningScreen(
    bridge: ObdCoreBridge,
    onClose: () -> Unit,
    onOpenEcuFlash: () -> Unit = {},
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    val status by bridge.connectionStatus.collectAsState()
    val connected = status == ConnectionStatus.CONNECTED_SIMULATOR ||
        status == ConnectionStatus.CONNECTED_ADAPTER
    val activeProfileId by bridge.activeTunerProfileId.collectAsState()
    val strip by bridge.tunerLiveStrip.collectAsState()
    val accelRuns by bridge.accelRuns.collectAsState()
    val lastDyno by bridge.lastDynoPull.collectAsState()
    val dynamics by bridge.vehicleDynamics.collectAsState()
    val ecuIdentity by bridge.ecuIdentity.collectAsState()
    val lastRoutineOutcome by bridge.lastRoutineOutcome.collectAsState()
    val isSimulator = status == ConnectionStatus.CONNECTED_SIMULATOR

    var bannerMessage by remember { mutableStateOf<String?>(null) }
    var bannerIsError by remember { mutableStateOf(false) }
    var showDynamicsEditor by remember { mutableStateOf(false) }
    var pendingRoutine by remember { mutableStateOf<ServiceRoutineUi?>(null) }
    val prevRoutineOutcome = remember { mutableStateOf(lastRoutineOutcome) }

    fun showBanner(message: String, isError: Boolean = false) {
        bannerMessage = message
        bannerIsError = isError
        scope.launch { listState.animateScrollToItem(0) }
    }

    LaunchedEffect(lastRoutineOutcome) {
        val current = lastRoutineOutcome
        if (current != null && current != prevRoutineOutcome.value) {
            prevRoutineOutcome.value = current
            showBanner(current.message, isError = !current.succeeded)
        }
    }

    var weightText by remember(dynamics) { mutableStateOf(formatNum(dynamics.curbWeightKg, 0)) }
    var cdText by remember(dynamics) { mutableStateOf(formatNum(dynamics.dragCoefficient, 2)) }
    var areaText by remember(dynamics) { mutableStateOf(formatNum(dynamics.frontalAreaM2, 2)) }
    var lossText by remember(dynamics) { mutableStateOf(formatNum(dynamics.drivetrainLossPct, 1)) }
    var wotText by remember(dynamics) { mutableStateOf(formatNum(dynamics.wotThrottleThresholdPct, 0)) }

    val csvExporter = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/csv"),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            val csv = bridge.exportTunerCsv(includeDerived = true)
            if (csv.isBlank()) {
                showBanner("No samples recorded yet — connect and poll first.", isError = true)
                return@rememberLauncherForActivityResult
            }
            context.contentResolver.openOutputStream(uri)?.use { stream ->
                stream.write(csv.toByteArray(Charsets.UTF_8))
            } ?: error("Unable to open destination file")
            showBanner("Saved Datazap CSV (${csv.lines().count { it.isNotBlank() } - 1} rows)", isError = false)
        }.onFailure { err ->
            showBanner("Export failed: ${err.message ?: "unknown error"}", isError = true)
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("Performance & Tuning") },
                navigationIcon = {
                    IconButton(onClick = onClose) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "Back")
                    }
                },
                actions = {
                    if (!connected) {
                        TextButton(onClick = { bridge.startStage1Demo() }) {
                            Text("Stage 1 Demo")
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

            // 1. Tuner Log Mode Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text(
                            text = "1-Tap Tuner Log Mode",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(bridge.tunerProfiles) { profile ->
                                val selected = activeProfileId == profile.id
                                FilterChip(
                                    selected = selected,
                                    onClick = {
                                        if (selected) {
                                            bridge.deactivateTunerProfile()
                                        } else {
                                            bridge.activateTunerProfile(profile.id)
                                        }
                                    },
                                    label = { Text("${profile.name} (${profile.pidCount})") },
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            MetricTile("Boost", strip.boostKpa?.let { formatNum(it, 1) } ?: "--", "kPa", Modifier.weight(1f))
                            MetricTile("AFR", strip.afr?.let { formatNum(it, 2) } ?: "--", "gas", Modifier.weight(1f))
                            MetricTile("Timing", strip.timingDeg?.let { formatNum(it, 1) } ?: "--", "°", Modifier.weight(1f))
                            val trimText = if (strip.stftPct != null || strip.ltftPct != null) {
                                "${strip.stftPct?.let { formatNum(it, 1) } ?: "--"} / ${strip.ltftPct?.let { formatNum(it, 1) } ?: "--"}"
                            } else {
                                "--"
                            }
                            MetricTile("STFT/LTFT", trimText, "%", Modifier.weight(1f))
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Button(
                                onClick = {
                                    val stamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date())
                                    csvExporter.launch("openobd_tuner_$stamp.csv")
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Outlined.Download, contentDescription = null)
                                Spacer(Modifier.padding(start = 6.dp))
                                Text("Export Datazap CSV")
                            }
                        }
                    }
                }
            }

            // 2. Acceleration Timers Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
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
                                    text = "Acceleration Timers",
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Text(
                                    text = "Live speed: ${strip.speedKmh?.let { "${formatNum(it, 0)} km/h" } ?: "--"}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                            TextButton(onClick = { bridge.resetPerformanceRuns() }) {
                                Text("Reset")
                            }
                        }

                        if (accelRuns.isEmpty()) {
                            Text(
                                text = "Waiting for a launch (<= 1 km/h) or rolling pull (100–200 km/h, 60–130 mph).",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            accelRuns.forEach { run ->
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = run.metricLabel,
                                        style = MaterialTheme.typography.bodyLarge,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    val detail = if (run.isDistanceRun) {
                                        "${formatNum(run.elapsedSec, 2)} s @ ${formatNum(run.endSpeedKmh, 1)} km/h"
                                    } else {
                                        "${formatNum(run.elapsedSec, 2)} s"
                                    }
                                    Text(
                                        text = detail,
                                        style = MaterialTheme.typography.titleMedium,
                                        color = MaterialTheme.colorScheme.primary,
                                    )
                                }
                            }
                        }
                    }
                }
            }

            // 3. Virtual Dyno Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Virtual Dyno",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            OutlinedButton(onClick = { bridge.finishVirtualDynoPull() }) {
                                Text("Finish Pull")
                            }
                        }

                        val pull = lastDyno
                        if (pull == null) {
                            Text(
                                text = "Hold wide-open throttle (>= ${formatNum(dynamics.wotThrottleThresholdPct, 0)}%) in one gear, then lift off or tap Finish Pull.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                MetricTile(
                                    "Peak WHP",
                                    formatNum(pull.peakWheelHp, 0),
                                    "@ ${formatNum(pull.peakWheelHpRpm, 0)} RPM",
                                    Modifier.weight(1f),
                                )
                                MetricTile(
                                    "Crank HP",
                                    formatNum(pull.peakCrankHp, 0),
                                    "est. (${formatNum(dynamics.drivetrainLossPct, 0)}% loss)",
                                    Modifier.weight(1f),
                                )
                                MetricTile(
                                    "Peak WTQ",
                                    formatNum(pull.peakWheelTorqueNm, 0),
                                    "Nm @ ${formatNum(pull.peakTorqueRpm, 0)}",
                                    Modifier.weight(1f),
                                )
                            }

                            DynoChart(
                                points = pull.points,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(180.dp),
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                val minRpm = pull.points.minOfOrNull { it.rpm } ?: 0f
                                val maxRpm = pull.points.maxOfOrNull { it.rpm } ?: 0f
                                Text(
                                    text = "${minRpm.toInt()} RPM",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Text(
                                    text = "WHP (blue) · WTQ Nm (amber)",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                                Text(
                                    text = "${maxRpm.toInt()} RPM",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }

                        // Collapsible Vehicle Weight & Aero editor
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "Vehicle Weight & Aero",
                                style = MaterialTheme.typography.labelLarge,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            IconButton(onClick = { showDynamicsEditor = !showDynamicsEditor }) {
                                Icon(
                                    imageVector = if (showDynamicsEditor) Icons.Outlined.ExpandLess else Icons.Outlined.ExpandMore,
                                    contentDescription = if (showDynamicsEditor) "Collapse" else "Expand",
                                )
                            }
                        }

                        if (showDynamicsEditor) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                NumberField("Weight (kg)", weightText, { weightText = it }, Modifier.weight(1f))
                                NumberField("Drag Cd", cdText, { cdText = it }, Modifier.weight(1f))
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                NumberField("Area (m²)", areaText, { areaText = it }, Modifier.weight(1f))
                                NumberField("Loss (%)", lossText, { lossText = it }, Modifier.weight(1f))
                            }
                            NumberField("WOT Threshold (%)", wotText, { wotText = it }, Modifier.fillMaxWidth())
                            Button(
                                onClick = {
                                    bridge.updateVehicleDynamics(
                                        VehicleDynamicsUi(
                                            curbWeightKg = weightText.toDoubleOrNull() ?: dynamics.curbWeightKg,
                                            dragCoefficient = cdText.toDoubleOrNull() ?: dynamics.dragCoefficient,
                                            frontalAreaM2 = areaText.toDoubleOrNull() ?: dynamics.frontalAreaM2,
                                            rollingResistance = dynamics.rollingResistance,
                                            drivetrainLossPct = (lossText.toDoubleOrNull() ?: dynamics.drivetrainLossPct).coerceIn(0.0, 50.0),
                                            airDensityKgM3 = dynamics.airDensityKgM3,
                                            wotThrottleThresholdPct = (wotText.toDoubleOrNull() ?: dynamics.wotThrottleThresholdPct).coerceIn(30.0, 100.0),
                                        ),
                                    )
                                    showDynamicsEditor = false
                                    showBanner("Vehicle dynamics saved.", isError = false)
                                },
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Save Vehicle Dynamics")
                            }
                        }
                    }
                }
            }

            // 4. ECU Identification (UDS 0x22) Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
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
                                text = "ECU Identification (UDS 0x22)",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            TextButton(
                                onClick = { bridge.refreshEcuIdentity() },
                                enabled = connected,
                            ) {
                                Text("Refresh")
                            }
                        }

                        val id = ecuIdentity
                        if (id == null) {
                            Text(
                                text = if (connected) {
                                    "Tap Refresh to read UDS identification DIDs."
                                } else {
                                    "Connect to a vehicle or Stage 1 Demo ECU to read HW/SW and Calibration IDs."
                                },
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        } else {
                            IdentityRow("HW Part No.", id.hardwareNumber)
                            IdentityRow("SW Part No.", id.softwareNumber)
                            IdentityRow("App SW ID", id.appSoftwareId)
                            IdentityRow("Calibration ID", id.calibrationId)
                            IdentityRow("Bootloader ID", id.bootSoftwareId)
                            IdentityRow("Flash Counter", id.flashCounter?.toString())
                        }
                    }
                }
            }

            // 5. Guarded Service & Adaptation Routines Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = "Service & Adaptation Routines",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "Guarded checks require Key ON, Engine OFF (RPM ≤ 10) and battery ≥ 12.2 V.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )

                        bridge.serviceRoutines.forEach { routine ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f).padding(end = 8.dp)) {
                                    Text(
                                        text = "${routine.title} (${routine.routineIdHex})",
                                        style = MaterialTheme.typography.bodyLarge,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Text(
                                        text = routine.description,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                OutlinedButton(
                                    onClick = { pendingRoutine = routine },
                                    enabled = connected,
                                ) {
                                    Text("Run")
                                }
                            }
                        }
                    }
                }
            }

            // 6. Opt-in ECU Flasher (Advanced) Entry Card
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "ECU Flasher (Advanced, Opt-In)",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "Hardware-qualified flashing with mandatory stock ROM backup, CRC-32 validation, recovery restore, and audit log.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        OutlinedButton(
                            onClick = onOpenEcuFlash,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Open ECU Flasher")
                        }
                    }
                }
            }

            item { Spacer(Modifier.height(16.dp)) }
        }
    }

    pendingRoutine?.let { routine ->
        AlertDialog(
            onDismissRequest = { pendingRoutine = null },
            title = { Text("Run ${routine.title}?") },
            text = {
                Text(
                    "Confirm Key ON, Engine OFF (0 RPM) and battery voltage is at least 12.2 V before starting routine ${routine.routineIdHex}.",
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        bridge.runServiceRoutine(routine.id, simulateKoeo = isSimulator)
                        pendingRoutine = null
                    },
                ) {
                    Text(if (isSimulator) "Run (Demo KOEO)" else "Confirm & Run")
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingRoutine = null }) {
                    Text("Cancel")
                }
            },
        )
    }
}

@Composable
private fun IdentityRow(label: String, value: String?) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value ?: "—",
            style = MaterialTheme.typography.bodyMedium,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun MetricTile(
    label: String,
    value: String,
    unit: String,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = unit,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun NumberField(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        modifier = modifier,
    )
}

@Composable
private fun DynoChart(
    points: List<DynoPointUi>,
    modifier: Modifier = Modifier,
) {
    val hpColor = MaterialTheme.colorScheme.primary
    val tqColor = MaterialTheme.colorScheme.tertiary
    val gridColor = MaterialTheme.colorScheme.outlineVariant

    Canvas(modifier = modifier) {
        if (points.size < 2) return@Canvas
        val minRpm = points.minOf { it.rpm }
        val maxRpm = max(points.maxOf { it.rpm }, minRpm + 1f)
        val maxY = max(
            points.maxOf { max(it.wheelHp, it.wheelTorqueNm) },
            10f,
        ) * 1.1f

        val hLines = 4
        for (i in 0..hLines) {
            val y = size.height * i / hLines
            drawLine(gridColor, Offset(0f, y), Offset(size.width, y), strokeWidth = 1.5f)
        }

        val sorted = points.sortedBy { it.rpm }
        val hpPath = Path()
        val tqPath = Path()
        sorted.forEachIndexed { idx, p ->
            val x = ((p.rpm - minRpm) / (maxRpm - minRpm)) * size.width
            val yHp = size.height - (p.wheelHp / maxY) * size.height
            val yTq = size.height - (p.wheelTorqueNm / maxY) * size.height
            if (idx == 0) {
                hpPath.moveTo(x, yHp)
                tqPath.moveTo(x, yTq)
            } else {
                hpPath.lineTo(x, yHp)
                tqPath.lineTo(x, yTq)
            }
        }

        drawPath(hpPath, hpColor, style = Stroke(width = 5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
        drawPath(tqPath, tqColor, style = Stroke(width = 5f, cap = StrokeCap.Round, join = StrokeJoin.Round))
    }
}

private fun formatNum(value: Double, decimals: Int): String =
    String.format(Locale.US, "%.${decimals}f", value)
