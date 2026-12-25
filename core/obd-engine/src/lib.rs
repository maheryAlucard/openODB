//! Transport abstraction, adaptive priority scheduler, reconnect backoff, signal filtering,
//! performance timers, virtual dyno, CSV replay transport, and fixed-capacity ring buffers with LTTB downsampling.

pub mod export;
pub mod flash_safety;
pub mod flasher;
pub mod module_scan;
pub mod performance;
pub mod reconnect;
pub mod replay;
pub mod ring_buffer;
pub mod scheduler;
pub mod signal;
pub mod transport;
pub mod trip;

pub use export::{export_tuner_csv, tuner_csv_header_for_pid};
pub use flash_safety::{
    evaluate_flash_preflight, FlashPreflightInput, FlashPreflightReport, PreflightCheckItem,
    MAX_FLASH_LATENCY_MS, MAX_FLASH_RPM, MAX_FLASH_SPEED_KMH, MIN_FLASH_VOLTAGE_V,
};
pub use flasher::{
    crc32_ieee, DemoOpenEcuProfile, EcuTargetProfile, FlashAuditEntry, FlashError, FlashOutcome,
    FlashRegion, FlashStage, FlashTransferEngine, StockRomBackup, DEMO_ERASE_ROUTINE_ID,
    DEMO_FLASH_SIZE_BYTES, DEMO_FLASH_START_ADDR,
};
pub use module_scan::{
    scan_all_modules, ModuleDtcEntry, ModuleScanResult, ModuleTarget, COMMON_CAN_MODULES,
};
pub use performance::{
    all_tuner_profiles, apply_tuner_profile, tuner_profile, AccelMetric, AccelRunResult, DynoPoint,
    DynoPullSummary, PerformanceTracker, TunerLogProfile, TunerProfileId, VehicleDynamics,
    VirtualDyno,
};
pub use reconnect::{ReconnectPolicy, ReconnectState, ReconnectStateMachine};
pub use replay::ReplayTransport;
pub use ring_buffer::{downsample_lttb, RingStats, Sample, TelemetryRingBuffer};
pub use scheduler::{AdaptiveScheduler, AdaptiveTuningSnapshot, LatencyStats, PollPriority};
pub use signal::{SignalFilter, SignalFilterConfig, SignalUpdate};
pub use transport::{Transport, TransportError};
pub use trip::{
    export_trips_csv, CompletedTripRecord, FuelType, TripComputer, TripConfig, TripSampleInput,
    TripSnapshot,
};
