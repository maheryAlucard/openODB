package com.openobd.app.model

enum class ConnectionStatus {
    DISCONNECTED,
    CONNECTING,
    RECONNECTING,
    CONNECTED_SIMULATOR,
    CONNECTED_ADAPTER,
    ERROR,
}

enum class SearchCategory(val label: String) {
    ALL("All"),
    SENSOR("Sensors"),
    FAULT("Faults"),
    SYMPTOM("Symptoms"),
    CHECK("Checks"),
}

data class LiveSensorUi(
    val pid: Int,
    val shortName: String,
    val plainName: String,
    val value: Double,
    val unit: String,
    val history: List<Float> = emptyList(),
    val isWarning: Boolean = false,
)

data class AlertThresholdUi(
    val min: Double? = null,
    val max: Double? = null,
)

enum class DtcGroup(val label: String) {
    ACTIVE("Active"),
    PENDING("Pending"),
    PERMANENT("Permanent"),
}

data class DtcUi(
    val code: String,
    val group: DtcGroup,
    val title: String,
    val explanation: String,
    val likelyCauses: List<String>,
    val relatedPids: List<Int>,
    val isCritical: Boolean,
)

data class SmartFinderResult(
    val id: String,
    val category: SearchCategory,
    val title: String,
    val subtitle: String,
    val matchReason: String,
    val relatedPids: List<Int> = emptyList(),
)

data class GuidedCheckUi(
    val id: String,
    val title: String,
    val summary: String,
    val steps: List<String>,
    val relatedPids: List<Int>,
)

data class FreezeFrameUi(
    val dtcCode: String,
    val coolantTempC: Double?,
    val rpm: Double?,
    val speedKmh: Double?,
)

data class Mode06TestUi(
    val mid: Int,
    val tid: Int,
    val monitorName: String,
    val testName: String,
    val value: Int,
    val min: Int,
    val max: Int,
    val passed: Boolean,
)

data class VehicleProfileUi(
    val vin: String,
    val label: String,
    val adapterName: String,
    val lastConnected: String,
)

data class ReadinessUi(
    val milOn: Boolean,
    val dtcCount: Int,
    val readyCount: Int,
    val supportedCount: Int,
)

enum class SimScenarioUi(val label: String) {
    MISFIRE("Misfire"),
    OVERHEATING("Overheating"),
    WEAK_BATTERY("Weak Battery"),
    LEAN_TRIM("Lean Trim"),
    HEALTHY("Healthy"),
    WOT_PULL("WOT Pull"),
    STAGE1_BOOST("Stage 1 Boost"),
}

data class PairedDeviceUi(
    val name: String,
    val address: String,
    val isLikelyObd: Boolean,
)

data class RecordedRow(
    val timestampMs: Long,
    val values: Map<String, Double>,
)

data class RecordingStateUi(
    val isRecording: Boolean = false,
    val sampleCount: Int = 0,
    val startedAtMs: Long? = null,
)

data class SavedSessionUi(
    val id: Long,
    val vin: String,
    val adapterName: String,
    val startedAtMs: Long,
    val endedAtMs: Long?,
    val sampleCount: Int,
)

data class DtcHistoryItemUi(
    val id: Long,
    val vin: String,
    val code: String,
    val status: String,
    val title: String,
    val seenAtMs: Long,
)

data class GpsFixUi(
    val latitude: Double,
    val longitude: Double,
    val altitudeM: Double,
    val speedKmh: Double,
    val accuracyM: Float,
    val timestampMs: Long,
)

data class WebhookConfigUi(
    val enabled: Boolean = false,
    val url: String = "",
    val bearerToken: String = "",
    val lastStatus: String? = null,
)

data class VehicleDynamicsUi(
    val curbWeightKg: Double = 1500.0,
    val dragCoefficient: Double = 0.30,
    val frontalAreaM2: Double = 2.20,
    val rollingResistance: Double = 0.015,
    val drivetrainLossPct: Double = 15.0,
    val airDensityKgM3: Double = 1.225,
    val wotThrottleThresholdPct: Double = 75.0,
)

data class AccelRunUi(
    val metricLabel: String,
    val elapsedSec: Double,
    val endSpeedKmh: Double,
    val isDistanceRun: Boolean,
)

data class DynoPointUi(
    val rpm: Float,
    val wheelHp: Float,
    val crankHp: Float,
    val wheelTorqueNm: Float,
    val crankTorqueNm: Float,
)

