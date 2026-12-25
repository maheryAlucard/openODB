package com.openobd.app.ui.live

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.ActivityInfo
import android.view.WindowManager
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items as gridItems
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.AlertThresholdUi
import com.openobd.app.model.FuelTypeUi
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.TripConfigUi
import java.util.Locale

private enum class LiveViewMode {
    CHARTS,
    GAUGES,
}

@Composable
fun LiveDashboardScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    onOpenFinder: () -> Unit,
) {
    val sensors by bridge.sensors.collectAsState()
    val thresholds by bridge.alertThresholds.collectAsState()
    val tripSnapshot by bridge.tripSnapshot.collectAsState()
    val tripConfig by bridge.tripConfig.collectAsState()
    val oemName by bridge.oemName.collectAsState()
    val oemPidReadings by bridge.oemPidReadings.collectAsState()
    val linkTuning by bridge.linkTuning.collectAsState()
    var viewMode by remember { mutableStateOf(LiveViewMode.CHARTS) }
    var hudMirror by remember { mutableStateOf(false) }
    var editingSensor by remember { mutableStateOf<LiveSensorUi?>(null) }
    var minInput by remember { mutableStateOf("") }
    var maxInput by remember { mutableStateOf("") }
    var showTripSettings by remember { mutableStateOf(false) }
    var priceInput by remember(tripConfig.fuelPricePerLiter) {
        mutableStateOf(String.format(Locale.US, "%.2f", tripConfig.fuelPricePerLiter))
    }
    var dispInput by remember(tripConfig.engineDisplacementL) {
        mutableStateOf(String.format(Locale.US, "%.1f", tripConfig.engineDisplacementL))
    }
    var selectedFuel by remember(tripConfig.fuelType) { mutableStateOf(tripConfig.fuelType) }
    var selectedOemOverride by remember { mutableStateOf<String?>(null) }

    val view = LocalView.current
    val activity = LocalContext.current.findActivity()
    val isWideScreen = LocalConfiguration.current.screenWidthDp >= 600

    DisposableEffect(view, activity, hudMirror) {
        view.keepScreenOn = hudMirror
        val originalOrientation = activity?.requestedOrientation
        val originalBrightness = activity?.window?.attributes?.screenBrightness
        if (hudMirror && activity != null) {
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            activity.window.attributes = activity.window.attributes.apply {
                screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_FULL
            }
        }
        onDispose {
            view.keepScreenOn = false
            if (hudMirror && activity != null) {
                if (originalOrientation != null) {
                    activity.requestedOrientation = originalOrientation
                }
                if (originalBrightness != null) {
                    activity.window.attributes = activity.window.attributes.apply {
                        screenBrightness = originalBrightness
                    }
                }
            }
        }
    }

    if (showTripSettings) {
        AlertDialog(
            onDismissRequest = { showTripSettings = false },
            title = { Text("Trip & Fuel Settings") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        FuelTypeUi.entries.forEach { fuel ->
                            FilterChip(
                                selected = selectedFuel == fuel,
                                onClick = { selectedFuel = fuel },
                                label = { Text(fuel.label) },
                            )
                        }
                    }
                    OutlinedTextField(
                        value = priceInput,
                        onValueChange = { priceInput = it },
                        label = { Text("Fuel price / L") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = dispInput,
                        onValueChange = { dispInput = it },
                        label = { Text("Engine displacement (L)") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        bridge.updateTripConfig(
                            TripConfigUi(
                                fuelType = selectedFuel,
                                fuelPricePerLiter = priceInput.toDoubleOrNull()?.coerceAtLeast(0.0)
                                    ?: tripConfig.fuelPricePerLiter,
                                engineDisplacementL = dispInput.toDoubleOrNull()?.coerceAtLeast(0.5)
                                    ?: tripConfig.engineDisplacementL,
                                volumetricEfficiency = tripConfig.volumetricEfficiency,
                            ),
                        )
                        showTripSettings = false
                    },
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(onClick = { showTripSettings = false }) {
                    Text("Cancel")
                }
            },
        )
    }

    if (editingSensor != null) {
        val target = editingSensor!!
        AlertDialog(
            onDismissRequest = { editingSensor = null },
            title = { Text("Alert Limits · ${target.shortName}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "Highlight ${target.plainName} when outside these limits (leave blank to disable).",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    OutlinedTextField(
                        value = minInput,
                        onValueChange = { minInput = it },
                        label = { Text("Min Alert (${target.unit})") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = maxInput,
                        onValueChange = { maxInput = it },
                        label = { Text("Max Alert (${target.unit})") },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        bridge.updateAlertThreshold(
                            pid = target.pid,
                            min = minInput.trim().toDoubleOrNull(),
                            max = maxInput.trim().toDoubleOrNull(),
                        )
                        editingSensor = null
                    },
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                Row {
                    TextButton(
                        onClick = {
                            bridge.resetAlertThreshold(target.pid)
                            editingSensor = null
                        },
                    ) {
                        Text("Reset")
                    }
                    TextButton(onClick = { editingSensor = null }) {
                        Text("Cancel")
                    }
                }
            },
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp)
            .graphicsLayer { scaleX = if (hudMirror) -1f else 1f },
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Live Telemetry",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.Bold,
            )
            IconButton(onClick = onOpenFinder) {
                Icon(Icons.Outlined.Search, contentDescription = "Smart Finder")
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = viewMode == LiveViewMode.CHARTS,
                onClick = { viewMode = LiveViewMode.CHARTS },
                label = { Text("Charts") },
            )
            FilterChip(
                selected = viewMode == LiveViewMode.GAUGES,
                onClick = { viewMode = LiveViewMode.GAUGES },
                label = { Text("Gauges") },
            )
            FilterChip(
                selected = hudMirror,
                onClick = { hudMirror = !hudMirror },
                label = { Text(if (hudMirror) "HUD Active" else "HUD Mirror") },
            )
        }

        val renderSensorCard: @Composable (LiveSensorUi) -> Unit = { s ->
            val threshold = thresholds[s.pid]
            val accentColor = if (s.isWarning) {
                MaterialTheme.colorScheme.error
            } else {
                MaterialTheme.colorScheme.primary
            }
            val openEditor = {
                editingSensor = s
                minInput = threshold?.min?.let { formatLimit(it) } ?: ""
                maxInput = threshold?.max?.let { formatLimit(it) } ?: ""
            }

            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = if (s.isWarning) {
                    CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer.copy(alpha = 0.35f),
                    )
                } else {
                    CardDefaults.cardColors()
                },
            ) {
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
                            Text(s.plainName, style = MaterialTheme.typography.titleMedium)
                            Text(
                                text = "PID 01${s.pid.toString(16).uppercase().padStart(2, '0')} · ${s.shortName}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            if (s.isWarning) {
                                Text(
                                    text = "Out of alert range",
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.Bold,
                                    color = MaterialTheme.colorScheme.error,
                                )
                            }
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(
                                text = "${formatSensorValue(s)} ${s.unit}",
                                style = MaterialTheme.typography.headlineMedium,
                                fontWeight = FontWeight.Bold,
                                color = accentColor,
                            )
                            TextButton(onClick = openEditor) {
                                Text("Alerts")
                            }
                        }
                    }

                    if (viewMode == LiveViewMode.CHARTS) {
                        Spacer(modifier = Modifier.height(4.dp))
                        SensorLineChart(
                            samples = s.history,
                            lineColor = accentColor,
                            gridColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f),
                            unit = s.unit,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    } else {
                        SensorGaugeView(
                            sensor = s,
                            threshold = threshold,
                            accentColor = accentColor,
                            trackColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.14f),
                            warningColor = MaterialTheme.colorScheme.error,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }

        if (isWideScreen) {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                gridItems(sensors, key = { it.pid }) { s -> renderSensorCard(s) }
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                item(key = "trip_computer") {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.surfaceVariant,
                        ),
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "Trip Computer · ${tripConfig.fuelType.label}",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Row {
                                    TextButton(onClick = { showTripSettings = true }) { Text("Fuel") }
                                    TextButton(onClick = { bridge.saveAndResetTrip() }) { Text("Save & Reset") }
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(
                                    text = tripSnapshot.instantLPer100Km?.let {
                                        String.format(Locale.US, "%.1f L/100km", it)
                                    } ?: String.format(Locale.US, "%.1f L/h", tripSnapshot.instantLPerHour),
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.Bold,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                Text(
                                    text = String.format(
                                        Locale.US,
                                        "%.2f km · %.2f L · $%.2f",
                                        tripSnapshot.distanceKm,
                                        tripSnapshot.fuelUsedL,
                                        tripSnapshot.tripCost,
                                    ),
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                            val avgText = tripSnapshot.avgLPer100Km?.let { l100 ->
                                val mpg = tripSnapshot.avgMpgUs ?: 0.0
                                String.format(Locale.US, "Avg %.1f L/100km (%.1f MPG)", l100, mpg)
                            } ?: "Avg pending distance…"
                            val rttText = linkTuning.avgRttMs?.let { rtt ->
                                String.format(
                                    Locale.US,
                                    "Link %.0f ms · batch %d",
                                    rtt,
                                    linkTuning.recommendedBatchSize,
                                )
                            } ?: "Link tuning…"
                            Text(
                                text = "$avgText · $rttText${if (tripSnapshot.usedMafFallback) " · MAP est." else ""}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }

                items(sensors, key = { it.pid }) { s -> renderSensorCard(s) }

                item(key = "oem_mode22") {
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "OEM Mode 22 · ${oemName ?: "Auto"}",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                TextButton(onClick = { bridge.refreshOemPids(selectedOemOverride) }) {
                                    Text("Refresh")
                                }
                            }
                            val oemChoices = listOf(
                                null to "Auto",
                                "vag" to "VAG",
                                "bmw" to "BMW",
                                "toyota" to "Toyota",
                                "gm" to "GM",
                            )
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                items(oemChoices) { (key, label) ->
                                    FilterChip(
                                        selected = selectedOemOverride == key,
                                        onClick = {
                                            selectedOemOverride = key
                                            bridge.refreshOemPids(key)
                                        },
                                        label = { Text(label) },
                                    )
                                }
                            }
                            if (oemPidReadings.isEmpty()) {
                                Text(
                                    text = "Select an OEM pack (VAG, BMW, Toyota, GM) or connect a supported VIN.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            } else {
                                oemPidReadings.forEach { r ->
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(r.plainName, style = MaterialTheme.typography.bodyMedium)
                                            Text(
                                                text = "${r.ecuHeader} · ${r.didHex} · ${r.shortName}",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                        }
                                        Text(
                                            text = String.format(Locale.US, "%.1f %s", r.value, r.unit),
                                            style = MaterialTheme.typography.titleSmall,
                                            fontWeight = FontWeight.Bold,
                                            color = if (r.isWarning) {
                                                MaterialTheme.colorScheme.error
                                            } else {
                                                MaterialTheme.colorScheme.primary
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
}

@Composable
private fun SensorGaugeView(
    sensor: LiveSensorUi,
    threshold: AlertThresholdUi?,
    accentColor: Color,
    trackColor: Color,
    warningColor: Color,
    modifier: Modifier = Modifier,
) {
    val (scaleMin, scaleMax) = gaugeScale(sensor.pid)
    val span = (scaleMax - scaleMin).coerceAtLeast(0.001)
    val normValue = ((sensor.value - scaleMin) / span).toFloat().coerceIn(0f, 1f)
    val lowWarnFrac = threshold?.min?.let { ((it - scaleMin) / span).toFloat().coerceIn(0f, 1f) }
    val highWarnFrac = threshold?.max?.let { ((it - scaleMin) / span).toFloat().coerceIn(0f, 1f) }

    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier.size(104.dp),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val strokeWidth = 12f
                val arcSize = Size(size.width - strokeWidth, size.height - strokeWidth)
                val topLeft = Offset(strokeWidth / 2f, strokeWidth / 2f)
                val startAngle = 150f
                val totalSweep = 240f

                drawArc(
                    color = trackColor,
                    startAngle = startAngle,
                    sweepAngle = totalSweep,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                )
                if (lowWarnFrac != null && lowWarnFrac > 0f) {
                    drawArc(
                        color = warningColor.copy(alpha = 0.45f),
                        startAngle = startAngle,
                        sweepAngle = totalSweep * lowWarnFrac,
                        useCenter = false,
                        topLeft = topLeft,
                        size = arcSize,
                        style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                    )
                }
                if (highWarnFrac != null && highWarnFrac < 1f) {
                    drawArc(
                        color = warningColor.copy(alpha = 0.45f),
                        startAngle = startAngle + totalSweep * highWarnFrac,
                        sweepAngle = totalSweep * (1f - highWarnFrac),
                        useCenter = false,
                        topLeft = topLeft,
                        size = arcSize,
                        style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                    )
                }
                drawArc(
                    color = accentColor,
                    startAngle = startAngle,
                    sweepAngle = totalSweep * normValue,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                )
            }
            Text(
                text = formatSensorValue(sensor),
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
                color = accentColor,
            )
        }

        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            // High-contrast linear bar
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(10.dp)
                    .clip(RoundedCornerShape(5.dp))
                    .background(trackColor),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(normValue)
                        .height(10.dp)
                        .clip(RoundedCornerShape(5.dp))
                        .background(accentColor),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "${formatLimit(scaleMin)} ${sensor.unit}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = "${formatLimit(scaleMax)} ${sensor.unit}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Text(
                text = formatThresholdLabel(threshold, sensor.unit),
                style = MaterialTheme.typography.labelSmall,
                color = if (sensor.isWarning) warningColor else MaterialTheme.colorScheme.onSurfaceVariant,
                fontWeight = if (sensor.isWarning) FontWeight.SemiBold else FontWeight.Normal,
            )
        }
    }
}

@Composable
private fun SensorLineChart(
    samples: List<Float>,
    lineColor: Color,
    gridColor: Color,
    unit: String,
    modifier: Modifier = Modifier,
) {
    if (samples.size < 2) {
        Text(
            text = "Waiting for data. Connect an adapter or the Virtual ECU to see the live chart.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        return
    }

    val minVal = samples.minOrNull() ?: 0f
    val maxVal = samples.maxOrNull() ?: 1f
    val range = (maxVal - minVal).takeIf { it > 0.001f } ?: 1f
    val linePath = remember { Path() }
    val fillPath = remember { Path() }

    Column(modifier = modifier) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(88.dp),
        ) {
            val w = size.width
            val h = size.height
            val padY = 6f
            val chartH = h - padY * 2f

            drawLine(gridColor, Offset(0f, padY), Offset(w, padY), strokeWidth = 1f)
            drawLine(gridColor, Offset(0f, h / 2f), Offset(w, h / 2f), strokeWidth = 1f)
            drawLine(gridColor, Offset(0f, h - padY), Offset(w, h - padY), strokeWidth = 1f)

            val stepX = w / (samples.size - 1).coerceAtLeast(1)
            linePath.rewind()
            fillPath.rewind()

            samples.forEachIndexed { idx, value ->
                val x = idx * stepX
                val norm = ((value - minVal) / range).coerceIn(0f, 1f)
                val y = padY + chartH * (1f - norm)
                if (idx == 0) {
                    linePath.moveTo(x, y)
                    fillPath.moveTo(x, h)
                    fillPath.lineTo(x, y)
                } else {
                    linePath.lineTo(x, y)
                    fillPath.lineTo(x, y)
                }
            }

            fillPath.lineTo((samples.size - 1) * stepX, h)
            fillPath.close()

            drawPath(
                path = fillPath,
                brush = Brush.verticalGradient(
                    colors = listOf(lineColor.copy(alpha = 0.28f), lineColor.copy(alpha = 0.02f)),
                ),
            )
            drawPath(
                path = linePath,
                color = lineColor,
                style = Stroke(width = 3f, cap = StrokeCap.Round, join = StrokeJoin.Round),
            )
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Min ${String.format(Locale.US, "%.1f", minVal)} $unit",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = "${samples.size} pts",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = "Max ${String.format(Locale.US, "%.1f", maxVal)} $unit",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

private fun Context.findActivity(): Activity? {
    var ctx: Context? = this
    while (ctx is ContextWrapper) {
        if (ctx is Activity) return ctx
        ctx = ctx.baseContext
    }
    return null
}

private fun gaugeScale(pid: Int): Pair<Double, Double> = when (pid) {
    0x0C -> 0.0 to 7000.0
    0x0D -> 0.0 to 200.0
    0x05 -> 40.0 to 130.0
    0x42 -> 10.0 to 16.0
    0x06 -> -25.0 to 25.0
    0x10 -> 0.0 to 200.0
    else -> 0.0 to 100.0
}

private fun formatSensorValue(s: LiveSensorUi): String = when (s.pid) {
    0x0C, 0x0D -> String.format(Locale.US, "%.0f", s.value)
    else -> String.format(Locale.US, "%.1f", s.value)
}

private fun formatLimit(v: Double): String =
    if (v % 1.0 == 0.0) String.format(Locale.US, "%.0f", v) else String.format(Locale.US, "%.1f", v)

private fun formatThresholdLabel(t: AlertThresholdUi?, unit: String): String {
    if (t == null || (t.min == null && t.max == null)) return "Alerts: off"
    val parts = buildList {
        t.min?.let { add("min ${formatLimit(it)} $unit") }
        t.max?.let { add("max ${formatLimit(it)} $unit") }
    }
    return "Alerts: ${parts.joinToString(" · ")}"
}
