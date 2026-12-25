package com.openobd.app.core

import android.annotation.SuppressLint
import android.bluetooth.BluetoothManager
import android.content.Context
import android.os.SystemClock
import com.openobd.app.core.transport.BleTransport
import com.openobd.app.core.transport.BluetoothClassicTransport
import com.openobd.app.core.transport.ObdTransport
import com.openobd.app.core.transport.UsbSerialTransport
import com.openobd.app.core.transport.WifiTcpTransport
import com.openobd.app.model.AccelRunUi
import com.openobd.app.model.AlertThresholdUi
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.DtcHistoryItemUi
import com.openobd.app.model.DtcUi
import com.openobd.app.model.DynoPointUi
import com.openobd.app.model.DynoPullUi
import com.openobd.app.model.EcuIdentityUi
import com.openobd.app.model.FlashAuditUi
import com.openobd.app.model.FlashOutcomeUi
import com.openobd.app.model.FlashPreflightUi
import com.openobd.app.model.FreezeFrameUi
import com.openobd.app.model.FuelTypeUi
import com.openobd.app.model.GpsFixUi
import com.openobd.app.model.GuidedCheckUi
import com.openobd.app.model.ImageValidationUi
import com.openobd.app.model.LinkTuningUi
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.Mode06TestUi
import com.openobd.app.model.ModuleDtcUi
import com.openobd.app.model.ModuleScanResultUi
import com.openobd.app.model.OemPidReadingUi
import com.openobd.app.model.PairedDeviceUi
import com.openobd.app.model.PreflightCheckUi
import com.openobd.app.model.ReadinessUi
import com.openobd.app.model.RecordedRow
import com.openobd.app.model.RecordingStateUi
import com.openobd.app.model.SavedSessionUi
import com.openobd.app.model.SavedTripUi
import com.openobd.app.model.SearchCategory
import com.openobd.app.model.ServiceRoutineOutcomeUi
import com.openobd.app.model.ServiceRoutineUi
import com.openobd.app.model.SimScenarioUi
import com.openobd.app.model.SmartFinderResult
import com.openobd.app.model.StockBackupUi
import com.openobd.app.model.TripConfigUi
import com.openobd.app.model.TripSnapshotUi
import com.openobd.app.model.TunerLiveStripUi
import com.openobd.app.model.TunerProfileUi
import com.openobd.app.model.VehicleDynamicsUi
import com.openobd.app.model.VehicleProfileUi
import com.openobd.app.model.WebhookConfigUi
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import uniffi.obd_ffi.FfiAccelMetric
import uniffi.obd_ffi.FfiAccelRunResult
import uniffi.obd_ffi.FfiDtcReport
import uniffi.obd_ffi.FfiDtcSeverity
import uniffi.obd_ffi.FfiDtcStatus
import uniffi.obd_ffi.FfiDynoPullSummary
import uniffi.obd_ffi.FfiEcuIdentity
import uniffi.obd_ffi.FfiException
import uniffi.obd_ffi.FfiFlashAuditEntry
import uniffi.obd_ffi.FfiFlashOutcome
import uniffi.obd_ffi.FfiFlashPreflightReport
import uniffi.obd_ffi.FfiFreezeFrame
import uniffi.obd_ffi.FfiFuelType
import uniffi.obd_ffi.FfiLinkTuningStats
import uniffi.obd_ffi.FfiMode06Test
import uniffi.obd_ffi.FfiModuleScanResult
import uniffi.obd_ffi.FfiOemPidReading
import uniffi.obd_ffi.FfiPollPriority
import uniffi.obd_ffi.FfiReadinessStatus
import uniffi.obd_ffi.FfiSearchKind
import uniffi.obd_ffi.FfiServiceRoutineKind
import uniffi.obd_ffi.FfiServiceRoutineOutcome
import uniffi.obd_ffi.FfiSimScenario
import uniffi.obd_ffi.FfiTransport
import uniffi.obd_ffi.FfiTransportMedium
import uniffi.obd_ffi.FfiTripConfig
import uniffi.obd_ffi.FfiTripSnapshot
import uniffi.obd_ffi.FfiTunerProfileId
import uniffi.obd_ffi.FfiVehicleDynamics
import uniffi.obd_ffi.ObdEngineHandle

/**
 * Facade bridging Jetpack Compose UI to the native Rust `obd-ffi` core via UniFFI.
 */
class ObdCoreBridge(private val appContext: Context? = null) {
    private val engine: ObdEngineHandle = ObdEngineHandle()
    private val garageRepo: GarageRepository? = appContext?.let { GarageRepository(it) }
    private val sessionDb: SessionDatabase? = appContext?.let { SessionDatabase(it) }
    private val gpsTracker = GpsTelemetryTracker()
    private val webhookPublisher = TelemetryWebhookPublisher()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var pollJob: Job? = null
    private var lastWebhookPublishMs: Long = 0L
    private var activeExternalTransport: ObdTransport? = null
    private var activeAdapterFactory: (() -> ObdTransport)? = null
    private var activeAdapterLabel: String? = null
    private var activeTransportMedium: FfiTransportMedium = FfiTransportMedium.SIMULATOR
    private var activeSessionId: Long? = null
    @Volatile
    private var lastLinkLatencyMs: UInt = 0u
    @Volatile
    private var linkErrorCount: UInt = 0u

    private val _connectionStatus = MutableStateFlow(ConnectionStatus.DISCONNECTED)
    val connectionStatus: StateFlow<ConnectionStatus> = _connectionStatus.asStateFlow()

    private val _activeTransportName = MutableStateFlow("Not connected")
    val activeTransportName: StateFlow<String> = _activeTransportName.asStateFlow()

    private val _lastError = MutableStateFlow<String?>(null)
    val lastError: StateFlow<String?> = _lastError.asStateFlow()

    private val _vin = MutableStateFlow("UNKNOWN")
    val vin: StateFlow<String> = _vin.asStateFlow()

    private val _sensors = MutableStateFlow(initialSensors())
    val sensors: StateFlow<List<LiveSensorUi>> = _sensors.asStateFlow()

    private val _alertThresholds = MutableStateFlow(defaultAlertThresholds())
    val alertThresholds: StateFlow<Map<Int, AlertThresholdUi>> = _alertThresholds.asStateFlow()

    private val _dtcs = MutableStateFlow<List<DtcUi>>(emptyList())
    val dtcs: StateFlow<List<DtcUi>> = _dtcs.asStateFlow()

    private val _freezeFrame = MutableStateFlow<FreezeFrameUi?>(null)
    val freezeFrame: StateFlow<FreezeFrameUi?> = _freezeFrame.asStateFlow()

    private val _mode06Tests = MutableStateFlow<List<Mode06TestUi>>(emptyList())
    val mode06Tests: StateFlow<List<Mode06TestUi>> = _mode06Tests.asStateFlow()

    private val _readiness = MutableStateFlow<ReadinessUi?>(null)
    val readiness: StateFlow<ReadinessUi?> = _readiness.asStateFlow()

    private val _supportedPidCount = MutableStateFlow(0)
    val supportedPidCount: StateFlow<Int> = _supportedPidCount.asStateFlow()

    private val _activeScenario = MutableStateFlow(SimScenarioUi.MISFIRE)
    val activeScenario: StateFlow<SimScenarioUi> = _activeScenario.asStateFlow()

    private val _recordingState = MutableStateFlow(RecordingStateUi())
    val recordingState: StateFlow<RecordingStateUi> = _recordingState.asStateFlow()

    private val _lastAdapter = MutableStateFlow(garageRepo?.loadLastAdapter())
    val lastAdapter: StateFlow<LastAdapterConfig?> = _lastAdapter.asStateFlow()

    private val _savedVehicles = MutableStateFlow(
        garageRepo?.loadVehicles() ?: listOf(
            VehicleProfileUi(
                vin = "1HGCM82633A004352",
                label = "Daily Driver (Demo)",
                adapterName = "Virtual ECU Simulator (Rust)",
                lastConnected = "Ready offline",
            ),
        ),
    )
    val savedVehicles: StateFlow<List<VehicleProfileUi>> = _savedVehicles.asStateFlow()

