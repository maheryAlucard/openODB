package com.openobd.app.ui.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.openobd.app.core.CarDashboardLayout
import com.openobd.app.core.CarDashboardPreferences
import com.openobd.app.core.DashboardPreset
import com.openobd.app.core.DashboardWidgetKind
import com.openobd.app.core.DashboardWidgetSlot
import com.openobd.app.core.DashboardWidgetStyle
import com.openobd.app.core.DeviceFormFactor
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.isVehicleMoving
import com.openobd.app.model.AlertThresholdUi
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.ReadinessUi
import com.openobd.app.model.TripSnapshotUi
import java.util.Locale
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

private sealed interface EditTarget {
    data object HeroLeft : EditTarget
    data object HeroRight : EditTarget
    data class Slot(val index: Int) : EditTarget
}

private val STANDARD_DASH_PIDS = listOf(
    0x0D, 0x0C, 0x05, 0x42, 0x0B, 0x04, 0x0F, 0x11, 0x0E, 0x06, 0x07, 0x2F,
)

@OptIn(ExperimentalMaterial3Api::class, ExperimentalFoundationApi::class)
@Composable
fun CarDashboardHomeScreen(
    bridge: ObdCoreBridge,
    dashboardPrefs: CarDashboardPreferences,
    modifier: Modifier = Modifier,
    detectedFormFactor: DeviceFormFactor,
    onToggleCarMode: () -> Unit,
    onOpenFinder: () -> Unit,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
    onOpenTuning: () -> Unit,
    onOpenConnectionDiagnostics: () -> Unit,
) {
    val context = LocalContext.current
    val status by bridge.connectionStatus.collectAsState()
    val transportName by bridge.activeTransportName.collectAsState()
    val lastError by bridge.lastError.collectAsState()
    val vin by bridge.vin.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val readiness by bridge.readiness.collectAsState()
    val lastAdapter by bridge.lastAdapter.collectAsState()
    val tripSnapshot by bridge.tripSnapshot.collectAsState()
    val thresholds by bridge.alertThresholds.collectAsState()
    val carPrefs by dashboardPrefs.prefs.collectAsState()
    val layoutVersion by dashboardPrefs.layoutVersion.collectAsState()

    val layout = remember(layoutVersion, vin, carPrefs.perVinLayoutsEnabled) {
        dashboardPrefs.loadLayout(vin)
    }

    var showEditSheet by remember { mutableStateOf(false) }
    var editingTarget by remember { mutableStateOf<EditTarget>(EditTarget.Slot(0)) }

    val sensorsByPid = sensors.associateBy { it.pid }
    val isMoving = isVehicleMoving(sensors)
    val activeFaultCount = dtcs.count { it.group == DtcGroup.ACTIVE }

    LaunchedEffect(isMoving) {
        if (isMoving && showEditSheet) {
            showEditSheet = false
        }
    }
    val milOn = readiness?.milOn == true || activeFaultCount > 0
    val isConnected = status == ConnectionStatus.CONNECTED_SIMULATOR ||
        status == ConnectionStatus.CONNECTED_ADAPTER

    val heroLeftSensor = sensorsByPid[layout.heroLeftPid] ?: placeholderSensor(layout.heroLeftPid)
    val heroRightSensor = sensorsByPid[layout.heroRightPid] ?: placeholderSensor(layout.heroRightPid)

    val availableSensors = remember(sensors) {
        val seen = LinkedHashMap<Int, LiveSensorUi>()
        sensors.forEach { seen[it.pid] = it }
        STANDARD_DASH_PIDS.forEach { pid ->
            if (!seen.containsKey(pid)) seen[pid] = placeholderSensor(pid)
        }
        seen.values.toList()
    }

    fun openEditorFor(target: EditTarget) {
        if (isMoving) return
        editingTarget = target
        showEditSheet = true
    }

    if (showEditSheet) {
        ModalBottomSheet(onDismissRequest = { showEditSheet = false }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Edit Dashboard",
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                    )
                    TextButton(
                        onClick = { dashboardPrefs.applyPreset(DashboardPreset.DAILY_DRIVER, vin) },
                    ) {
                        Text("Reset")
                    }
                }

                // Presets
                Text(
                    text = "Presets",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(DashboardPreset.entries, key = { it.id }) { preset ->
                        FilterChip(
                            selected = layout.presetId == preset.id,
                            onClick = { dashboardPrefs.applyPreset(preset, vin) },
                            label = { Text(preset.label) },
                        )
                    }
                }

                // Per-VIN layout profile toggle
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Save separate layout per VIN",
                            style = MaterialTheme.typography.bodyMedium,
                            fontWeight = FontWeight.Medium,
                        )
                        Text(
                            text = if (carPrefs.perVinLayoutsEnabled && vin.isNotBlank() && vin != "UNKNOWN") {
                                "Active profile: $vin"
                            } else {
                                "Active profile: Default"
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = carPrefs.perVinLayoutsEnabled,
                        onCheckedChange = { dashboardPrefs.setPerVinLayoutsEnabled(it) },
                    )
                }

                // Target selector
                Text(
                    text = "Select gauge or slot (or long-press on dashboard)",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item {
                        FilterChip(
                            selected = editingTarget is EditTarget.HeroLeft,
                            onClick = { editingTarget = EditTarget.HeroLeft },
                            label = { Text("Hero Left") },
                        )
                    }
                    item {
                        FilterChip(
                            selected = editingTarget is EditTarget.HeroRight,
                            onClick = { editingTarget = EditTarget.HeroRight },
                            label = { Text("Hero Right") },
                        )
                    }
                    items((0 until CarDashboardLayout.SLOT_COUNT).toList(), key = { "slot-$it" }) { idx ->
                        FilterChip(
                            selected = (editingTarget as? EditTarget.Slot)?.index == idx,
                            onClick = { editingTarget = EditTarget.Slot(idx) },
                            label = { Text("Slot ${idx + 1}") },
                        )
                    }
                }

                when (val target = editingTarget) {
                    EditTarget.HeroLeft, EditTarget.HeroRight -> {
                        val currentPid = if (target is EditTarget.HeroLeft) layout.heroLeftPid else layout.heroRightPid
                        Text(
                            text = if (target is EditTarget.HeroLeft) "Hero Left Sensor" else "Hero Right Sensor",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(availableSensors, key = { "hero-${it.pid}" }) { s ->
                                FilterChip(
                                    selected = currentPid == s.pid,
                                    onClick = {
                                        val updated = if (target is EditTarget.HeroLeft) {
                                            layout.copy(
                                                presetId = CarDashboardLayout.CUSTOM_PRESET_ID,
                                                heroLeftPid = s.pid,
                                            )
                                        } else {
                                            layout.copy(
                                                presetId = CarDashboardLayout.CUSTOM_PRESET_ID,
                                                heroRightPid = s.pid,
                                            )
                                        }
                                        dashboardPrefs.saveLayout(updated, vin)
                                    },
                                    label = { Text(s.shortName) },
                                )
                            }
                        }
                    }

                    is EditTarget.Slot -> {
                        val slotIndex = target.index.coerceIn(0, CarDashboardLayout.SLOT_COUNT - 1)
                        val currentSlot = layout.slots.getOrElse(slotIndex) { DashboardWidgetSlot() }

                        fun updateSlot(newSlot: DashboardWidgetSlot) {
                            val updatedSlots = layout.slots.toMutableList().apply {
                                this[slotIndex] = newSlot
                            }
                            dashboardPrefs.saveLayout(
                                layout.copy(
                                    presetId = CarDashboardLayout.CUSTOM_PRESET_ID,
                                    slots = updatedSlots,
                                ),
                                vin,
                            )
                        }

                        Text(
                            text = "Widget Type (Slot ${slotIndex + 1})",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(DashboardWidgetKind.entries, key = { it.name }) { kind ->
                                FilterChip(
                                    selected = currentSlot.kind == kind,
                                    onClick = { updateSlot(currentSlot.copy(kind = kind)) },
                                    label = { Text(kind.label) },
                                )
                            }
                        }

                        if (currentSlot.kind == DashboardWidgetKind.SENSOR) {
                            Text(
                                text = "Widget Style",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(DashboardWidgetStyle.entries, key = { it.name }) { style ->
                                    FilterChip(
                                        selected = currentSlot.style == style,
                                        onClick = { updateSlot(currentSlot.copy(style = style)) },
                                        label = { Text(style.label) },
                                    )
                                }
                            }

                            Text(
                                text = "Sensor",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                items(availableSensors, key = { "slot-pid-${it.pid}" }) { s ->
                                    FilterChip(
                                        selected = currentSlot.pid == s.pid,
                                        onClick = { updateSlot(currentSlot.copy(pid = s.pid)) },
                                        label = { Text(s.shortName) },
                                    )
                                }
                            }
                        }
                    }
                }

                Spacer(modifier = Modifier.height(12.dp))
            }
        }
    }

    BoxWithConstraints(
        modifier = modifier
            .fillMaxSize()
            .statusBarsPadding()
            .navigationBarsPadding()
            .displayCutoutPadding()
            .padding(14.dp),
    ) {
        val isUltraWide = maxWidth >= 1000.dp
        val isSideBySide = maxWidth >= 640.dp
        val showVinBadge = maxWidth >= 680.dp

        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Compact Top Status Bar
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 56.dp),
                shape = RoundedCornerShape(16.dp),
                color = MaterialTheme.colorScheme.surfaceContainerHigh,
                tonalElevation = 2.dp,
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    val statusDotColor = when (status) {
                        ConnectionStatus.CONNECTED_ADAPTER,
                        ConnectionStatus.CONNECTED_SIMULATOR -> MaterialTheme.colorScheme.secondary
                        ConnectionStatus.CONNECTING,
                        ConnectionStatus.RECONNECTING -> MaterialTheme.colorScheme.tertiary
                        ConnectionStatus.ERROR -> MaterialTheme.colorScheme.error
                        ConnectionStatus.DISCONNECTED -> MaterialTheme.colorScheme.outline
                    }
                    val statusLabel = when (status) {
                        ConnectionStatus.CONNECTED_SIMULATOR -> "Demo ECU"
                        ConnectionStatus.CONNECTED_ADAPTER -> "Live · $transportName"
                        ConnectionStatus.CONNECTING -> "Connecting…"
                        ConnectionStatus.RECONNECTING -> "Reconnecting…"
                        ConnectionStatus.ERROR -> if (!lastError.isNullOrBlank()) "Error" else "Error"
                        ConnectionStatus.DISCONNECTED -> "Disconnected"
                    }

                    Surface(
                        modifier = Modifier
                            .heightIn(min = 48.dp)
                            .clickable {
                                when {
                                    status == ConnectionStatus.ERROR -> onOpenConnectionDiagnostics()
                                    !isConnected && lastAdapter != null -> bridge.reconnectLastAdapter(context)
                                    else -> bridge.toggleSimulatorConnection()
                                }
                            },
                        shape = RoundedCornerShape(12.dp),
                        color = MaterialTheme.colorScheme.surfaceVariant,
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(10.dp)
                                    .clip(CircleShape)
                                    .background(statusDotColor),
                            )
                            Text(
                                text = statusLabel,
                                style = MaterialTheme.typography.labelLarge,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }

                    if (showVinBadge) {
                        Text(
                            text = if (isConnected && vin.isNotBlank() && vin != "UNKNOWN") {
                                "VIN $vin"
                            } else {
                                "Head Unit · ${detectedFormFactor.label}"
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    } else {
                        Spacer(modifier = Modifier.weight(1f))
                    }

                    // MIL / Faults Pill
                    Surface(
                        modifier = Modifier
                            .heightIn(min = 48.dp)
                            .clickable(onClick = onOpenDiagnose),
                        shape = RoundedCornerShape(12.dp),
                        color = if (milOn) {
                            MaterialTheme.colorScheme.errorContainer
                        } else {
                            MaterialTheme.colorScheme.surfaceVariant
                        },
                        border = if (milOn) {
                            BorderStroke(1.5.dp, MaterialTheme.colorScheme.error)
                        } else {
                            null
                        },
                    ) {
                        Box(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = if (milOn) {
                                    "MIL · $activeFaultCount DTC"
                                } else {
                                    "OK · 0 DTC"
                                },
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.Bold,
                                color = if (milOn) {
                                    MaterialTheme.colorScheme.onErrorContainer
                                } else {
                                    MaterialTheme.colorScheme.secondary
                                },
                                maxLines = 1,
                            )
                        }
                    }

                    // Edit Dashboard button (parked only)
                    FilledTonalIconButton(
                        onClick = { showEditSheet = true },
                        enabled = !isMoving,
                        modifier = Modifier.size(48.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Tune,
                            contentDescription = "Edit Dashboard",
                        )
                    }

                    // Smart Finder button
                    FilledTonalIconButton(
                        onClick = onOpenFinder,
                        modifier = Modifier.size(48.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.Search,
                            contentDescription = "Smart Finder",
                        )
                    }

                    // Switch to Phone UI
                    OutlinedButton(
                        onClick = onToggleCarMode,
                        modifier = Modifier.heightIn(min = 48.dp),
                    ) {
                        Text("Phone UI", maxLines = 1)
                    }
                }
            }

            // Main Cockpit Area (Zero-scroll)
            @Composable
            fun renderSlot(index: Int, slotModifier: Modifier) {
                val slot = layout.slots.getOrElse(index) { DashboardWidgetSlot() }
                DashboardSlotTile(
                    slot = slot,
                    sensorsByPid = sensorsByPid,
                    thresholds = thresholds,
                    tripSnapshot = tripSnapshot,
                    readiness = readiness,
                    activeFaultCount = activeFaultCount,
                    onOpenLive = onOpenLive,
                    onOpenDiagnose = onOpenDiagnose,
                    onOpenTuning = onOpenTuning,
                    onOpenFinder = onOpenFinder,
                    onLongClick = { openEditorFor(EditTarget.Slot(index)) },
                    modifier = slotModifier,
                )
            }

            if (isSideBySide) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    // Hero Gauge Zone
                    Row(
                        modifier = Modifier
                            .weight(1.15f)
                            .fillMaxHeight(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        HeroArcGaugeCard(
                            sensor = heroLeftSensor,
                            threshold = thresholds[heroLeftSensor.pid],
                            redlineFraction = if (heroLeftSensor.pid == 0x0C) 0.78f else null,
                            accentColor = MaterialTheme.colorScheme.primary,
                            onClick = onOpenLive,
                            onLongClick = { openEditorFor(EditTarget.HeroLeft) },
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight(),
                        )
                        HeroArcGaugeCard(
                            sensor = heroRightSensor,
                            threshold = thresholds[heroRightSensor.pid],
                            redlineFraction = if (heroRightSensor.pid == 0x0C) 0.78f else null,
                            accentColor = MaterialTheme.colorScheme.secondary,
                            onClick = onOpenLive,
                            onLongClick = { openEditorFor(EditTarget.HeroRight) },
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight(),
                        )
                    }

                    // Secondary Widget Grid
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight(),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        if (isUltraWide) {
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                renderSlot(0, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(1, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(2, Modifier.weight(1f).fillMaxHeight())
                            }
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                renderSlot(3, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(4, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(5, Modifier.weight(1f).fillMaxHeight())
                            }
                        } else {
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                renderSlot(0, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(1, Modifier.weight(1f).fillMaxHeight())
                            }
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                renderSlot(2, Modifier.weight(1f).fillMaxHeight())
                                renderSlot(3, Modifier.weight(1f).fillMaxHeight())
                            }
                        }
                    }
                }
            } else {
                // Narrow Split-Screen (< 640 dp)
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        HeroArcGaugeCard(
                            sensor = heroLeftSensor,
                            threshold = thresholds[heroLeftSensor.pid],
                            redlineFraction = if (heroLeftSensor.pid == 0x0C) 0.78f else null,
                            accentColor = MaterialTheme.colorScheme.primary,
                            onClick = onOpenLive,
                            onLongClick = { openEditorFor(EditTarget.HeroLeft) },
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight(),
                        )
                        HeroArcGaugeCard(
                            sensor = heroRightSensor,
                            threshold = thresholds[heroRightSensor.pid],
                            redlineFraction = if (heroRightSensor.pid == 0x0C) 0.78f else null,
                            accentColor = MaterialTheme.colorScheme.secondary,
                            onClick = onOpenLive,
                            onLongClick = { openEditorFor(EditTarget.HeroRight) },
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxHeight(),
                        )
                    }
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            renderSlot(0, Modifier.weight(1f).fillMaxHeight())
                            renderSlot(1, Modifier.weight(1f).fillMaxHeight())
                        }
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            renderSlot(2, Modifier.weight(1f).fillMaxHeight())
                            renderSlot(3, Modifier.weight(1f).fillMaxHeight())
                        }
                    }
                }
            }

            // Bottom Cockpit Action Strip (56 dp driver-friendly targets)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Button(
                    onClick = {
                        if (!isConnected && lastAdapter != null) {
                            bridge.reconnectLastAdapter(context)
                        } else {
                            bridge.toggleSimulatorConnection()
                        }
                    },
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    shape = RoundedCornerShape(14.dp),
                ) {
                    Text(
                        text = when {
                            isConnected -> "Disconnect"
                            lastAdapter != null -> "Reconnect"
                            else -> "Demo ECU"
                        },
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                FilledTonalButton(
                    onClick = onOpenLive,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    shape = RoundedCornerShape(14.dp),
                ) {
                    Text("Live", maxLines = 1)
                }

                FilledTonalButton(
                    onClick = onOpenDiagnose,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    shape = RoundedCornerShape(14.dp),
                    colors = if (activeFaultCount > 0) {
                        ButtonDefaults.filledTonalButtonColors(
                            containerColor = MaterialTheme.colorScheme.errorContainer,
                            contentColor = MaterialTheme.colorScheme.onErrorContainer,
                        )
                    } else {
                        ButtonDefaults.filledTonalButtonColors()
                    },
                ) {
                    Text(
                        text = if (activeFaultCount > 0) "Diagnose ($activeFaultCount)" else "Diagnose",
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                FilledTonalButton(
                    onClick = onOpenTuning,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    shape = RoundedCornerShape(14.dp),
                ) {
                    Text("Tuning", maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun DashboardSlotTile(
    slot: DashboardWidgetSlot,
    sensorsByPid: Map<Int, LiveSensorUi>,
    thresholds: Map<Int, AlertThresholdUi>,
    tripSnapshot: TripSnapshotUi,
    readiness: ReadinessUi?,
    activeFaultCount: Int,
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
    onOpenTuning: () -> Unit,
    onOpenFinder: () -> Unit,
    onLongClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    when (slot.kind) {
        DashboardWidgetKind.SENSOR -> {
            val sensor = sensorsByPid[slot.pid] ?: placeholderSensor(slot.pid)
            when (slot.style) {
                DashboardWidgetStyle.DIGITAL_BAR -> DashboardSensorTile(
                    sensor = sensor,
                    onClick = onOpenLive,
                    onLongClick = onLongClick,
                    modifier = modifier,
                )
                DashboardWidgetStyle.ARC_GAUGE -> CompactArcSensorTile(
                    sensor = sensor,
                    threshold = thresholds[sensor.pid],
                    onClick = onOpenLive,
                    onLongClick = onLongClick,
                    modifier = modifier,
                )
                DashboardWidgetStyle.SPARKLINE -> SparklineSensorTile(
                    sensor = sensor,
                    onClick = onOpenLive,
                    onLongClick = onLongClick,
                    modifier = modifier,
                )
            }
        }
        DashboardWidgetKind.TRIP_FUEL -> TripSummaryTile(
            trip = tripSnapshot,
            fallbackThrottle = sensorsByPid[0x11],
            onClick = onOpenLive,
            onLongClick = onLongClick,
            modifier = modifier,
        )
        DashboardWidgetKind.VEHICLE_HEALTH -> VehicleHealthTile(
            readiness = readiness,
            activeFaultCount = activeFaultCount,
            onClick = onOpenDiagnose,
            onLongClick = onLongClick,
            modifier = modifier,
        )
        DashboardWidgetKind.QUICK_ACTIONS -> QuickActionsTile(
            onOpenLive = onOpenLive,
            onOpenDiagnose = onOpenDiagnose,
            onOpenTuning = onOpenTuning,
            onOpenFinder = onOpenFinder,
            onLongClick = onLongClick,
            modifier = modifier,
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun HeroArcGaugeCard(
    sensor: LiveSensorUi,
    threshold: AlertThresholdUi?,
    redlineFraction: Float?,
    accentColor: Color,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val (minVal, maxVal) = carGaugeScale(sensor.pid)
    val span = (maxVal - minVal).coerceAtLeast(0.001)
    val norm = ((sensor.value - minVal) / span).toFloat().coerceIn(0f, 1f)
    val trackColor = MaterialTheme.colorScheme.surfaceVariant
    val tickColor = MaterialTheme.colorScheme.outlineVariant
    val warnColor = MaterialTheme.colorScheme.error
    val thresholdStart = threshold?.max?.let { ((it - minVal) / span).toFloat().coerceIn(0f, 1f) }
    val dangerStart = redlineFraction ?: thresholdStart
    val inDanger = sensor.isWarning || (dangerStart != null && norm >= dangerStart)
    val activeColor = if (inDanger) warnColor else accentColor

    Surface(
        modifier = modifier
            .heightIn(min = 120.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = if (inDanger) BorderStroke(2.dp, warnColor) else BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxSize()
                .padding(12.dp),
            contentAlignment = Alignment.Center,
        ) {
            val isShortGauge = maxHeight < 170.dp
            Canvas(modifier = Modifier.fillMaxSize()) {
                val diameter = min(size.width, size.height) * 0.90f
                val strokeWidth = (diameter * 0.095f).coerceIn(10f, 26f)
                val topLeft = Offset((size.width - diameter) / 2f, (size.height - diameter) / 2f)
                val arcSize = Size(diameter, diameter)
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

                if (dangerStart != null && dangerStart < 1f) {
                    val zoneStart = startAngle + totalSweep * dangerStart
                    val zoneSweep = totalSweep * (1f - dangerStart)
                    drawArc(
                        color = warnColor.copy(alpha = 0.45f),
                        startAngle = zoneStart,
                        sweepAngle = zoneSweep,
                        useCenter = false,
                        topLeft = topLeft,
                        size = arcSize,
                        style = Stroke(width = strokeWidth, cap = StrokeCap.Butt),
                    )
                }

                val activeSweep = totalSweep * norm
                if (activeSweep > 0.5f) {
                    drawArc(
                        color = activeColor,
                        startAngle = startAngle,
                        sweepAngle = activeSweep,
                        useCenter = false,
                        topLeft = topLeft,
                        size = arcSize,
                        style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                    )
                }

                val center = Offset(size.width / 2f, size.height / 2f)
                val outerR = diameter / 2f + strokeWidth * 0.52f
                val majorInnerR = outerR - strokeWidth * 0.45f
                val minorInnerR = outerR - strokeWidth * 0.25f
                val tickCount = 12
                for (i in 0..tickCount) {
                    val frac = i.toFloat() / tickCount
                    val angleDeg = startAngle + totalSweep * frac
                    val rad = angleDeg * (PI / 180.0)
                    val isMajor = i % 3 == 0
                    val innerR = if (isMajor) majorInnerR else minorInnerR
                    drawLine(
                        color = if (dangerStart != null && frac >= dangerStart) warnColor.copy(alpha = 0.75f) else tickColor,
                        start = Offset(
                            center.x + (cos(rad) * innerR).toFloat(),
                            center.y + (sin(rad) * innerR).toFloat(),
                        ),
                        end = Offset(
                            center.x + (cos(rad) * outerR).toFloat(),
                            center.y + (sin(rad) * outerR).toFloat(),
                        ),
                        strokeWidth = if (isMajor) 3.5f else 2f,
                        cap = StrokeCap.Round,
                    )
                }
            }

            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    text = formatCarValue(sensor),
                    style = MaterialTheme.typography.displaySmall.copy(
                        fontSize = if (isShortGauge) 26.sp else 36.sp,
                        fontFeatureSettings = "tnum",
                    ),
                    fontWeight = FontWeight.Bold,
                    color = if (inDanger) warnColor else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                )
                Text(
                    text = sensor.unit,
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = sensor.shortName.uppercase(Locale.US),
                    style = MaterialTheme.typography.labelMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = activeColor,
                    maxLines = 1,
                )
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun DashboardSensorTile(
    sensor: LiveSensorUi,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val (minVal, maxVal) = carGaugeScale(sensor.pid)
    val span = (maxVal - minVal).coerceAtLeast(0.001)
    val norm = ((sensor.value - minVal) / span).toFloat().coerceIn(0f, 1f)
    val warnColor = MaterialTheme.colorScheme.error
    val accent = if (sensor.isWarning) warnColor else MaterialTheme.colorScheme.primary

    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = if (sensor.isWarning) {
            BorderStroke(1.5.dp, warnColor)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = sensor.shortName,
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )

            Row(
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = formatCarValue(sensor),
                    style = MaterialTheme.typography.headlineMedium.copy(
                        fontFeatureSettings = "tnum",
                    ),
                    fontWeight = FontWeight.Bold,
                    color = if (sensor.isWarning) warnColor else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                )
                Text(
                    text = sensor.unit,
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(bottom = 4.dp),
                    maxLines = 1,
                )
            }

            LinearProgressIndicator(
                progress = { norm },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(RoundedCornerShape(3.dp)),
                color = accent,
                trackColor = MaterialTheme.colorScheme.surfaceVariant,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun CompactArcSensorTile(
    sensor: LiveSensorUi,
    threshold: AlertThresholdUi?,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val (minVal, maxVal) = carGaugeScale(sensor.pid)
    val span = (maxVal - minVal).coerceAtLeast(0.001)
    val norm = ((sensor.value - minVal) / span).toFloat().coerceIn(0f, 1f)
    val trackColor = MaterialTheme.colorScheme.surfaceVariant
    val warnColor = MaterialTheme.colorScheme.error
    val dangerStart = threshold?.max?.let { ((it - minVal) / span).toFloat().coerceIn(0f, 1f) }
    val inDanger = sensor.isWarning || (dangerStart != null && norm >= dangerStart)
    val activeColor = if (inDanger) warnColor else MaterialTheme.colorScheme.primary

    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = if (inDanger) {
            BorderStroke(1.5.dp, warnColor)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(8.dp),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val diameter = min(size.width, size.height) * 0.88f
                val strokeWidth = (diameter * 0.11f).coerceIn(6f, 14f)
                val topLeft = Offset((size.width - diameter) / 2f, (size.height - diameter) / 2f)
                val arcSize = Size(diameter, diameter)
                val startAngle = 160f
                val sweepAngle = 220f

                drawArc(
                    color = trackColor,
                    startAngle = startAngle,
                    sweepAngle = sweepAngle,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                )
                val activeSweep = sweepAngle * norm
                if (activeSweep > 0.5f) {
                    drawArc(
                        color = activeColor,
                        startAngle = startAngle,
                        sweepAngle = activeSweep,
                        useCenter = false,
                        topLeft = topLeft,
                        size = arcSize,
                        style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
                    )
                }
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = formatCarValue(sensor),
                    style = MaterialTheme.typography.titleLarge.copy(
                        fontFeatureSettings = "tnum",
                    ),
                    fontWeight = FontWeight.Bold,
                    color = if (inDanger) warnColor else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                )
                Text(
                    text = "${sensor.shortName} · ${sensor.unit}",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun SparklineSensorTile(
    sensor: LiveSensorUi,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val warnColor = MaterialTheme.colorScheme.error
    val accent = if (sensor.isWarning) warnColor else MaterialTheme.colorScheme.primary
    val sparkPath = remember { Path() }

    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = if (sensor.isWarning) {
            BorderStroke(1.5.dp, warnColor)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = sensor.shortName,
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = "${formatCarValue(sensor)} ${sensor.unit}",
                    style = MaterialTheme.typography.titleMedium.copy(
                        fontFeatureSettings = "tnum",
                    ),
                    fontWeight = FontWeight.Bold,
                    color = if (sensor.isWarning) warnColor else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                )
            }

            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(top = 6.dp),
            ) {
                val samples = sensor.history
                if (samples.size < 2) {
                    val midY = size.height / 2f
                    drawLine(
                        color = accent.copy(alpha = 0.4f),
                        start = Offset(0f, midY),
                        end = Offset(size.width, midY),
                        strokeWidth = 3f,
                        cap = StrokeCap.Round,
                    )
                } else {
                    var minV = samples[0]
                    var maxV = samples[0]
                    for (i in 1 until samples.size) {
                        val v = samples[i]
                        if (v < minV) minV = v
                        if (v > maxV) maxV = v
                    }
                    val span = (maxV - minV).coerceAtLeast(0.001f)
                    val stepX = size.width / (samples.size - 1).coerceAtLeast(1)
                    val padY = 4f
                    val drawH = (size.height - padY * 2f).coerceAtLeast(1f)

                    sparkPath.rewind()
                    samples.forEachIndexed { idx, value ->
                        val x = idx * stepX
                        val normY = ((value - minV) / span).coerceIn(0f, 1f)
                        val y = padY + drawH * (1f - normY)
                        if (idx == 0) sparkPath.moveTo(x, y) else sparkPath.lineTo(x, y)
                    }
                    drawPath(
                        path = sparkPath,
                        color = accent,
                        style = Stroke(width = 4f, cap = StrokeCap.Round, join = StrokeJoin.Round),
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun VehicleHealthTile(
    readiness: ReadinessUi?,
    activeFaultCount: Int,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val milOn = readiness?.milOn == true || activeFaultCount > 0
    val statusColor = if (milOn) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.secondary

    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = if (milOn) {
            MaterialTheme.colorScheme.errorContainer.copy(alpha = 0.35f)
        } else {
            MaterialTheme.colorScheme.surfaceContainer
        },
        border = if (milOn) {
            BorderStroke(1.5.dp, MaterialTheme.colorScheme.error)
        } else {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Vehicle Health",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
            Column {
                Text(
                    text = if (milOn) "MIL ON · $activeFaultCount DTC" else "MIL OFF · OK",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    color = statusColor,
                    maxLines = 1,
                )
                Text(
                    text = if (readiness != null) {
                        "Ready: ${readiness.readyCount}/${readiness.supportedCount}"
                    } else {
                        "Tap to diagnose"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun QuickActionsTile(
    onOpenLive: () -> Unit,
    onOpenDiagnose: () -> Unit,
    onOpenTuning: () -> Unit,
    onOpenFinder: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = {}, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(8.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                FilledTonalButton(
                    onClick = onOpenLive,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Live", maxLines = 1, fontSize = 12.sp)
                }
                FilledTonalButton(
                    onClick = onOpenDiagnose,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("DTC", maxLines = 1, fontSize = 12.sp)
                }
            }
            Row(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                FilledTonalButton(
                    onClick = onOpenTuning,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Tune", maxLines = 1, fontSize = 12.sp)
                }
                FilledTonalButton(
                    onClick = onOpenFinder,
                    modifier = Modifier.weight(1f).fillMaxHeight(),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Find", maxLines = 1, fontSize = 12.sp)
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun TripSummaryTile(
    trip: TripSnapshotUi,
    fallbackThrottle: LiveSensorUi?,
    onClick: () -> Unit,
    onLongClick: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val hasTripData = trip.active || trip.distanceKm > 0.0 || trip.avgLPer100Km != null
    if (!hasTripData && fallbackThrottle != null) {
        DashboardSensorTile(
            sensor = fallbackThrottle,
            onClick = onClick,
            onLongClick = onLongClick,
            modifier = modifier,
        )
        return
    }

    Surface(
        modifier = modifier
            .heightIn(min = 56.dp)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick),
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceContainer,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 14.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Trip & Fuel",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
            )
            Column {
                Text(
                    text = String.format(Locale.US, "%.1f km", trip.distanceKm),
                    style = MaterialTheme.typography.titleLarge.copy(
                        fontFeatureSettings = "tnum",
                    ),
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
                Text(
                    text = trip.avgLPer100Km?.let {
                        String.format(Locale.US, "%.1f L/100km", it)
                    } ?: "— L/100km",
                    style = MaterialTheme.typography.bodySmall.copy(
                        fontFeatureSettings = "tnum",
                    ),
                    color = MaterialTheme.colorScheme.primary,
                    maxLines = 1,
                )
            }
        }
    }
}

internal fun carGaugeScale(pid: Int): Pair<Double, Double> = when (pid) {
    0x0C -> 0.0 to 8000.0   // RPM
    0x0D -> 0.0 to 240.0    // Speed km/h
    0x05 -> -10.0 to 130.0  // Coolant C
    0x42 -> 10.0 to 16.0    // Control module voltage V
    0x0B -> 0.0 to 255.0    // MAP kPa
    0x04 -> 0.0 to 100.0    // Engine Load %
    0x0F -> -20.0 to 80.0   // Intake Air Temp C
    0x11 -> 0.0 to 100.0    // Throttle %
    0x2F -> 0.0 to 100.0    // Fuel Level %
    0x0E -> -64.0 to 64.0   // Timing Advance deg
    0x06, 0x07 -> -25.0 to 25.0 // Fuel trims %
    else -> 0.0 to 100.0
}

internal fun formatCarValue(sensor: LiveSensorUi): String = when (sensor.pid) {
    0x0C, 0x0D, 0x0B -> String.format(Locale.US, "%.0f", sensor.value)
    0x42 -> String.format(Locale.US, "%.2f", sensor.value)
    else -> String.format(Locale.US, "%.1f", sensor.value)
}

private fun placeholderSensor(pid: Int): LiveSensorUi = when (pid) {
    0x0C -> LiveSensorUi(pid, "RPM", "Engine RPM", 0.0, "rpm")
    0x0D -> LiveSensorUi(pid, "Speed", "Vehicle Speed", 0.0, "km/h")
    0x05 -> LiveSensorUi(pid, "Coolant", "Coolant Temperature", 0.0, "°C")
    0x42 -> LiveSensorUi(pid, "Battery", "Control Module Voltage", 0.0, "V")
    0x0B -> LiveSensorUi(pid, "MAP", "Intake Manifold Pressure", 0.0, "kPa")
    0x04 -> LiveSensorUi(pid, "Load", "Engine Load", 0.0, "%")
    0x0F -> LiveSensorUi(pid, "IAT", "Intake Air Temperature", 0.0, "°C")
    0x11 -> LiveSensorUi(pid, "Throttle", "Throttle Position", 0.0, "%")
    0x06 -> LiveSensorUi(pid, "STFT", "Short Term Fuel Trim", 0.0, "%")
    0x07 -> LiveSensorUi(pid, "LTFT", "Long Term Fuel Trim", 0.0, "%")
    0x0E -> LiveSensorUi(pid, "Timing", "Timing Advance", 0.0, "°")
    0x2F -> LiveSensorUi(pid, "Fuel", "Fuel Level", 0.0, "%")
    else -> LiveSensorUi(pid, "PID ${pid.toString(16).uppercase(Locale.US)}", "Sensor", 0.0, "")
}