data class DynoPullUi(
    val peakWheelHp: Double,
    val peakWheelHpRpm: Double,
    val peakCrankHp: Double,
    val peakWheelTorqueNm: Double,
    val peakTorqueRpm: Double,
    val peakCrankTorqueNm: Double,
    val points: List<DynoPointUi>,
)

data class TunerProfileUi(
    val id: String,
    val name: String,
    val description: String,
    val pidCount: Int,
)

data class TunerLiveStripUi(
    val rpm: Double? = null,
    val speedKmh: Double? = null,
    val boostKpa: Double? = null,
    val afr: Double? = null,
    val timingDeg: Double? = null,
    val throttlePct: Double? = null,
    val stftPct: Double? = null,
    val ltftPct: Double? = null,
)

data class EcuIdentityUi(
    val vin: String? = null,
    val hardwareNumber: String? = null,
    val softwareNumber: String? = null,
    val appSoftwareId: String? = null,
    val calibrationId: String? = null,
    val bootSoftwareId: String? = null,
    val flashCounter: Int? = null,
)

data class ServiceRoutineUi(
    val id: String,
    val title: String,
    val description: String,
    val routineIdHex: String,
)

data class ServiceRoutineOutcomeUi(
    val routineName: String,
    val routineIdHex: String,
    val succeeded: Boolean,
    val message: String,
)

data class PreflightCheckUi(
    val id: String,
    val label: String,
    val passed: Boolean,
    val detail: String,
)

data class FlashPreflightUi(
    val canProceed: Boolean,
    val checks: List<PreflightCheckUi>,
    val blockingReasons: List<String>,
)

data class FlashAuditUi(
    val stage: String,
    val message: String,
)

data class StockBackupUi(
    val profileId: String,
    val startAddressHex: String,
    val sizeBytes: Int,
    val checksumHex: String,
    val data: ByteArray,
    val auditLog: List<FlashAuditUi>,
)

data class ImageValidationUi(
    val valid: Boolean,
    val expectedSize: Int,
    val checksumHex: String,
    val detail: String,
)

data class FlashOutcomeUi(
    val profileId: String,
    val bytesWritten: Int,
    val blocksTransferred: Int,
    val checksumHex: String,
    val auditLog: List<FlashAuditUi>,
)

data class OemPidReadingUi(
    val oemName: String,
    val didHex: String,
    val shortName: String,
    val plainName: String,
    val value: Double,
    val unit: String,
    val ecuHeader: String,
    val isWarning: Boolean,
)

data class ModuleDtcUi(
    val code: String,
    val statusMask: Int,
    val active: Boolean,
    val pending: Boolean,
)

data class ModuleScanResultUi(
    val txHeaderHex: String,
    val rxHeaderHex: String,
    val shortName: String,
    val name: String,
    val responding: Boolean,
    val dtcs: List<ModuleDtcUi>,
)

enum class FuelTypeUi(val label: String) {
    GASOLINE("Gasoline"),
    DIESEL("Diesel"),
    E85("E85"),
}

data class TripConfigUi(
    val fuelType: FuelTypeUi = FuelTypeUi.GASOLINE,
    val fuelPricePerLiter: Double = 1.75,
    val engineDisplacementL: Double = 2.0,
    val volumetricEfficiency: Double = 0.85,
)

data class TripSnapshotUi(
    val active: Boolean = false,
    val distanceKm: Double = 0.0,
    val durationSec: Double = 0.0,
    val fuelUsedL: Double = 0.0,
    val instantLPerHour: Double = 0.0,
    val instantLPer100Km: Double? = null,
    val avgLPer100Km: Double? = null,
    val avgMpgUs: Double? = null,
    val avgSpeedKmh: Double = 0.0,
    val tripCost: Double = 0.0,
    val usedMafFallback: Boolean = false,
)

data class SavedTripUi(
    val id: Long,
    val vin: String,
    val startedAtMs: Long,
    val endedAtMs: Long,
    val distanceKm: Double,
    val durationSec: Double,
    val fuelUsedL: Double,
    val avgLPer100Km: Double?,
    val avgMpgUs: Double?,
    val tripCost: Double,
)

data class LinkTuningUi(
    val sampleCount: Int = 0,
    val avgRttMs: Double? = null,
    val maxRttMs: Long? = null,
    val fastIntervalMs: Long = 50,
    val mediumIntervalMs: Long = 250,
    val slowIntervalMs: Long = 2000,
    val recommendedBatchSize: Int = 6,
    val isStnAdapter: Boolean = false,
    val stnStpxEnabled: Boolean = false,
)