    private val _savedSessions = MutableStateFlow(sessionDb?.listRecentSessions().orEmpty())
    val savedSessions: StateFlow<List<SavedSessionUi>> = _savedSessions.asStateFlow()

    private val _dtcHistory = MutableStateFlow(sessionDb?.listDtcHistory().orEmpty())
    val dtcHistory: StateFlow<List<DtcHistoryItemUi>> = _dtcHistory.asStateFlow()

    private val _recentSearches = MutableStateFlow(garageRepo?.loadRecentSearches().orEmpty())
    val recentSearches: StateFlow<List<String>> = _recentSearches.asStateFlow()

    private val _pinnedShortcuts = MutableStateFlow(garageRepo?.loadPinnedShortcuts().orEmpty())
    val pinnedShortcuts: StateFlow<List<String>> = _pinnedShortcuts.asStateFlow()

    val gpsEnabled: StateFlow<Boolean> = gpsTracker.isEnabled
    val latestGpsFix: StateFlow<GpsFixUi?> = gpsTracker.latestFix

    private val _webhookConfig = MutableStateFlow(garageRepo?.loadWebhookConfig() ?: WebhookConfigUi())
    val webhookConfig: StateFlow<WebhookConfigUi> = _webhookConfig.asStateFlow()

    private val _vehicleDynamics = MutableStateFlow(garageRepo?.loadVehicleDynamics() ?: VehicleDynamicsUi())
    val vehicleDynamics: StateFlow<VehicleDynamicsUi> = _vehicleDynamics.asStateFlow()

    private val _accelRuns = MutableStateFlow<List<AccelRunUi>>(emptyList())
    val accelRuns: StateFlow<List<AccelRunUi>> = _accelRuns.asStateFlow()

    private val _lastDynoPull = MutableStateFlow<DynoPullUi?>(null)
    val lastDynoPull: StateFlow<DynoPullUi?> = _lastDynoPull.asStateFlow()

    private val _activeTunerProfileId = MutableStateFlow<String?>(null)
    val activeTunerProfileId: StateFlow<String?> = _activeTunerProfileId.asStateFlow()

    private val _tunerLiveStrip = MutableStateFlow(TunerLiveStripUi())
    val tunerLiveStrip: StateFlow<TunerLiveStripUi> = _tunerLiveStrip.asStateFlow()

    private val _ecuIdentity = MutableStateFlow<EcuIdentityUi?>(null)
    val ecuIdentity: StateFlow<EcuIdentityUi?> = _ecuIdentity.asStateFlow()

    private val _lastRoutineOutcome = MutableStateFlow<ServiceRoutineOutcomeUi?>(null)
    val lastRoutineOutcome: StateFlow<ServiceRoutineOutcomeUi?> = _lastRoutineOutcome.asStateFlow()

    private val _flashPreflight = MutableStateFlow<FlashPreflightUi?>(null)
    val flashPreflight: StateFlow<FlashPreflightUi?> = _flashPreflight.asStateFlow()

    private val _stockBackup = MutableStateFlow<StockBackupUi?>(null)
    val stockBackup: StateFlow<StockBackupUi?> = _stockBackup.asStateFlow()

    private val _lastFlashOutcome = MutableStateFlow<FlashOutcomeUi?>(null)
    val lastFlashOutcome: StateFlow<FlashOutcomeUi?> = _lastFlashOutcome.asStateFlow()

    private val _oemName = MutableStateFlow<String?>(null)
    val oemName: StateFlow<String?> = _oemName.asStateFlow()

    private val _oemPidReadings = MutableStateFlow<List<OemPidReadingUi>>(emptyList())
    val oemPidReadings: StateFlow<List<OemPidReadingUi>> = _oemPidReadings.asStateFlow()

    private val _moduleScanResults = MutableStateFlow<List<ModuleScanResultUi>>(emptyList())
    val moduleScanResults: StateFlow<List<ModuleScanResultUi>> = _moduleScanResults.asStateFlow()

    private val _isScanningModules = MutableStateFlow(false)
    val isScanningModules: StateFlow<Boolean> = _isScanningModules.asStateFlow()

    private val _tripConfig = MutableStateFlow(garageRepo?.loadTripConfig() ?: TripConfigUi())
    val tripConfig: StateFlow<TripConfigUi> = _tripConfig.asStateFlow()

    private val _tripSnapshot = MutableStateFlow(TripSnapshotUi())
    val tripSnapshot: StateFlow<TripSnapshotUi> = _tripSnapshot.asStateFlow()

    private val _savedTrips = MutableStateFlow(garageRepo?.loadTrips().orEmpty())
    val savedTrips: StateFlow<List<SavedTripUi>> = _savedTrips.asStateFlow()

    private val _linkTuning = MutableStateFlow(LinkTuningUi())
    val linkTuning: StateFlow<LinkTuningUi> = _linkTuning.asStateFlow()

    private var tripStartedAtWallMs: Long = 0L

    val serviceRoutines: List<ServiceRoutineUi> = listOf(
        ServiceRoutineUi(
            id = FfiServiceRoutineKind.THROTTLE_BODY_ADAPTATION.name,
            title = "Throttle Body Adaptation",
            description = "Re-learns closed/open throttle end-stops after cleaning or battery swap.",
            routineIdHex = "0x0201",
        ),
        ServiceRoutineUi(
            id = FfiServiceRoutineKind.SERVICE_INTERVAL_RESET.name,
            title = "Service Interval Reset",
            description = "Resets oil/inspection maintenance counters via UDS RoutineControl.",
            routineIdHex = "0x0202",
        ),
        ServiceRoutineUi(
            id = FfiServiceRoutineKind.BATTERY_REGISTRATION.name,
            title = "BMS Battery Registration",
            description = "Registers a newly installed 12V battery with the charging management system.",
            routineIdHex = "0x0203",
        ),
    )

    val tunerProfiles: List<TunerProfileUi> = engine.tunerProfiles().map { p ->
        TunerProfileUi(
            id = p.id.name,
            name = p.name,
            description = p.description,
            pidCount = p.pidList.size,
        )
    }

    private val latestPidValues = mutableMapOf<Int, Double>()
    private val recordedRows = mutableListOf<RecordedRow>()

    init {
        engine.configureVirtualDyno(_vehicleDynamics.value.toFfi())
        engine.configureTrip(_tripConfig.value.toFfi())
    }

    val guidedChecks: List<GuidedCheckUi> = engine.guidedChecks().map { c ->
        GuidedCheckUi(
            id = c.id,
            title = c.title,
            summary = c.summary,
            steps = c.steps,
            relatedPids = c.pidsToMonitor.map { it.toInt() and 0xFF },
        )
    }

    fun findGuidedCheck(id: String): GuidedCheckUi? = guidedChecks.find { it.id == id }

    fun renameVehicle(vin: String, newLabel: String) {
        val repo = garageRepo ?: return
        _savedVehicles.value = repo.renameVehicle(vin, newLabel)
    }

    fun reconnectLastAdapter(context: Context) {
        val last = _lastAdapter.value ?: return
        when (last.kind) {
            AdapterKind.SIMULATOR -> connectScenario(_activeScenario.value)
            AdapterKind.WIFI -> connectWifi(last.addressOrHost, last.port)
            AdapterKind.BT_CLASSIC -> connectBluetooth(context, last.addressOrHost)
            AdapterKind.BLE -> connectBle(context, last.addressOrHost)
            AdapterKind.USB -> connectUsb(context)
        }
    }

    private val trackedSubscriptions = listOf(
        0x0C to FfiPollPriority.FAST,
        0x0D to FfiPollPriority.FAST,
        0x10 to FfiPollPriority.MEDIUM,
        0x06 to FfiPollPriority.MEDIUM,
        0x05 to FfiPollPriority.SLOW,
        0x42 to FfiPollPriority.SLOW,
    )

    fun toggleSimulatorConnection() {
        if (_connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR ||
            _connectionStatus.value == ConnectionStatus.CONNECTED_ADAPTER ||
            _connectionStatus.value == ConnectionStatus.CONNECTING ||
            _connectionStatus.value == ConnectionStatus.RECONNECTING
        ) {
            disconnect()
            return
        }
        connectScenario(_activeScenario.value)
    }

