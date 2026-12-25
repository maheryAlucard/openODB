package com.openobd.app.core

import android.content.Context
import android.os.SystemClock
import com.openobd.app.core.transport.BluetoothClassicTransport
import com.openobd.app.core.transport.ObdTransport
import com.openobd.app.core.transport.WifiTcpTransport
import com.openobd.app.model.ConnectionStatus
import com.openobd.app.model.DtcGroup
import com.openobd.app.model.DtcUi
import com.openobd.app.model.FreezeFrameUi
import com.openobd.app.model.GuidedCheckUi
import com.openobd.app.model.LiveSensorUi
import com.openobd.app.model.ReadinessUi
import com.openobd.app.model.SearchCategory
import com.openobd.app.model.SimScenarioUi
import com.openobd.app.model.SmartFinderResult
import com.openobd.app.model.VehicleProfileUi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import uniffi.obd_ffi.FfiDtcReport
import uniffi.obd_ffi.FfiDtcSeverity
import uniffi.obd_ffi.FfiDtcStatus
import uniffi.obd_ffi.FfiException
import uniffi.obd_ffi.FfiFreezeFrame
import uniffi.obd_ffi.FfiPollPriority
import uniffi.obd_ffi.FfiReadinessStatus
import uniffi.obd_ffi.FfiSearchKind
import uniffi.obd_ffi.FfiSimScenario
import uniffi.obd_ffi.FfiTransport
import uniffi.obd_ffi.ObdEngineHandle

/**
 * Facade bridging Jetpack Compose UI to the native Rust `obd-ffi` core via UniFFI.
 */
class ObdCoreBridge {
    private val engine: ObdEngineHandle = ObdEngineHandle()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var pollJob: Job? = null
    private var activeExternalTransport: ObdTransport? = null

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

    private val _dtcs = MutableStateFlow<List<DtcUi>>(emptyList())
    val dtcs: StateFlow<List<DtcUi>> = _dtcs.asStateFlow()

    private val _freezeFrame = MutableStateFlow<FreezeFrameUi?>(null)
    val freezeFrame: StateFlow<FreezeFrameUi?> = _freezeFrame.asStateFlow()

    private val _readiness = MutableStateFlow<ReadinessUi?>(null)
    val readiness: StateFlow<ReadinessUi?> = _readiness.asStateFlow()

    private val _supportedPidCount = MutableStateFlow(0)
    val supportedPidCount: StateFlow<Int> = _supportedPidCount.asStateFlow()

    private val _activeScenario = MutableStateFlow(SimScenarioUi.MISFIRE)
    val activeScenario: StateFlow<SimScenarioUi> = _activeScenario.asStateFlow()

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

