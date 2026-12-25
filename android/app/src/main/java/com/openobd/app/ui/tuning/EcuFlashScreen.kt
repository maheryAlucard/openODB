package com.openobd.app.ui.tuning

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.core.isVehicleMoving
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.FlashAuditUi
import com.openobd.app.model.ImageValidationUi
import com.openobd.app.ui.components.ActionResultBanner
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EcuFlashScreen(
    bridge: ObdCoreBridge,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    val status by bridge.connectionStatus.collectAsState()
    val connected = status == ConnectionStatus.CONNECTED_SIMULATOR ||
        status == ConnectionStatus.CONNECTED_ADAPTER
    val isSimulator = status == ConnectionStatus.CONNECTED_SIMULATOR
    val preflight by bridge.flashPreflight.collectAsState()
    val backup by bridge.stockBackup.collectAsState()
    val lastOutcome by bridge.lastFlashOutcome.collectAsState()
    val sensors by bridge.sensors.collectAsState()
    val isMoving = isVehicleMoving(sensors)

    var acknowledged by remember { mutableStateOf(false) }
    var simulateSafeBench by remember(isSimulator) { mutableStateOf(isSimulator) }
    var loadedImage by remember { mutableStateOf<ByteArray?>(null) }
    var loadedImageName by remember { mutableStateOf<String?>(null) }
    var imageValidation by remember { mutableStateOf<ImageValidationUi?>(null) }
    var statusMessage by remember { mutableStateOf<String?>(null) }
    var statusIsError by remember { mutableStateOf(false) }
    var showFlashConfirm by remember { mutableStateOf(false) }
    var showRestoreConfirm by remember { mutableStateOf(false) }

    fun showStatus(message: String, isError: Boolean = false) {
        statusMessage = message
        statusIsError = isError
        scope.launch { listState.animateScrollToItem(0) }
    }

    LaunchedEffect(connected, acknowledged, simulateSafeBench) {
        bridge.refreshFlashPreflight(
            userAcknowledged = acknowledged,
            simulateSafeBench = isSimulator && simulateSafeBench,
        )
    }

    val saveBackupLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri ->
        val data = backup?.data ?: return@rememberLauncherForActivityResult
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            context.contentResolver.openOutputStream(uri)?.use { it.write(data) }
                ?: error("Unable to open destination file")
            showStatus("Saved stock ROM backup (${data.size} bytes).", isError = false)
        }.onFailure { err ->
            showStatus("Backup save failed: ${err.message ?: "error"}", isError = true)
        }
    }

    val pickImageLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
                ?: error("Unable to read selected .bin file")
            loadedImage = bytes
            loadedImageName = uri.lastPathSegment ?: "calibration.bin"
            val validation = bridge.validateCalibrationImage(bytes)
            imageValidation = validation
            showStatus(validation.detail, isError = !validation.valid)
        }.onFailure { err ->
            showStatus("Failed to load .bin file: ${err.message ?: "error"}", isError = true)
        }
    }

    val latestAudit: List<FlashAuditUi> = lastOutcome?.auditLog ?: backup?.auditLog.orEmpty()

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text("ECU Flasher (Advanced)") },
                navigationIcon = {
                    IconButton(onClick = onClose) {
                        Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "Back")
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

            if (isMoving) {
                item(key = "moving_lock_banner") {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.errorContainer,
                        ),
                    ) {
                        Row(
                            modifier = Modifier.padding(14.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(
                                Icons.Outlined.ErrorOutline,
                                contentDescription = "Locked while moving",
                                tint = MaterialTheme.colorScheme.onErrorContainer,
                            )
                            Text(
                                text = "Vehicle in motion — all ECU read/flash/recovery operations are locked until parked.",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.onErrorContainer,
                            )
                        }
                    }
                }
            }

            // Action Result Banner (always on top)
            statusMessage?.let { msg ->
                item(key = "status_banner") {
                    ActionResultBanner(
                        title = if (statusIsError) "Action Failed" else "Action Complete",
                        message = msg,
                        isError = statusIsError,
                        onDismiss = { statusMessage = null },
                    )
                }
            }

            // Audit Log Card (surfaced near the top right after outcomes)
            if (latestAudit.isNotEmpty()) {
                item(key = "audit_log") {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer),
                    ) {
                        Column(
                            modifier = Modifier.padding(16.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Flash Audit Log",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            latestAudit.forEach { entry ->
                                Text(
                                    text = "• [${entry.stage}] ${entry.message}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }

            // Safety Banner
            item {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.errorContainer,
                    ),
                ) {
                    Row(
                        modifier = Modifier.padding(14.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Outlined.WarningAmber,
                            contentDescription = "Warning",
                            tint = MaterialTheme.colorScheme.onErrorContainer,
                        )
                        Text(
                            text = "Opt-in advanced tool. Only verified wired hardware (or Simulator dry-run) and user-supplied validated .bin files are permitted. Never flash on Bluetooth/Wi-Fi clones.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onErrorContainer,
                        )
                    }
                }
            }

            // Pre-Flash Safety Interlocks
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
                                text = "Pre-Flash Safety Interlocks",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            TextButton(
                                onClick = {
                                    bridge.refreshFlashPreflight(
                                        userAcknowledged = acknowledged,
                                        simulateSafeBench = isSimulator && simulateSafeBench,
                                    )
                                },
                            ) {
                                Text("Recheck")
                            }
                        }

                        preflight?.checks?.forEach { check ->
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Icon(
                                    imageVector = if (check.passed) Icons.Outlined.CheckCircle else Icons.Outlined.ErrorOutline,
                                    contentDescription = if (check.passed) "Passed" else "Blocked",
                                    tint = if (check.passed) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.error,
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = check.label,
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Text(
                                        text = check.detail,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                        }

                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Checkbox(
                                checked = acknowledged,
                                onCheckedChange = { acknowledged = it },
                            )
                            Text(
                                text = "I understand ECU flashing carries bricking risk and have a battery maintainer connected.",
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                    }
                }
            }

            // Step 1: Mandatory Stock ROM Backup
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
                            text = "1. Mandatory Stock ROM Backup",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        val b = backup
                        Text(
                            text = if (b != null) {
                                "Backup ready: ${b.sizeBytes} bytes @ ${b.startAddressHex} (CRC32 ${b.checksumHex})"
                            } else {
                                "A verified full stock backup is required before flashing any calibration."
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = if (b != null) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(
                                onClick = {
                                    bridge.runStockBackup(
                                        userAcknowledged = acknowledged,
                                        simulateSafeBench = isSimulator && simulateSafeBench,
                                    ) { result ->
                                        result.fold(
                                            onSuccess = { showStatus("Stock ROM backup completed (${it.sizeBytes} bytes, CRC32 ${it.checksumHex}).", isError = false) },
                                            onFailure = { showStatus("Backup failed: ${it.message}", isError = true) },
                                        )
                                    }
                                },
                                enabled = connected && (preflight?.canProceed == true) && !isMoving,
                            ) {
                                Text("Read Stock Backup")
                            }
                            if (b != null) {
                                OutlinedButton(
                                    onClick = { saveBackupLauncher.launch("openobd_stock_backup.bin") },
                                ) {
                                    Text("Save .bin")
                                }
                            }
                        }
                    }
                }
            }

            // Step 2: Load User Calibration .bin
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
                            text = "2. Load Verified Calibration (.bin)",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = imageValidation?.let {
                                "${loadedImageName ?: "file"}: ${it.detail}"
                            } ?: "Select a user-supplied .bin file matching the target region size and CRC-32 checksum.",
                            style = MaterialTheme.typography.bodySmall,
                            color = when {
                                imageValidation == null -> MaterialTheme.colorScheme.onSurfaceVariant
                                imageValidation?.valid == true -> MaterialTheme.colorScheme.secondary
                                else -> MaterialTheme.colorScheme.error
                            },
                        )
                        OutlinedButton(
                            onClick = { pickImageLauncher.launch(arrayOf("*/*")) },
                        ) {
                            Text("Select Calibration .bin")
                        }
                    }
                }
            }

            // Step 3: Flash & Recovery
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
                            text = "3. Flash & Recovery Mode",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.SemiBold,
                        )
                        val canFlash = connected &&
                            !isMoving &&
                            (preflight?.canProceed == true) &&
                            backup != null &&
                            (imageValidation?.valid == true) &&
                            loadedImage != null
                        Button(
                            onClick = { showFlashConfirm = true },
                            enabled = canFlash,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Flash Calibration Image")
                        }
                        OutlinedButton(
                            onClick = { showRestoreConfirm = true },
                            enabled = connected && !isMoving && (preflight?.canProceed == true) && backup != null,
                            colors = ButtonDefaults.outlinedButtonColors(
                                contentColor = MaterialTheme.colorScheme.error,
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text("Restore Stock Backup (Recovery)")
                        }
                    }
                }
            }

            item { Spacer(Modifier.height(16.dp)) }
        }
    }

    if (showFlashConfirm) {
        AlertDialog(
            onDismissRequest = { showFlashConfirm = false },
            title = { Text("Confirm ECU Flash") },
            text = {
                Text("Write ${loadedImage?.size ?: 0} bytes (${imageValidation?.checksumHex ?: ""}) to ECU calibration region? Do not disconnect power or cable during transfer.")
            },
            confirmButton = {
                Button(
                    onClick = {
                        val img = loadedImage
                        showFlashConfirm = false
                        if (!isMoving && img != null) {
                            bridge.runCalibrationFlash(
                                image = img,
                                userAcknowledged = acknowledged,
                                simulateSafeBench = isSimulator && simulateSafeBench,
                            ) { result ->
                                result.fold(
                                    onSuccess = { showStatus("Flash succeeded: ${it.bytesWritten} bytes across ${it.blocksTransferred} blocks (CRC32 ${it.checksumHex}).", isError = false) },
                                    onFailure = { showStatus("Flash failed: ${it.message}", isError = true) },
                                )
                            }
                        }
                    },
                    enabled = !isMoving,
                ) {
                    Text("Flash Now")
                }
            },
            dismissButton = {
                TextButton(onClick = { showFlashConfirm = false }) { Text("Cancel") }
            },
        )
    }

    if (showRestoreConfirm) {
        AlertDialog(
            onDismissRequest = { showRestoreConfirm = false },
            title = { Text("Restore Stock Backup?") },
            text = {
                Text("Recovery mode will erase the calibration region and restore the verified stock ROM backup (${backup?.checksumHex ?: ""}).")
            },
            confirmButton = {
                Button(
                    onClick = {
                        showRestoreConfirm = false
                        if (!isMoving) {
                            bridge.runStockRecoveryRestore(
                                userAcknowledged = acknowledged,
                                simulateSafeBench = isSimulator && simulateSafeBench,
                            ) { result ->
                                result.fold(
                                    onSuccess = { showStatus("Stock recovery complete: ${it.bytesWritten} bytes restored (CRC32 ${it.checksumHex}).", isError = false) },
                                    onFailure = { showStatus("Recovery failed: ${it.message}", isError = true) },
                                )
                            }
                        }
                    },
                    enabled = !isMoving,
                ) {
                    Text("Restore Stock")
                }
            },
            dismissButton = {
                TextButton(onClick = { showRestoreConfirm = false }) { Text("Cancel") }
            },
        )
    }
}