    fun selectSimScenario(scenario: SimScenarioUi) {
        _activeScenario.value = scenario
        if (_connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR) {
            connectScenario(scenario)
        }
    }

    fun connectWifi(host: String = "192.168.0.10", port: Int = 35000) {
        val trimmed = host.trim()
        connectExternalTransport(
            transportFactory = { WifiTcpTransport(host = trimmed, port = port) },
            adapterConfig = LastAdapterConfig(AdapterKind.WIFI, trimmed, port, "Wi-Fi $trimmed:$port"),
        )
    }

    fun connectBluetooth(context: Context, address: String) {
        val addr = address.trim().uppercase()
        val ctx = context.applicationContext
        connectExternalTransport(
            transportFactory = { BluetoothClassicTransport(ctx, addr) },
            adapterConfig = LastAdapterConfig(AdapterKind.BT_CLASSIC, addr, label = "BT $addr"),
        )
    }

    fun connectBle(context: Context, address: String) {
        val addr = address.trim().uppercase()
        val ctx = context.applicationContext
        connectExternalTransport(
            transportFactory = { BleTransport(ctx, addr) },
            adapterConfig = LastAdapterConfig(AdapterKind.BLE, addr, label = "BLE $addr"),
        )
    }

    fun connectUsb(context: Context) {
        val ctx = context.applicationContext
        connectExternalTransport(
            transportFactory = { UsbSerialTransport(ctx) },
            adapterConfig = LastAdapterConfig(AdapterKind.USB, label = "USB Serial Cable"),
        )
    }

    @SuppressLint("MissingPermission")
    fun listPairedBluetoothDevices(context: Context): List<PairedDeviceUi> = runCatching {
        val manager = context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager
        val bonded = manager?.adapter?.bondedDevices.orEmpty()
        bonded.map { device ->
            val name = device.name ?: "Unnamed Device"
            val upper = name.uppercase()
            val likelyObd = OBD_KEYWORDS.any { upper.contains(it) }
            PairedDeviceUi(
                name = name,
                address = device.address,
                isLikelyObd = likelyObd,
            )
        }.sortedWith(compareByDescending<PairedDeviceUi> { it.isLikelyObd }.thenBy { it.name })
    }.getOrDefault(emptyList())

    private fun connectExternalTransport(
        transportFactory: () -> ObdTransport,
        adapterConfig: LastAdapterConfig,
    ) {
        pollJob?.cancel()
        pollJob = null
        synchronized(latestPidValues) { latestPidValues.clear() }
        lastLinkLatencyMs = 0u
        linkErrorCount = 0u
        _lastError.value = null
        _connectionStatus.value = ConnectionStatus.CONNECTING
        val initialTransport = transportFactory()
        _activeTransportName.value = initialTransport.name
        activeAdapterFactory = transportFactory
        activeAdapterLabel = initialTransport.name
        activeTransportMedium = adapterConfig.kind.toTransportMedium()

        scope.launch {
            runCatching {
                activeExternalTransport?.disconnect()
                initialTransport.connect().getOrThrow()
                activeExternalTransport = initialTransport

                val detectedVin = engine.connectExternal(wrapTransport(initialTransport))
                garageRepo?.saveLastAdapter(adapterConfig)
                _lastAdapter.value = adapterConfig
                finishConnectedSetup(detectedVin, ConnectionStatus.CONNECTED_ADAPTER, initialTransport.name)
            }.onFailure { err ->
                if (err is CancellationException) throw err
                runCatching { initialTransport.disconnect() }
                activeExternalTransport = null
                activeAdapterFactory = null
                activeAdapterLabel = null
                _lastError.value = err.message ?: "Unable to connect to adapter"
                _activeTransportName.value = "Connection failed"
                _connectionStatus.value = ConnectionStatus.ERROR
            }
        }
    }

    private fun connectScenario(scenario: SimScenarioUi) {
        pollJob?.cancel()
        pollJob = null
        synchronized(latestPidValues) { latestPidValues.clear() }
        lastLinkLatencyMs = 0u
        linkErrorCount = 0u
        activeAdapterFactory = null
        activeAdapterLabel = null
        _lastError.value = null
        _connectionStatus.value = ConnectionStatus.CONNECTING
        _activeTransportName.value = "Virtual ECU"
        activeTransportMedium = FfiTransportMedium.SIMULATOR

        scope.launch {
            runCatching {
                activeExternalTransport?.disconnect()
                activeExternalTransport = null

                val detectedVin = engine.connectSimulatorScenario(scenario.toFfi())
                val cfg = LastAdapterConfig(AdapterKind.SIMULATOR, label = "Virtual ECU")
                garageRepo?.saveLastAdapter(cfg)
                _lastAdapter.value = cfg
                finishConnectedSetup(detectedVin, ConnectionStatus.CONNECTED_SIMULATOR, "Virtual ECU")
            }.onFailure { err ->
                _lastError.value = err.message ?: "Simulator error"
                _connectionStatus.value = ConnectionStatus.ERROR
            }
        }
    }

    private fun finishConnectedSetup(
        detectedVin: String,
        targetStatus: ConnectionStatus,
        label: String,
    ) {
        _vin.value = detectedVin
        _activeTransportName.value = label
        garageRepo?.let { repo ->
            _savedVehicles.value = repo.upsertVehicle(detectedVin, label)
        }

        val discoveredCount = runCatching { engine.discoverSupportedPids().size }.getOrDefault(0)
        _supportedPidCount.value = discoveredCount
        _readiness.value = runCatching { engine.readReadiness().toUi() }.getOrNull()

        trackedSubscriptions.forEach { (pid, priority) ->
            engine.subscribePid(pid.toUByte(), priority)
        }

        val scannedDtcs = runCatching { engine.scanDtcs().map { it.toUi() } }.getOrDefault(emptyList())
        _dtcs.value = scannedDtcs
        sessionDb?.let { db ->
            db.recordDtcScan(detectedVin, scannedDtcs, System.currentTimeMillis())
            _dtcHistory.value = db.listDtcHistory()
        }
        _freezeFrame.value = runCatching { engine.readFreezeFrame()?.toUi() }.getOrNull()
        _mode06Tests.value = runCatching { engine.readMode06Tests().map { it.toUi() } }.getOrDefault(emptyList())
        _ecuIdentity.value = runCatching { engine.readEcuIdentity().toUi() }.getOrNull()
        _oemName.value = engine.currentOemName()
        _oemPidReadings.value = runCatching { engine.readOemPids(null).map { it.toUi() } }.getOrDefault(emptyList())
        tripStartedAtWallMs = System.currentTimeMillis()
        engine.startTrip(SystemClock.elapsedRealtime().toULong())
        _tripSnapshot.value = engine.tripSnapshot().toUi()
        _linkTuning.value = engine.linkTuningStats().toUi()
        _connectionStatus.value = targetStatus
        startPollingLoop()
    }