    val savedVehicles: List<VehicleProfileUi> = listOf(
        VehicleProfileUi(
            vin = "1HGCM82633A004352",
            label = "Daily Driver (Demo)",
            adapterName = "Virtual ECU Simulator (Rust)",
            lastConnected = "Ready offline",
        ),
    )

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
            _connectionStatus.value == ConnectionStatus.CONNECTING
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
        connectExternalTransport(WifiTcpTransport(host = host.trim(), port = port))
    }

    fun connectBluetooth(context: Context, address: String) {
        connectExternalTransport(BluetoothClassicTransport(context.applicationContext, address))
    }

    private fun connectExternalTransport(transport: ObdTransport) {
        pollJob?.cancel()
        pollJob = null
        _lastError.value = null
        _connectionStatus.value = ConnectionStatus.CONNECTING
        _activeTransportName.value = transport.name

        scope.launch {
            runCatching {
                activeExternalTransport?.disconnect()
                transport.connect().getOrThrow()
                activeExternalTransport = transport

                val detectedVin = engine.connectExternal(FfiTransportAdapter(transport))
                finishConnectedSetup(detectedVin, ConnectionStatus.CONNECTED_ADAPTER, transport.name)
            }.onFailure { err ->
                runCatching { transport.disconnect() }
                activeExternalTransport = null
                _lastError.value = err.message ?: "Unable to connect to adapter"
                _activeTransportName.value = "Connection failed"
                _connectionStatus.value = ConnectionStatus.ERROR
            }
        }
    }

    private fun connectScenario(scenario: SimScenarioUi) {
        pollJob?.cancel()
        pollJob = null
        _lastError.value = null
        _connectionStatus.value = ConnectionStatus.CONNECTING
        _activeTransportName.value = "Virtual ECU"

        scope.launch {
            runCatching {
                activeExternalTransport?.disconnect()
                activeExternalTransport = null

                val detectedVin = engine.connectSimulatorScenario(scenario.toFfi())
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

        val discoveredCount = runCatching { engine.discoverSupportedPids().size }.getOrDefault(0)
        _supportedPidCount.value = discoveredCount
        _readiness.value = runCatching { engine.readReadiness().toUi() }.getOrNull()

        trackedSubscriptions.forEach { (pid, priority) ->
            engine.subscribePid(pid.toUByte(), priority)
        }

        _dtcs.value = runCatching { engine.scanDtcs().map { it.toUi() } }.getOrDefault(emptyList())
        _freezeFrame.value = runCatching { engine.readFreezeFrame()?.toUi() }.getOrNull()
        _connectionStatus.value = targetStatus
        startPollingLoop()
    }

    private fun startPollingLoop() {
        pollJob?.cancel()
        pollJob = scope.launch {
            while (
                isActive && (
                    _connectionStatus.value == ConnectionStatus.CONNECTED_SIMULATOR ||
                        _connectionStatus.value == ConnectionStatus.CONNECTED_ADAPTER
                    )
            ) {
                val nowMs = SystemClock.elapsedRealtime().toULong()
                runCatching {
                    val readings = engine.pollOnce(nowMs)
                    if (readings.isNotEmpty()) {
                        val readingByPid = readings.associateBy { it.pid.toInt() and 0xFF }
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
                    }
                }
                delay(POLL_TICK_MS)
            }
        }
    }

    fun disconnect() {
        pollJob?.cancel()
        pollJob = null
        scope.launch {
            engine.disconnect()
            activeExternalTransport?.disconnect()
            activeExternalTransport = null
            _readiness.value = null
            _freezeFrame.value = null
            _supportedPidCount.value = 0
            _activeTransportName.value = "Not connected"
            _connectionStatus.value = ConnectionStatus.DISCONNECTED
        }
    }

    fun clearActiveAndPendingDtcs() {
        scope.launch {
            runCatching {
                engine.clearDtcs()
                _dtcs.value = engine.scanDtcs().map { it.toUi() }
                _readiness.value = runCatching { engine.readReadiness().toUi() }.getOrNull()
                _freezeFrame.value = runCatching { engine.readFreezeFrame()?.toUi() }.getOrNull()
            }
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
        engine.disconnect()
        runBlocking { activeExternalTransport?.disconnect() }
        activeExternalTransport = null
        scope.cancel()
    }

    private class FfiTransportAdapter(
        private val transport: ObdTransport,
    ) : FfiTransport {
        override fun sendCommand(cmd: String): String = runBlocking {
            transport.sendCommand(cmd).getOrElse { err ->
                throw FfiException.Message(err.message ?: "Transport command failed")
            }
        }
    }

    private fun SimScenarioUi.toFfi(): FfiSimScenario = when (this) {
        SimScenarioUi.HEALTHY -> FfiSimScenario.HEALTHY_CRUISE
        SimScenarioUi.OVERHEATING -> FfiSimScenario.OVERHEATING
        SimScenarioUi.MISFIRE -> FfiSimScenario.CYLINDER1_MISFIRE
        SimScenarioUi.WEAK_BATTERY -> FfiSimScenario.WEAK_ALTERNATOR
        SimScenarioUi.LEAN_TRIM -> FfiSimScenario.LEAN_FUEL_TRIM
    }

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

    private fun isValueWarning(pid: Int, value: Double): Boolean = when (pid) {
        0x05 -> value >= 105.0
        0x42 -> value < 12.2 || value > 14.9
        0x06 -> value >= 12.0 || value <= -12.0
        else -> false
    }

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
    }
}
