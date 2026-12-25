package com.openobd.app.ui.live

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.LiveSensorUi
import java.util.Locale

@Composable
fun LiveDashboardScreen(
    bridge: ObdCoreBridge,
    modifier: Modifier = Modifier,
    onOpenFinder: () -> Unit,
) {
    val sensors by bridge.sensors.collectAsState()
    var chartMode by remember { mutableStateOf(true) }
    var hudMirror by remember { mutableStateOf(false) }
    val view = LocalView.current

    DisposableEffect(view, hudMirror) {
        view.keepScreenOn = hudMirror
        onDispose {
            view.keepScreenOn = false
        }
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
                selected = chartMode,
                onClick = { chartMode = !chartMode },
                label = { Text(if (chartMode) "Chart View" else "Show Charts") },
            )
            FilterChip(
                selected = hudMirror,
                onClick = { hudMirror = !hudMirror },
                label = { Text(if (hudMirror) "HUD Mirrored" else "HUD Mirror") },
            )
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(sensors, key = { it.pid }) { s ->
                val accentColor = if (s.isWarning) {
                    MaterialTheme.colorScheme.error
                } else {
                    MaterialTheme.colorScheme.primary
                }
                Card(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { chartMode = !chartMode },
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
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
                                    style = MaterialTheme.typography.labelSmall,
                                )
                            }
                            Text(
                                text = "${formatSensorValue(s)} ${s.unit}",
                                style = MaterialTheme.typography.headlineSmall,
                                fontWeight = FontWeight.Bold,
                                color = accentColor,
                            )
                        }
                        if (chartMode) {
                            Spacer(modifier = Modifier.height(6.dp))
                            SensorLineChart(
                                samples = s.history,
                                lineColor = accentColor,
                                gridColor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.12f),
                                unit = s.unit,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }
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
            text = "Connect to Virtual ECU to stream live ring-buffer chart…",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        return
    }

    val minVal = samples.minOrNull() ?: 0f
    val maxVal = samples.maxOrNull() ?: 1f
    val range = (maxVal - minVal).takeIf { it > 0.001f } ?: 1f

    Column(modifier = modifier) {
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(68.dp),
        ) {
            val w = size.width
            val h = size.height
            val padY = 6f
            val chartH = h - padY * 2f

            // Baseline grid lines
            drawLine(gridColor, Offset(0f, padY), Offset(w, padY), strokeWidth = 1f)
            drawLine(gridColor, Offset(0f, h / 2f), Offset(w, h / 2f), strokeWidth = 1f)
            drawLine(gridColor, Offset(0f, h - padY), Offset(w, h - padY), strokeWidth = 1f)

            val stepX = w / (samples.size - 1).coerceAtLeast(1)
            val linePath = Path()
            val fillPath = Path()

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

private fun formatSensorValue(s: LiveSensorUi): String = when (s.pid) {
    0x0C, 0x0D -> String.format(Locale.US, "%.0f", s.value)
    else -> String.format(Locale.US, "%.1f", s.value)
}