    private fun startPollingLoop() {
        pollJob?.cancel()
        pollJob = scope.launch {
            var consecutiveFailures = 0
            while (
                isActive && (
                    _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR ||
                        _connectionStatus.value == ConnectionStatus.CONNECTED_ADAPTER
                    )
            ) {
                val nowMs = SystemClock.elapsedRealtime().toULong()
                try {
                    val readings = engine.pollOnce(nowMs)
                    consecutiveFailures = 0
                    if (readings.isNotEmpty()) {
                        val readingByPid = readings.associateBy { it.pid.toInt() and 0xFF }
                        synchronized(latestPidValues) {
                            readingByPid.forEach { (pid, r) -> latestPidValues[pid] = r.value }
                            val mapKpa = latestPidValues[0x0B]
                            val baroKpa = latestPidValues[0x33] ?: DEFAULT_BARO_KPA
                            val lambda = latestPidValues[0x44]
                            _tunerLiveStrip.value = TunerLiveStripUi(
                                rpm = latestPidValues[0x0C],
                                speedKmh = latestPidValues[0x0D],
                                boostKpa = mapKpa?.let { it - baroKpa },
                                afr = lambda?.let { it * GAS_STOICH_AFR },
                                timingDeg = latestPidValues[0x0E],
                                throttlePct = latestPidValues[0x11],
                                stftPct = latestPidValues[0x06],
                                ltftPct = latestPidValues[0x07],
                            )
                        }
                        readingByPid[0x0D]?.let { spd ->
                            val completed = engine.updatePerformance(nowMs, spd.value)
                            if (completed.isNotEmpty()) {
                                _accelRuns.value = engine.bestPerformanceRuns().map { it.toUi() }
                            }
                        }
                        val dynSpeed = synchronized(latestPidValues) { latestPidValues[0x0D] }
                        val dynRpm = synchronized(latestPidValues) { latestPidValues[0x0C] }
                        val dynThrottle = synchronized(latestPidValues) { latestPidValues[0x11] }
                        if (dynSpeed != null && dynRpm != null && dynThrottle != null) {
                            engine.updateVirtualDyno(nowMs, dynSpeed, dynRpm, dynThrottle)?.let { pull ->
                                _lastDynoPull.value = pull.toUi()
                            }
                        }
                        val tripSpeed = synchronized(latestPidValues) { latestPidValues[0x0D] }
                        val tripMaf = synchronized(latestPidValues) { latestPidValues[0x10] }
                        val tripMap = synchronized(latestPidValues) { latestPidValues[0x0B] }
                        val tripIat = synchronized(latestPidValues) { latestPidValues[0x0F] }
                        val tripRpm = synchronized(latestPidValues) { latestPidValues[0x0C] }
                        if (tripSpeed != null && (tripMaf != null || (tripMap != null && tripRpm != null))) {
                            _tripSnapshot.value = engine.updateTrip(
                                timestampMs = nowMs,
                                speedKmh = tripSpeed,
                                mafGs = tripMaf,
                                mapKpa = tripMap,
                                iatC = tripIat,
                                rpm = tripRpm,
                            ).toUi()
                        }
                        _linkTuning.value = engine.linkTuningStats().toUi()
                        val updated = _sensors.value.map { current ->
                            val reading = readingByPid[current.pid]
                            if (reading != null) {
                                val history = engine.getHistory(reading.pid)
                                    .takeLast(MAX_CHART_POINTS)
                                    .map { it.value.toFloat() }
                                current.copy(
                                    shortName = reading.shortName,
                                    plainName = reading.plainName,
                                    value = reading.value,
                                    unit = reading.unit,
                                    history = history,
                                    isWarning = isValueWarning(current.pid, reading.value),
                                )
                            } else {
                                current
                            }
                        }
                        _sensors.value = updated
                        recordSnapshotIfActive(nowMs.toLong(), updated)
                    }
                } catch (ce: CancellationException) {
                    throw ce
                } catch (_: Throwable) {
                    if (_connectionStatus.value == ConnectionStatus.CONNECTED_ADAPTER) {
                        consecutiveFailures += 1
                        if (consecutiveFailures >= RECONNECT_FAILURE_THRESHOLD) {
                            val recovered = attemptAutoReconnectWithBackoff()
                            if (recovered) {
                                consecutiveFailures = 0
                            } else {
                                return@launch
                            }
                        }
                    }
                }
                delay(POLL_TICK_MS)
            }
        }
    }

    private suspend fun attemptAutoReconnectWithBackoff(): Boolean {
        val factory = activeAdapterFactory ?: return false
        val label = activeAdapterLabel ?: "Adapter"
        var delayMs = RECONNECT_BASE_DELAY_MS

        for (attempt in 1..RECONNECT_MAX_ATTEMPTS) {
            if (!scope.isActive) return false
            _connectionStatus.value = ConnectionStatus.RECONNECTING
            _activeTransportName.value = "Reconnecting ($attempt/$RECONNECT_MAX_ATTEMPTS)…"
            delay(delayMs)

            try {
                activeExternalTransport?.disconnect()
                val nextTransport = factory()
                nextTransport.connect().getOrThrow()
                engine.connectExternal(wrapTransport(nextTransport))
                activeExternalTransport = nextTransport
                lastLinkLatencyMs = 0u
                linkErrorCount = 0u
                trackedSubscriptions.forEach { (pid, priority) ->
                    engine.subscribePid(pid.toUByte(), priority)
                }
                _lastError.value = null
                _activeTransportName.value = label
                _connectionStatus.value = ConnectionStatus.CONNECTED_ADAPTER
                return true
            } catch (ce: CancellationException) {
                throw ce
            } catch (_: Throwable) {
                activeExternalTransport = null
                delayMs = (delayMs * 2L).coerceAtMost(RECONNECT_MAX_DELAY_MS)
            }
        }

        _lastError.value = "Adapter disconnected after $RECONNECT_MAX_ATTEMPTS reconnect attempts"
        _activeTransportName.value = "Connection lost"
        _connectionStatus.value = ConnectionStatus.ERROR
        return false
    }

    fun setGpsEnabled(context: Context, enabled: Boolean): Boolean =
        if (enabled) {
            gpsTracker.start(context)
        } else {
            gpsTracker.stop()
            true
        }

    fun updateWebhookConfig(enabled: Boolean, url: String, bearerToken: String) {
        val updated = _webhookConfig.value.copy(
            enabled = enabled,
            url = url.trim(),
            bearerToken = bearerToken.trim(),
        )
        _webhookConfig.value = updated
        garageRepo?.saveWebhookConfig(updated)
    }

    fun testWebhookPublish() {
        val cfg = _webhookConfig.value
        scope.launch {
            publishWebhookNow(cfg)
        }
    }

    private fun publishWebhookNow(cfg: WebhookConfigUi) {
        if (cfg.url.isBlank()) {
            _webhookConfig.value = _webhookConfig.value.copy(lastStatus = "Enter a webhook URL first")
            return
        }
        val result = webhookPublisher.publish(
            url = cfg.url,
            bearerToken = cfg.bearerToken,
            vin = _vin.value,
            sensors = _sensors.value,
            gps = if (gpsTracker.isEnabled.value) gpsTracker.latestFix.value else null,
        )
        val status = result.fold(
            onSuccess = { code -> "Published (HTTP $code)" },
            onFailure = { err -> "Failed: ${err.message ?: "error"}" },
        )
        _webhookConfig.value = _webhookConfig.value.copy(lastStatus = status)
    }

    private fun recordSnapshotIfActive(timestampMs: Long, snapshot: List<LiveSensorUi>) {
        val cfg = _webhookConfig.value
        if (cfg.enabled && cfg.url.isNotBlank()) {
            val nowWallMs = System.currentTimeMillis()
            if (nowWallMs - lastWebhookPublishMs >= WEBHOOK_MIN_INTERVAL_MS) {
                lastWebhookPublishMs = nowWallMs
                scope.launch { publishWebhookNow(cfg) }
            }
        }
        if (!_recordingState.value.isRecording) return
        val values = linkedMapOf<String, Double>()
        snapshot.forEach { values[it.shortName] = it.value }
        if (gpsTracker.isEnabled.value) {
            gpsTracker.latestFix.value?.let { fix ->
                values["GPS_LAT"] = fix.latitude
                values["GPS_LON"] = fix.longitude
                values["GPS_ALT_M"] = fix.altitudeM
                values["GPS_KMH"] = fix.speedKmh
            }
        }
        synchronized(recordedRows) {
            if (recordedRows.size >= MAX_RECORDED_ROWS) return
            recordedRows += RecordedRow(
                timestampMs = timestampMs,
                values = values,
            )
            _recordingState.value = _recordingState.value.copy(sampleCount = recordedRows.size)
        }
        val sessionId = activeSessionId
        if (sessionId != null) {
            sessionDb?.appendSample(sessionId, timestampMs, values)
        }
    }

    fun toggleRecording() {
        if (_recordingState.value.isRecording) {
            val count = _recordingState.value.sampleCount
            val finishingId = activeSessionId
            activeSessionId = null
            _recordingState.value = _recordingState.value.copy(isRecording = false)
            appContext?.let { ObdSessionService.stop(it) }
            if (finishingId != null) {
                scope.launch {
                    sessionDb?.finishSession(finishingId, System.currentTimeMillis(), count)
                    _savedSessions.value = sessionDb?.listRecentSessions().orEmpty()
                }
            }
        } else {
            synchronized(recordedRows) {
                recordedRows.clear()
            }
            val now = System.currentTimeMillis()
            val vin = _vin.value
            val adapter = _activeTransportName.value
            _recordingState.value = RecordingStateUi(
                isRecording = true,
                sampleCount = 0,
                startedAtMs = now,
            )
            appContext?.let { ObdSessionService.start(it, "Recording $adapter") }
            scope.launch {
                sessionDb?.let { db ->
                    activeSessionId = db.startSession(vin, adapter, now)
                    _savedSessions.value = db.listRecentSessions()
                }
            }
        }
    }

    fun deleteSavedSession(sessionId: Long) {
        scope.launch {
            sessionDb?.let { db ->
                db.deleteSession(sessionId)
                _savedSessions.value = db.listRecentSessions()
            }
        }
    }

    private fun resolveSessionRows(sessionId: Long?): List<RecordedRow> =
        if (sessionId != null) {
            sessionDb?.loadSessionRows(sessionId).orEmpty()
        } else {
            synchronized(recordedRows) { recordedRows.toList() }
        }

    fun buildSessionCsv(sessionId: Long? = null): String {
        val rows = resolveSessionRows(sessionId)
        val columns = if (rows.isNotEmpty() && sessionId != null) {
            rows.flatMap { it.values.keys }.distinct()
        } else {
            _sensors.value.map { it.shortName }
        }
        val sb = StringBuilder()
        sb.append("timestamp_ms,").append(columns.joinToString(",")).append('\n')
        for (row in rows) {
            sb.append(row.timestampMs)
            for (col in columns) {
                val v = row.values[col]
                sb.append(',').append(v?.let { String.format(java.util.Locale.US, "%.2f", it) } ?: "")
            }
            sb.append('\n')
        }
        return sb.toString()
    }

    fun buildSessionJson(sessionId: Long? = null): String {
        val rows = resolveSessionRows(sessionId)
        val samples = JSONArray()
        for (row in rows) {
            val valuesObj = JSONObject()
            row.values.forEach { (k, v) -> valuesObj.put(k, v) }
            samples.put(
                JSONObject().apply {
                    put("timestampMs", row.timestampMs)
                    put("values", valuesObj)
                },
            )
        }
        val root = JSONObject().apply {
            put("vin", _vin.value)
            put("sessionId", sessionId ?: JSONObject.NULL)
            put("exportedAtMs", System.currentTimeMillis())
            put("sampleCount", rows.size)
            put("samples", samples)
        }
        return root.toString(2)
    }

    fun buildHealthReportText(): String = buildString {
        appendLine("OpenOBD Vehicle Health Report")
        appendLine("==============================")
        appendLine("VIN: ${_vin.value}")
        appendLine("Connection: ${_activeTransportName.value}")
        _readiness.value?.let { r ->
            appendLine("MIL Lamp: ${if (r.milOn) "ON" else "OFF"}")
            appendLine("Readiness Monitors: ${r.readyCount}/${r.supportedCount} ready")
        }
        appendLine("Discovered PIDs: ${_supportedPidCount.value}")
        appendLine()
        val dtcs = _dtcs.value
        appendLine("Fault Codes (${dtcs.size}):")
        if (dtcs.isEmpty()) {
            appendLine("  None detected")
        } else {
            dtcs.forEach { d ->
                appendLine("  - [${d.group.label}] ${d.code}: ${d.title}")
            }
        }
        _freezeFrame.value?.let { ff ->
            appendLine()
            appendLine("Freeze Frame (${ff.dtcCode}):")
            appendLine("  RPM: ${ff.rpm ?: "-"} | Coolant: ${ff.coolantTempC ?: "-"} °C | Speed: ${ff.speedKmh ?: "-"} km/h")
        }
        appendLine()
        appendLine("Latest Live Readings:")
        _sensors.value.forEach { s ->
            appendLine("  ${s.shortName} (${s.plainName}): ${String.format(java.util.Locale.US, "%.1f", s.value)} ${s.unit}")
        }
    }

    fun disconnect() {
        pollJob?.cancel()
        pollJob = null
        synchronized(latestPidValues) { latestPidValues.clear() }
        lastLinkLatencyMs = 0u
        linkErrorCount = 0u
        activeAdapterFactory = null
        activeAdapterLabel = null
        val finishingId = activeSessionId
        val sampleCount = _recordingState.value.sampleCount
        activeSessionId = null
        if (_recordingState.value.isRecording) {
            _recordingState.value = _recordingState.value.copy(isRecording = false)
        }
        appContext?.let { ObdSessionService.stop(it) }
        scope.launch {
            if (finishingId != null) {
                sessionDb?.finishSession(finishingId, System.currentTimeMillis(), sampleCount)
                _savedSessions.value = sessionDb?.listRecentSessions().orEmpty()
            }
            engine.disconnect()
            activeExternalTransport?.disconnect()
            activeExternalTransport = null
            synchronized(latestPidValues) { latestPidValues.clear() }
            lastLinkLatencyMs = 0u
            linkErrorCount = 0u
            _readiness.value = null
            _freezeFrame.value = null
            _mode06Tests.value = emptyList()
            _ecuIdentity.value = null
            _lastRoutineOutcome.value = null
            _flashPreflight.value = null
            _stockBackup.value = null
            _lastFlashOutcome.value = null
            _supportedPidCount.value = 0
            _activeTransportName.value = "Not connected"
            _connectionStatus.value = ConnectionStatus.DISCONNECTED
        }
    }

    private suspend fun <T> withExclusiveBus(block: suspend () -> T): T {
        pollJob?.cancelAndJoin()
        pollJob = null
        return try {
            block()
        } finally {
            if (_connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR ||
                _connectionStatus.value == ConnectionStatus.CONNECTED_ADAPTER
            ) {
                startPollingLoop()
            }
        }
    }

    fun clearActiveAndPendingDtcs() {
        scope.launch {
            withExclusiveBus {
                runCatching {
                    engine.clearDtcs()
                    _dtcs.value = engine.scanDtcs().map { it.toUi() }
                    _readiness.value = runCatching { engine.readReadiness().toUi() }.getOrNull()
                    _freezeFrame.value = runCatching { engine.readFreezeFrame()?.toUi() }.getOrNull()
                }
            }
        }
    }

    fun recordSearch(query: String) {
        val repo = garageRepo ?: return
        _recentSearches.value = repo.addRecentSearch(query)
    }

    fun togglePinnedShortcut(label: String) {
        val repo = garageRepo ?: return
        _pinnedShortcuts.value = repo.togglePinnedShortcut(label)
    }

    fun contextualDtcSuggestions(): List<SmartFinderResult> {
        val activeDtcs = _dtcs.value.filter { it.group == DtcGroup.ACTIVE }
        if (activeDtcs.isEmpty()) return emptyList()
        return activeDtcs.map { dtc ->
            SmartFinderResult(
                id = dtc.code,
                category = SearchCategory.FAULT,
                title = "${dtc.code} — ${dtc.title}",
                subtitle = dtc.explanation,
                matchReason = "Active DTC",
                relatedPids = dtc.relatedPids,
            )
        }
    }

    fun search(query: String, category: SearchCategory): List<SmartFinderResult> {
        val rawHits = engine.search(query, 25u)
        val mapped = rawHits.map { hit ->
            SmartFinderResult(
                id = hit.id,
                category = hit.kind.toSearchCategory(),
                title = hit.title,
                subtitle = hit.subtitle,
                matchReason = hit.matchReason,
                relatedPids = hit.relatedPids.map { it.toInt() and 0xFF },
            )
        }
        return if (category == SearchCategory.ALL) {
            mapped
        } else {
            mapped.filter { it.category == category }
        }
    }

    fun close() {
        pollJob?.cancel()
        gpsTracker.stop()
        appContext?.let { ObdSessionService.stop(it) }
        engine.disconnect()
        runBlocking { activeExternalTransport?.disconnect() }
        activeExternalTransport = null
        scope.cancel()
    }

    private fun wrapTransport(transport: ObdTransport): FfiTransportAdapter =
        FfiTransportAdapter(
            transport = transport,
            onLatencyMs = { latency -> lastLinkLatencyMs = latency },
            onError = { linkErrorCount += 1u },
        )

    private class FfiTransportAdapter(
        private val transport: ObdTransport,
        private val onLatencyMs: (UInt) -> Unit,
        private val onError: () -> Unit,
    ) : FfiTransport {
        override fun sendCommand(cmd: String): String = runBlocking {
            val startMs = SystemClock.elapsedRealtime()
            transport.sendCommand(cmd).fold(
                onSuccess = { response ->
                    val elapsed = (SystemClock.elapsedRealtime() - startMs).coerceAtLeast(0L)
                    onLatencyMs(elapsed.coerceAtMost(UInt.MAX_VALUE.toLong()).toUInt())
                    response
                },
                onFailure = { err ->
                    onError()
                    throw FfiException.Message(err.message ?: "Transport command failed")
                },
            )
        }
    }

    private fun SimScenarioUi.toFfi(): FfiSimScenario = when (this) {
        SimScenarioUi.HEALTHY -> FfiSimScenario.HEALTHY_CRUISE
        SimScenarioUi.OVERHEATING -> FfiSimScenario.OVERHEATING
        SimScenarioUi.MISFIRE -> FfiSimScenario.CYLINDER1_MISFIRE
        SimScenarioUi.WEAK_BATTERY -> FfiSimScenario.WEAK_ALTERNATOR
        SimScenarioUi.LEAN_TRIM -> FfiSimScenario.LEAN_FUEL_TRIM
        SimScenarioUi.WOT_PULL -> FfiSimScenario.WOT_PULL
        SimScenarioUi.STAGE1_BOOST -> FfiSimScenario.STAGE1_BOOST
    }

    private fun VehicleDynamicsUi.toFfi(): FfiVehicleDynamics = FfiVehicleDynamics(
        curbWeightKg = curbWeightKg,
        dragCoefficient = dragCoefficient,
        frontalAreaM2 = frontalAreaM2,
        rollingResistance = rollingResistance,
        drivetrainLossPct = drivetrainLossPct,
        airDensityKgM3 = airDensityKgM3,
        wotThrottleThresholdPct = wotThrottleThresholdPct,
    )

    private fun FfiAccelRunResult.toUi(): AccelRunUi {
        val (label, isDistance) = when (metric) {
            FfiAccelMetric.ZERO_TO60_KMH -> "0–60 km/h" to false
            FfiAccelMetric.ZERO_TO100_KMH -> "0–100 km/h" to false
            FfiAccelMetric.HUNDRED_TO200_KMH -> "100–200 km/h" to false
            FfiAccelMetric.ZERO_TO60_MPH -> "0–60 mph" to false
            FfiAccelMetric.SIXTY_TO130_MPH -> "60–130 mph" to false
            FfiAccelMetric.EIGHTH_MILE -> "1/8 mile" to true
            FfiAccelMetric.QUARTER_MILE -> "1/4 mile" to true
        }
        return AccelRunUi(
            metricLabel = label,
            elapsedSec = elapsedMs.toDouble() / 1000.0,
            endSpeedKmh = endSpeedKmh,
            isDistanceRun = isDistance,
        )
    }

    private fun FfiDynoPullSummary.toUi(): DynoPullUi = DynoPullUi(
        peakWheelHp = peakWheelHp,
        peakWheelHpRpm = peakWheelHpRpm,
        peakCrankHp = peakCrankHp,
        peakWheelTorqueNm = peakWheelTorqueNm,
        peakTorqueRpm = peakTorqueRpm,
        peakCrankTorqueNm = peakCrankTorqueNm,
        points = points.map { p ->
            DynoPointUi(
                rpm = p.rpm.toFloat(),
                wheelHp = p.wheelHp.toFloat(),
                crankHp = p.crankHp.toFloat(),
                wheelTorqueNm = p.wheelTorqueNm.toFloat(),
                crankTorqueNm = p.crankTorqueNm.toFloat(),
            )
        },
    )

    private fun FfiReadinessStatus.toUi(): ReadinessUi = ReadinessUi(
        milOn = milOn,
        dtcCount = dtcCount.toInt() and 0xFF,
        readyCount = readyCount.toInt() and 0xFF,
        supportedCount = supportedCount.toInt() and 0xFF,
    )

    private fun FfiFreezeFrame.toUi(): FreezeFrameUi = FreezeFrameUi(
        dtcCode = dtcCode,
        coolantTempC = coolantTempC,
        rpm = rpm,
        speedKmh = speedKmh,
    )

    private fun FfiMode06Test.toUi(): Mode06TestUi = Mode06TestUi(
        mid = mid.toInt() and 0xFF,
        tid = tid.toInt() and 0xFF,
        monitorName = monitorName,
        testName = testName,
        value = value.toInt() and 0xFFFF,
        min = min.toInt() and 0xFFFF,
        max = max.toInt() and 0xFFFF,
        passed = passed,
    )

    private fun FfiEcuIdentity.toUi(): EcuIdentityUi = EcuIdentityUi(
        vin = vin,
        hardwareNumber = hardwareNumber,
        softwareNumber = softwareNumber,
        appSoftwareId = appSoftwareId,
        calibrationId = calibrationId,
        bootSoftwareId = bootSoftwareId,
        flashCounter = flashCounter?.toInt(),
    )

    private fun FfiServiceRoutineOutcome.toUi(): ServiceRoutineOutcomeUi = ServiceRoutineOutcomeUi(
        routineName = routineName,
        routineIdHex = String.format(java.util.Locale.US, "0x%04X", routineId.toInt() and 0xFFFF),
        succeeded = succeeded,
        message = message,
    )

    private fun AdapterKind.toTransportMedium(): FfiTransportMedium = when (this) {
        AdapterKind.SIMULATOR -> FfiTransportMedium.SIMULATOR
        AdapterKind.USB -> FfiTransportMedium.USB_WIRED
        AdapterKind.BT_CLASSIC -> FfiTransportMedium.BLUETOOTH_CLASSIC
        AdapterKind.BLE -> FfiTransportMedium.BLE
        AdapterKind.WIFI -> FfiTransportMedium.WIFI_TCP
    }

    private fun FfiFlashPreflightReport.toUi(): FlashPreflightUi = FlashPreflightUi(
        canProceed = canProceed,
        checks = checks.map { c ->
            PreflightCheckUi(id = c.id, label = c.label, passed = c.passed, detail = c.detail)
        },
        blockingReasons = blockingReasons,
    )

    private fun FfiFlashAuditEntry.toUi(): FlashAuditUi = FlashAuditUi(
        stage = stage,
        message = message,
    )

    private fun FfiFlashOutcome.toUi(): FlashOutcomeUi = FlashOutcomeUi(
        profileId = profileId,
        bytesWritten = bytesWritten.toInt(),
        blocksTransferred = blocksTransferred.toInt(),
        checksumHex = String.format(java.util.Locale.US, "0x%08X", checksum.toLong() and 0xFFFFFFFFL),
        auditLog = auditLog.map { it.toUi() },
    )

    private fun FfiDtcReport.toUi(): DtcUi = DtcUi(
        code = code,
        group = when (status) {
            FfiDtcStatus.ACTIVE -> DtcGroup.ACTIVE
            FfiDtcStatus.PENDING -> DtcGroup.PENDING
            FfiDtcStatus.PERMANENT -> DtcGroup.PERMANENT
        },
        title = title,
        explanation = plainExplanation,
        likelyCauses = likelyCauses,
        relatedPids = relatedPids.map { it.toInt() and 0xFF },
        isCritical = severity == FfiDtcSeverity.CRITICAL,
    )

    private fun FfiSearchKind.toSearchCategory(): SearchCategory = when (this) {
        FfiSearchKind.PID -> SearchCategory.SENSOR
        FfiSearchKind.DTC -> SearchCategory.FAULT
        FfiSearchKind.SYMPTOM -> SearchCategory.SYMPTOM
        FfiSearchKind.GUIDED_CHECK -> SearchCategory.CHECK
    }

    fun updateAlertThreshold(pid: Int, min: Double?, max: Double?) {
        _alertThresholds.value = _alertThresholds.value.toMutableMap().apply {
            put(pid, AlertThresholdUi(min = min, max = max))
        }
        recomputeSensorWarnings()
    }

    fun resetPerformanceRuns() {
        engine.resetPerformance()
        _accelRuns.value = emptyList()
    }

    fun updateVehicleDynamics(dynamics: VehicleDynamicsUi) {
        _vehicleDynamics.value = dynamics
        garageRepo?.saveVehicleDynamics(dynamics)
        engine.configureVirtualDyno(dynamics.toFfi())
    }

    fun finishVirtualDynoPull() {
        engine.finishVirtualDynoPull()?.let { pull ->
            _lastDynoPull.value = pull.toUi()
        }
    }

    fun activateTunerProfile(profileId: String) {
        val ffiId = FfiTunerProfileId.entries.find { it.name == profileId } ?: return
        engine.applyTunerProfile(ffiId)
        _activeTunerProfileId.value = profileId
    }

    fun deactivateTunerProfile() {
        _activeTunerProfileId.value = null
        trackedSubscriptions.forEach { (pid, priority) ->
            engine.subscribePid(pid.toUByte(), priority)
        }
    }

    fun exportTunerCsv(includeDerived: Boolean = true): String =
        engine.exportTunerCsv(ByteArray(0), includeDerived)

    fun startStage1Demo() {
        _activeScenario.value = SimScenarioUi.STAGE1_BOOST
        connectScenario(SimScenarioUi.STAGE1_BOOST)
    }

    fun refreshEcuIdentity() {
        scope.launch {
            _ecuIdentity.value = runCatching { engine.readEcuIdentity().toUi() }.getOrNull()
        }
    }

    fun runServiceRoutine(routineId: String, simulateKoeo: Boolean = false) {
        val kind = FfiServiceRoutineKind.entries.find { it.name == routineId } ?: return
        scope.launch {
            val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
            val liveVoltage = synchronized(latestPidValues) { latestPidValues[0x42] } ?: Double.NaN
            val liveRpm = synchronized(latestPidValues) { latestPidValues[0x0C] } ?: Double.NaN
            val voltage = if (isSim && simulateKoeo) 12.6 else liveVoltage
            val rpm = if (isSim && simulateKoeo) 0.0 else liveRpm

            val outcome = withExclusiveBus {
                runCatching {
                    engine.runServiceRoutine(kind, voltage, rpm).toUi()
                }.getOrElse { err ->
                    ServiceRoutineOutcomeUi(
                        routineName = routineId,
                        routineIdHex = "0x----",
                        succeeded = false,
                        message = err.message ?: "Unable to run service routine",
                    )
                }
            }
            _lastRoutineOutcome.value = outcome
        }
    }

    private fun resolveFlashTelemetry(simulateSafeBench: Boolean): Triple<Double, Double, Double> {
        val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
        if (isSim && simulateSafeBench) {
            return Triple(13.2, 0.0, 0.0)
        }
        return synchronized(latestPidValues) {
            Triple(
                latestPidValues[0x42] ?: Double.NaN,
                latestPidValues[0x0C] ?: Double.NaN,
                latestPidValues[0x0D] ?: Double.NaN,
            )
        }
    }

    fun refreshFlashPreflight(userAcknowledged: Boolean, simulateSafeBench: Boolean = false) {
        val (voltage, rpm, speed) = resolveFlashTelemetry(simulateSafeBench)
        val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
        val latencyMs = if (isSim) 8u else lastLinkLatencyMs
        val errors = if (isSim) 0u else linkErrorCount
        _flashPreflight.value = engine.evaluateFlashPreflight(
            medium = activeTransportMedium,
            batteryVoltageV = voltage,
            engineRpm = rpm,
            vehicleSpeedKmh = speed,
            linkLatencyMs = latencyMs,
            linkErrorCount = errors,
            userAcknowledged = userAcknowledged,
        ).toUi()
    }

    fun validateCalibrationImage(bytes: ByteArray): ImageValidationUi {
        val v = engine.validateCalibrationImage(bytes)
        return ImageValidationUi(
            valid = v.valid,
            expectedSize = v.expectedSize.toInt(),
            checksumHex = String.format(java.util.Locale.US, "0x%08X", v.checksum.toLong() and 0xFFFFFFFFL),
            detail = v.detail,
        )
    }

    fun runStockBackup(
        userAcknowledged: Boolean,
        simulateSafeBench: Boolean = false,
        onDone: (Result<StockBackupUi>) -> Unit = {},
    ) {
        scope.launch {
            val (voltage, rpm, speed) = resolveFlashTelemetry(simulateSafeBench)
            val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
            val latencyMs = if (isSim) 8u else lastLinkLatencyMs
            val errors = if (isSim) 0u else linkErrorCount
            val result = withExclusiveBus {
                runCatching {
                    val b = engine.backupStockRom(
                        medium = activeTransportMedium,
                        batteryVoltageV = voltage,
                        engineRpm = rpm,
                        vehicleSpeedKmh = speed,
                        linkLatencyMs = latencyMs,
                        linkErrorCount = errors,
                        userAcknowledged = userAcknowledged,
                    )
                    StockBackupUi(
                        profileId = b.profileId,
                        startAddressHex = String.format(java.util.Locale.US, "0x%08X", b.startAddress.toLong() and 0xFFFFFFFFL),
                        sizeBytes = b.data.size,
                        checksumHex = String.format(java.util.Locale.US, "0x%08X", b.checksum.toLong() and 0xFFFFFFFFL),
                        data = b.data,
                        auditLog = b.auditLog.map { it.toUi() },
                    )
                }
            }
            result.getOrNull()?.let { _stockBackup.value = it }
            withContext(Dispatchers.Main) { onDone(result) }
        }
    }

    fun runCalibrationFlash(
        image: ByteArray,
        userAcknowledged: Boolean,
        simulateSafeBench: Boolean = false,
        onDone: (Result<FlashOutcomeUi>) -> Unit = {},
    ) {
        scope.launch {
            val (voltage, rpm, speed) = resolveFlashTelemetry(simulateSafeBench)
            val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
            val latencyMs = if (isSim) 8u else lastLinkLatencyMs
            val errors = if (isSim) 0u else linkErrorCount
            val result = withExclusiveBus {
                runCatching {
                    engine.flashCalibrationImage(
                        image = image,
                        medium = activeTransportMedium,
                        batteryVoltageV = voltage,
                        engineRpm = rpm,
                        vehicleSpeedKmh = speed,
                        linkLatencyMs = latencyMs,
                        linkErrorCount = errors,
                        userAcknowledged = userAcknowledged,
                    ).toUi()
                }
            }
            result.getOrNull()?.let { _lastFlashOutcome.value = it }
            withContext(Dispatchers.Main) { onDone(result) }
        }
    }

    fun runStockRecoveryRestore(
        userAcknowledged: Boolean,
        simulateSafeBench: Boolean = false,
        onDone: (Result<FlashOutcomeUi>) -> Unit = {},
    ) {
        scope.launch {
            val (voltage, rpm, speed) = resolveFlashTelemetry(simulateSafeBench)
            val isSim = _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR
            val latencyMs = if (isSim) 8u else lastLinkLatencyMs
            val errors = if (isSim) 0u else linkErrorCount
            val result = withExclusiveBus {
                runCatching {
                    engine.restoreStockBackup(
                        medium = activeTransportMedium,
                        batteryVoltageV = voltage,
                        engineRpm = rpm,
                        vehicleSpeedKmh = speed,
                        linkLatencyMs = latencyMs,
                        linkErrorCount = errors,
                        userAcknowledged = userAcknowledged,
                    ).toUi()
                }
            }
            result.getOrNull()?.let { _lastFlashOutcome.value = it }
            withContext(Dispatchers.Main) { onDone(result) }
        }
    }

    fun resetAlertThreshold(pid: Int) {
        val defaults = defaultAlertThresholds()
        _alertThresholds.value = _alertThresholds.value.toMutableMap().apply {
            val default = defaults[pid]
            if (default != null) put(pid, default) else remove(pid)
        }
        recomputeSensorWarnings()
    }

    fun scanAllModules() {
        if (_isScanningModules.value) return
        scope.launch {
            _isScanningModules.value = true
            try {
                val results = withExclusiveBus {
                    runCatching { engine.scanAllModules().map { it.toUi() } }.getOrDefault(emptyList())
                }
                _moduleScanResults.value = results
            } finally {
                _isScanningModules.value = false
            }
        }
    }

    fun refreshOemPids(oemOverride: String? = null) {
        scope.launch {
            val readings = withExclusiveBus {
                runCatching { engine.readOemPids(oemOverride).map { it.toUi() } }.getOrDefault(emptyList())
            }
            _oemPidReadings.value = readings
        }
    }

    fun updateTripConfig(config: TripConfigUi) {
        _tripConfig.value = config
        garageRepo?.saveTripConfig(config)
        engine.configureTrip(config.toFfi())
        _tripSnapshot.value = engine.tripSnapshot().toUi()
    }

    fun startNewTrip() {
        tripStartedAtWallMs = System.currentTimeMillis()
        engine.startTrip(SystemClock.elapsedRealtime().toULong())
        _tripSnapshot.value = engine.tripSnapshot().toUi()
    }

    fun saveAndResetTrip(): SavedTripUi? {
        val snap = engine.tripSnapshot().toUi()
        val nowWall = System.currentTimeMillis()
        var saved: SavedTripUi? = null
        if (snap.durationSec > 0.0 || snap.distanceKm > 0.0) {
            val entry = SavedTripUi(
                id = nowWall,
                vin = _vin.value,
                startedAtMs = if (tripStartedAtWallMs > 0L) tripStartedAtWallMs else nowWall,
                endedAtMs = nowWall,
                distanceKm = snap.distanceKm,
                durationSec = snap.durationSec,
                fuelUsedL = snap.fuelUsedL,
                avgLPer100Km = snap.avgLPer100Km,
                avgMpgUs = snap.avgMpgUs,
                tripCost = snap.tripCost,
            )
            saved = entry
            _savedTrips.value = garageRepo?.saveTrip(entry) ?: (listOf(entry) + _savedTrips.value)
        }
        startNewTrip()
        return saved
    }

    fun deleteSavedTrip(tripId: Long) {
        _savedTrips.value = garageRepo?.deleteTrip(tripId)
            ?: _savedTrips.value.filterNot { it.id == tripId }
    }

    fun buildTripHistoryCsv(): String {
        val sb = StringBuilder()
        sb.append("vin,started_at_ms,ended_at_ms,distance_km,duration_sec,fuel_used_l,avg_l_per_100km,avg_mpg_us,trip_cost\n")
        for (t in _savedTrips.value) {
            val l100 = t.avgLPer100Km?.let { String.format(java.util.Locale.US, "%.2f", it) }.orEmpty()
            val mpg = t.avgMpgUs?.let { String.format(java.util.Locale.US, "%.2f", it) }.orEmpty()
            sb.append(
                String.format(
                    java.util.Locale.US,
                    "%s,%d,%d,%.3f,%.1f,%.3f,%s,%s,%.2f\n",
                    t.vin,
                    t.startedAtMs,
                    t.endedAtMs,
                    t.distanceKm,
                    t.durationSec,
                    t.fuelUsedL,
                    l100,
                    mpg,
                    t.tripCost,
                ),
            )
        }
        return sb.toString()
    }

    private fun FfiOemPidReading.toUi(): OemPidReadingUi = OemPidReadingUi(
        oemName = oemName,
        didHex = String.format(java.util.Locale.US, "0x%04X", did.toInt() and 0xFFFF),
        shortName = shortName,
        plainName = plainName,
        value = value,
        unit = unit,
        ecuHeader = ecuHeader,
        isWarning = isWarning,
    )

    private fun FfiModuleScanResult.toUi(): ModuleScanResultUi = ModuleScanResultUi(
        txHeaderHex = String.format(java.util.Locale.US, "0x%03X", txHeader.toInt() and 0xFFF),
        rxHeaderHex = String.format(java.util.Locale.US, "0x%03X", rxHeader.toInt() and 0xFFF),
        shortName = shortName,
        name = name,
        responding = responding,
        dtcs = dtcs.map { d ->
            ModuleDtcUi(
                code = d.code,
                statusMask = d.statusMask.toInt() and 0xFF,
                active = d.active,
                pending = d.pending,
            )
        },
    )

    private fun TripConfigUi.toFfi(): FfiTripConfig = FfiTripConfig(
        fuelType = when (fuelType) {
            FuelTypeUi.GASOLINE -> FfiFuelType.GASOLINE
            FuelTypeUi.DIESEL -> FfiFuelType.DIESEL
            FuelTypeUi.E85 -> FfiFuelType.E85
        },
        fuelPricePerLiter = fuelPricePerLiter,
        engineDisplacementL = engineDisplacementL,
        volumetricEfficiency = volumetricEfficiency,
    )

    private fun FfiTripSnapshot.toUi(): TripSnapshotUi = TripSnapshotUi(
        active = active,
        distanceKm = distanceKm,
        durationSec = durationSec,
        fuelUsedL = fuelUsedL,
        instantLPerHour = instantLPerHour,
        instantLPer100Km = instantLPer100km,
        avgLPer100Km = avgLPer100km,
        avgMpgUs = avgMpgUs,
        avgSpeedKmh = avgSpeedKmh,
        tripCost = tripCost,
        usedMafFallback = usedMafFallback,
    )

    private fun FfiLinkTuningStats.toUi(): LinkTuningUi = LinkTuningUi(
        sampleCount = sampleCount.toInt(),
        avgRttMs = avgRttMs,
        maxRttMs = maxRttMs?.toLong(),
        fastIntervalMs = fastIntervalMs.toLong(),
        mediumIntervalMs = mediumIntervalMs.toLong(),
        slowIntervalMs = slowIntervalMs.toLong(),
        recommendedBatchSize = recommendedBatchSize.toInt(),
        isStnAdapter = isStnAdapter,
        stnStpxEnabled = stnStpxEnabled,
    )

    private fun recomputeSensorWarnings() {
        _sensors.value = _sensors.value.map { s ->
            s.copy(isWarning = isValueWarning(s.pid, s.value))
        }
    }

    private fun isValueWarning(pid: Int, value: Double): Boolean {
        val threshold = _alertThresholds.value[pid] ?: return false
        val belowMin = threshold.min?.let { value < it } ?: false
        val aboveMax = threshold.max?.let { value > it } ?: false
        return belowMin || aboveMax
    }

    private fun defaultAlertThresholds(): Map<Int, AlertThresholdUi> = mapOf(
        0x0C to AlertThresholdUi(min = null, max = 5500.0),
        0x0D to AlertThresholdUi(min = null, max = 140.0),
        0x05 to AlertThresholdUi(min = null, max = 105.0),
        0x42 to AlertThresholdUi(min = 12.2, max = 14.9),
        0x06 to AlertThresholdUi(min = -12.0, max = 12.0),
        0x10 to AlertThresholdUi(min = null, max = 160.0),
    )

    private fun initialSensors(): List<LiveSensorUi> = listOf(
        LiveSensorUi(0x0C, "RPM", "Engine RPM", 0.0, "RPM"),
        LiveSensorUi(0x0D, "VSS", "Vehicle Speed", 0.0, "km/h"),
        LiveSensorUi(0x05, "ECT", "Engine Coolant Temperature", 0.0, "°C"),
        LiveSensorUi(0x42, "VOLT", "Control Module Voltage", 0.0, "V"),
        LiveSensorUi(0x06, "STFT1", "Short Term Fuel Trim (Bank 1)", 0.0, "%"),
        LiveSensorUi(0x10, "MAF", "Mass Air Flow Rate", 0.0, "g/s"),
    )

    companion object {
        private const val POLL_TICK_MS = 100L
        private const val MAX_CHART_POINTS = 60
        private const val MAX_RECORDED_ROWS = 5000
        private const val RECONNECT_FAILURE_THRESHOLD = 3
        private const val RECONNECT_MAX_ATTEMPTS = 6
        private const val RECONNECT_BASE_DELAY_MS = 1_000L
        private const val RECONNECT_MAX_DELAY_MS = 30_000L
        private const val WEBHOOK_MIN_INTERVAL_MS = 5_000L
        private const val DEFAULT_BARO_KPA = 101.325
        private const val GAS_STOICH_AFR = 14.7
        private val OBD_KEYWORDS = listOf(
            "OBD", "ELM", "VLINK", "VEEPEAK", "KONNWEI", "CARISTA", "OBDLINK", "BFIX", "VGATE",
        )
    }
}
