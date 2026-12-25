//! High-level facade coordinating ELM327, adaptive scheduler, Smart Finder, and ring buffers.
//!
//! Exported cleanly to Android (Kotlin) and iOS (Swift) via UniFFI.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use obd_catalog::{
    all_guided_checks, decode_oem_pid_value, describe_dtc_fallback, find_dtc,
    find_generic_dtc_title, find_oem_dtc, find_pid, localize_dtc_summary, localize_pid_name,
    oem_from_vin, oem_pid_pack_for_group, oem_pid_pack_for_vin, DtcSeverity, Locale, OemGroup,
};
use obd_elm327::{
    qualify_adapter_for_flashing, Elm327Driver, ElmError, ElmState, TransportMedium,
    MAX_MODE01_BATCH_SIZE, ST_IDENTIFY,
};
use obd_engine::{
    all_tuner_profiles, apply_tuner_profile, crc32_ieee, evaluate_flash_preflight,
    export_tuner_csv, scan_all_modules, AccelMetric, AccelRunResult, AdaptiveScheduler,
    DemoOpenEcuProfile, DynoPoint, DynoPullSummary, EcuTargetProfile, FlashOutcome,
    FlashPreflightInput, FlashPreflightReport, FlashStage, FlashTransferEngine, FuelType,
    ModuleScanResult, PerformanceTracker, PollPriority, Sample, StockRomBackup,
    TelemetryRingBuffer, Transport, TransportError, TripComputer, TripConfig, TripSampleInput,
    TripSnapshot, TunerLogProfile, TunerProfileId, VehicleDynamics, VirtualDyno,
    COMMON_CAN_MODULES,
};
use obd_protocol::{
    decode_dtcs, decode_mode01_stream, decode_mode02_pid, decode_mode06_results,
    decode_read_did_response, decode_readiness_status, decode_routine_control_response,
    decode_session_control_response, decode_supported_pids, decode_vin, encode_read_did,
    encode_routine_control, encode_session_control, extract_iso_tp_payload, format_frame_hex,
    uds_did, DtcStatus, PidValue, ReadinessStatus, RoutineControlType, UdsSession,
};
use obd_search::{SearchHit, SearchKind, SmartFinder};
use obd_sim::{SimScenario, VirtualEcuTransport};

uniffi::setup_scaffolding!();

const DEFAULT_RING_CAPACITY: usize = 600;

#[derive(Debug, Clone)]
pub struct LiveReading {
    pub pid: u8,
    pub short_name: String,
    pub plain_name: String,
    pub value: f64,
    pub unit: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub struct DtcReport {
    pub code: String,
    pub status: DtcStatus,
    pub title: String,
    pub plain_explanation: String,
    pub likely_causes: Vec<String>,
    pub severity: DtcSeverity,
    pub related_pids: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreezeFrameSnapshot {
    pub dtc_code: String,
    pub coolant_temp_c: Option<f64>,
    pub rpm: Option<f64>,
    pub speed_kmh: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode06TestReport {
    pub mid: u8,
    pub tid: u8,
    pub monitor_name: String,
    pub test_name: String,
    pub value: u16,
    pub min: u16,
    pub max: u16,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EcuIdentity {
    pub vin: Option<String>,
    pub hardware_number: Option<String>,
    pub software_number: Option<String>,
    pub app_software_id: Option<String>,
    pub calibration_id: Option<String>,
    pub boot_software_id: Option<String>,
    pub flash_counter: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceRoutineKind {
    ThrottleBodyAdaptation,
    ServiceIntervalReset,
    BatteryRegistration,
}

impl ServiceRoutineKind {
    pub fn routine_id(self) -> u16 {
        match self {
            ServiceRoutineKind::ThrottleBodyAdaptation => 0x0201,
            ServiceRoutineKind::ServiceIntervalReset => 0x0202,
            ServiceRoutineKind::BatteryRegistration => 0x0203,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            ServiceRoutineKind::ThrottleBodyAdaptation => "Throttle Body Adaptation",
            ServiceRoutineKind::ServiceIntervalReset => "Service Interval Reset",
            ServiceRoutineKind::BatteryRegistration => "BMS Battery Registration",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServiceRoutineOutcome {
    pub routine_name: String,
    pub routine_id: u16,
    pub succeeded: bool,
    pub message: String,
    pub voltage_v: f64,
    pub rpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OemPidReading {
    pub oem_name: String,
    pub did: u16,
    pub short_name: String,
    pub plain_name: String,
    pub value: f64,
    pub unit: String,
    pub ecu_header: String,
    pub is_warning: bool,
}

pub struct OpenObdCore {
    driver: Elm327Driver,
    scheduler: AdaptiveScheduler,
    finder: SmartFinder,
    history: HashMap<u8, TelemetryRingBuffer>,
    performance: PerformanceTracker,
    dyno: VirtualDyno,
    trip: TripComputer,
    adapter_banner: String,
    last_vin: String,
    last_oem_group: Option<OemGroup>,
    latency_tuned: bool,
    locale: Locale,
    last_stock_backup: Option<StockRomBackup>,
    transport: Option<Box<dyn Transport>>,
    ring_capacity: usize,
}

impl Default for OpenObdCore {
    fn default() -> Self {
        Self::new()
    }
}

impl OpenObdCore {
    pub fn new() -> Self {
        Self {
            driver: Elm327Driver::new(),
            scheduler: AdaptiveScheduler::new(),
            finder: SmartFinder::new(),
            history: HashMap::new(),
            performance: PerformanceTracker::new(),
            dyno: VirtualDyno::new(VehicleDynamics::default()),
            trip: TripComputer::default(),
            adapter_banner: String::new(),
            last_vin: String::new(),
            last_oem_group: None,
            latency_tuned: false,
            locale: Locale::En,
            last_stock_backup: None,
            transport: None,
            ring_capacity: DEFAULT_RING_CAPACITY,
        }
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
    }

    /// Connects to the built-in virtual ECU and runs the standard ELM327 init sequence.
    pub fn connect_simulator(&mut self) -> Result<String, String> {
        self.connect_simulator_scenario(SimScenario::Cylinder1Misfire)
    }

    /// Connects to the built-in virtual ECU configured with a specific diagnostic scenario.
    pub fn connect_simulator_scenario(&mut self, scenario: SimScenario) -> Result<String, String> {
        self.connect_transport(Box::new(VirtualEcuTransport::with_scenario(scenario)))
    }

    /// Connects any transport implementation and initializes the adapter.
    pub fn connect_transport(&mut self, transport: Box<dyn Transport>) -> Result<String, String> {
        self.transport = Some(transport);
        self.driver.set_state(ElmState::Initializing);
        let t = self
            .transport
            .as_mut()
            .ok_or_else(|| "transport missing".to_string())?;

        self.adapter_banner.clear();
        self.latency_tuned = false;
        for cmd in self.driver.init_sequence() {
            let resp = t.send_command(cmd).map_err(|e| {
                self.driver.set_state(ElmState::Error);
                e.to_string()
            })?;
            if *cmd == "ATZ" {
                self.adapter_banner = resp.replace('>', "").trim().to_string();
            }
            self.driver.detect_stn_from_response(&resp);
        }
        // Best-effort STN identification if ATZ banner didn't already indicate one.
        if !self.driver.capabilities().is_stn_adapter {
            if let Ok(sti_resp) = t.send_command(ST_IDENTIFY) {
                self.driver.detect_stn_from_response(&sti_resp);
            }
        }
        if self.driver.capabilities().is_stn_adapter {
            for cmd in self.driver.stn_fast_init_sequence() {
                let _ = t.send_command(cmd);
            }
        }
        self.driver.set_state(ElmState::Ready);

        // Best-effort VIN read for automatic vehicle profile matching & OEM DTC/PID packs.
        let vin = self.read_vin().unwrap_or_else(|_| "UNKNOWN".to_string());
        self.last_oem_group = oem_from_vin(&vin);
        self.last_vin = vin.clone();
        Ok(vin)
    }

    pub fn disconnect(&mut self) {
        self.transport = None;
        self.adapter_banner.clear();
        self.last_oem_group = None;
        self.latency_tuned = false;
        self.last_stock_backup = None;
        self.driver.set_state(ElmState::Disconnected);
    }

    pub fn validate_calibration_image(&self, image: &[u8]) -> (bool, usize, u32, String) {
        let profile = DemoOpenEcuProfile;
        let expected = profile.calibration_region().size_bytes as usize;
        if image.len() != expected {
            return (
                false,
                expected,
                crc32_ieee(image),
                format!(
                    "Invalid size: got {} bytes, expected {expected} bytes.",
                    image.len()
                ),
            );
        }
        let checksum_ok = profile.verify_checksum(image);
        let crc = crc32_ieee(image);
        let detail = if checksum_ok {
            format!("Valid {expected}-byte calibration image (CRC32 0x{crc:08X}).")
        } else {
            format!("Checksum mismatch on {expected}-byte image (expected valid trailing CRC-32).")
        };
        (checksum_ok, expected, crc, detail)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn backup_stock_rom(
        &mut self,
        medium: TransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<StockRomBackup, String> {
        let preflight = self.evaluate_flash_preflight(
            medium,
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        );
        let transport = self
            .transport
            .as_deref_mut()
            .ok_or_else(|| "not connected".to_string())?;
        let backup =
            FlashTransferEngine::backup_stock_rom(transport, &DemoOpenEcuProfile, &preflight)
                .map_err(|e| e.to_string())?;
        self.last_stock_backup = Some(backup.clone());
        Ok(backup)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn flash_calibration_image(
        &mut self,
        image: &[u8],
        medium: TransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<FlashOutcome, String> {
        let preflight = self.evaluate_flash_preflight(
            medium,
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        );
        let backup_clone = self.last_stock_backup.clone();
        let transport = self
            .transport
            .as_deref_mut()
            .ok_or_else(|| "not connected".to_string())?;
        FlashTransferEngine::flash_calibration(
            transport,
            &DemoOpenEcuProfile,
            &preflight,
            backup_clone.as_ref(),
            image,
        )
        .map_err(|e| e.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore_stock_backup(
        &mut self,
        medium: TransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<FlashOutcome, String> {
        let backup = self
            .last_stock_backup
            .clone()
            .ok_or_else(|| "No stock ROM backup available to restore.".to_string())?;
        self.flash_calibration_image(
            &backup.data,
            medium,
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_flash_preflight(
        &self,
        medium: TransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> FlashPreflightReport {
        let qual =
            qualify_adapter_for_flashing(&self.adapter_banner, medium, self.driver.capabilities());
        evaluate_flash_preflight(&FlashPreflightInput {
            adapter_qualified: qual.qualified_for_flashing,
            adapter_reason: qual.reason,
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        })
    }

    pub fn state(&self) -> ElmState {
        self.driver.state()
    }

    /// Searches PIDs, DTCs, symptoms, and guided checks in a single ranked list.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        self.finder.search(query, limit)
    }

    pub fn subscribe_pid(&mut self, pid: u8, priority: PollPriority) {
        self.scheduler.subscribe(pid, priority);
        self.history
            .entry(pid)
            .or_insert_with(|| TelemetryRingBuffer::new(self.ring_capacity));
    }

    pub fn unsubscribe_pid(&mut self, pid: u8) {
        self.scheduler.unsubscribe(pid);
    }

    pub fn apply_tuner_profile(&mut self, profile: TunerProfileId) -> TunerLogProfile {
        let applied = apply_tuner_profile(&mut self.scheduler, profile);
        for &(pid, _) in applied.pids {
            self.history
                .entry(pid)
                .or_insert_with(|| TelemetryRingBuffer::new(self.ring_capacity));
        }
        applied
    }

    pub fn update_performance(&mut self, timestamp_ms: u64, speed_kmh: f64) -> Vec<AccelRunResult> {
        self.performance.update(timestamp_ms, speed_kmh)
    }

    pub fn best_performance_runs(&self) -> Vec<AccelRunResult> {
        self.performance.best_results()
    }

    pub fn reset_performance(&mut self) {
        self.performance.clear_all();
    }

    pub fn configure_virtual_dyno(&mut self, dynamics: VehicleDynamics) {
        self.dyno.set_dynamics(dynamics);
    }

    pub fn update_virtual_dyno(
        &mut self,
        timestamp_ms: u64,
        speed_kmh: f64,
        rpm: f64,
        throttle_pct: f64,
    ) -> Option<DynoPullSummary> {
        self.dyno.update(timestamp_ms, speed_kmh, rpm, throttle_pct)
    }

    pub fn finish_virtual_dyno_pull(&mut self) -> Option<DynoPullSummary> {
        self.dyno.finish_pull()
    }

    pub fn last_virtual_dyno_pull(&self) -> Option<DynoPullSummary> {
        self.dyno.last_pull().cloned()
    }

    /// Polls one prioritized batch of due Mode 01 PIDs and appends readings to ring buffers.
    ///
    /// Automatically disables batching and retries PIDs individually if a clone ELM327 adapter
    /// rejects a multi-PID CAN request, and adapts timing/batch size from rolling RTT stats.
    pub fn poll_once(&mut self, now_ms: u64) -> Result<Vec<LiveReading>, String> {
        let cap = self.scheduler.recommended_batch_size(MAX_MODE01_BATCH_SIZE);
        let batch = self.scheduler.next_due_batch(now_ms, cap);
        if batch.is_empty() {
            return Ok(Vec::new());
        }

        let use_batch = batch.len() > 1 && self.driver.capabilities().supports_batching;
        if use_batch {
            match self.poll_pids(&batch, now_ms) {
                Ok(readings) => {
                    self.scheduler.mark_polled(&batch, now_ms);
                    self.maybe_apply_latency_tuning();
                    return Ok(readings);
                }
                Err(ElmError::NoData) | Err(ElmError::InvalidResponse(_)) => {
                    // Cheap clone ELM327 adapters often reject batched Mode 01 queries.
                    self.driver.disable_batching();
                }
                Err(e) => return Err(e.to_string()),
            }
        }

        let mut readings = Vec::new();
        for &pid in &batch {
            if let Ok(mut single) = self.poll_pids(&[pid], now_ms) {
                readings.append(&mut single);
            }
        }
        self.scheduler.mark_polled(&batch, now_ms);
        self.maybe_apply_latency_tuning();
        Ok(readings)
    }

    fn maybe_apply_latency_tuning(&mut self) {
        if self.latency_tuned {
            return;
        }
        let stats = self.scheduler.latency_stats();
        if stats.sample_count() < 8 {
            return;
        }
        let Some(avg_ms) = stats.avg_ms() else {
            return;
        };
        let cmds = self.driver.build_timeout_tuning_commands(avg_ms);
        if let Some(t) = self.transport.as_mut() {
            for cmd in cmds {
                let _ = t.send_command(&cmd);
            }
        }
        self.latency_tuned = true;
    }

    fn poll_pids(&mut self, pids: &[u8], now_ms: u64) -> Result<Vec<LiveReading>, ElmError> {
        let used_stpx = self.driver.capabilities().is_stn_adapter
            && self.driver.capabilities().stn_stpx_enabled;
        let cmd = self.driver.build_fast_pid_request(pids);
        let started = std::time::Instant::now();
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| ElmError::InvalidResponse("not connected".to_string()))?
            .send_command(&cmd)
            .map_err(|e| ElmError::InvalidResponse(e.to_string()))?;
        let rtt_ms = started.elapsed().as_millis() as u64;
        self.scheduler.record_poll_latency(rtt_ms);

        let lines = match self.driver.parse_response(&raw) {
            Ok(l) => l,
            Err(err) => {
                if used_stpx && matches!(err, ElmError::InvalidResponse(_)) {
                    self.driver.disable_stn_stpx();
                }
                return Err(err);
            }
        };
        let payload =
            extract_iso_tp_payload(&lines).map_err(|e| ElmError::InvalidResponse(e.to_string()))?;
        let decoded =
            decode_mode01_stream(&payload).map_err(|e| ElmError::InvalidResponse(e.to_string()))?;

        let mut readings = Vec::with_capacity(decoded.len());
        for (pid, value, unit) in decoded {
            if let PidValue::Number(num) = value {
                self.history
                    .entry(pid)
                    .or_insert_with(|| TelemetryRingBuffer::new(self.ring_capacity))
                    .push(Sample {
                        timestamp_ms: now_ms,
                        value: num,
                    });

                let (short_name, plain_name) = match find_pid(pid) {
                    Some(spec) => (
                        spec.short_name.to_string(),
                        localize_pid_name(self.locale, pid, spec.plain_name),
                    ),
                    None => (format!("01{pid:02X}"), format!("PID 0x{pid:02X}")),
                };

                readings.push(LiveReading {
                    pid,
                    short_name,
                    plain_name,
                    value: num,
                    unit: unit.to_string(),
                    timestamp_ms: now_ms,
                });
            }
        }
        Ok(readings)
    }

    pub fn get_history(&self, pid: u8) -> Vec<Sample> {
        self.history
            .get(&pid)
            .map(|rb| rb.to_vec())
            .unwrap_or_default()
    }

    pub fn export_tuner_csv(&self, pids: &[u8], include_derived: bool) -> String {
        let selected_pids: Vec<u8> = if pids.is_empty() {
            let mut keys: Vec<u8> = self.history.keys().copied().collect();
            keys.sort_unstable();
            keys
        } else {
            pids.to_vec()
        };

        let owned: Vec<(u8, Vec<Sample>)> = selected_pids
            .into_iter()
            .filter_map(|pid| self.history.get(&pid).map(|rb| (pid, rb.to_vec())))
            .collect();
        let refs: Vec<(u8, &[Sample])> = owned
            .iter()
            .map(|(pid, samples)| (*pid, samples.as_slice()))
            .collect();
        export_tuner_csv(&refs, include_derived)
    }

    pub fn read_vin(&mut self) -> Result<String, String> {
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?
            .send_command("0902")
            .map_err(|e| e.to_string())?;
        let lines = self
            .driver
            .parse_response(&raw)
            .map_err(|e| e.to_string())?;
        let payload = extract_iso_tp_payload(&lines).map_err(|e| e.to_string())?;
        decode_vin(&payload).map_err(|e| e.to_string())
    }

    /// Walks supported-PID bitmasks (`0100`, `0120`, `0140`, ...) to discover vehicle capabilities.
    pub fn discover_supported_pids(&mut self) -> Result<Vec<u8>, String> {
        let mut all = Vec::new();
        let mut base: u8 = 0x00;
        loop {
            let cmd = format!("01{base:02X}");
            let raw = self
                .transport
                .as_mut()
                .ok_or_else(|| "not connected".to_string())?
                .send_command(&cmd)
                .map_err(|e| e.to_string())?;
            let lines = match self.driver.parse_response(&raw) {
                Ok(l) => l,
                Err(_) => break,
            };
            let payload = extract_iso_tp_payload(&lines).map_err(|e| e.to_string())?;
            if payload.len() < 6 || payload[0] != 0x41 || payload[1] != base {
                break;
            }
            let chunk = decode_supported_pids(base, &payload[2..6]).map_err(|e| e.to_string())?;
            let next_base = base.saturating_add(0x20);
            let has_next = base <= 0xC0 && chunk.contains(&next_base);
            for pid in chunk {
                if !all.contains(&pid) {
                    all.push(pid);
                }
            }
            if !has_next {
                break;
            }
            base = next_base;
        }
        all.sort_unstable();
        Ok(all)
    }

    /// Queries Mode `01` PID `01` to decode MIL lamp state, stored DTC count, and monitor readiness.
    pub fn read_readiness(&mut self) -> Result<ReadinessStatus, String> {
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?
            .send_command("0101")
            .map_err(|e| e.to_string())?;
        let lines = self
            .driver
            .parse_response(&raw)
            .map_err(|e| e.to_string())?;
        let payload = extract_iso_tp_payload(&lines).map_err(|e| e.to_string())?;
        if payload.len() < 6 || payload[0] != 0x41 || payload[1] != 0x01 {
            return Err("invalid Mode 01 PID 01 readiness response".to_string());
        }
        decode_readiness_status(&payload[2..6]).map_err(|e| e.to_string())
    }

    /// Queries Mode `02` freeze-frame snapshot for frame `00` (triggering DTC, coolant, RPM, speed).
    pub fn read_freeze_frame(&mut self) -> Result<Option<FreezeFrameSnapshot>, String> {
        let dtc_val = self.query_mode02_pid(0x02)?;
        let dtc_code = match dtc_val {
            Some(PidValue::Text(code)) if code != "NONE" => code,
            _ => return Ok(None),
        };
        let coolant_temp_c = match self.query_mode02_pid(0x05)? {
            Some(PidValue::Number(v)) => Some(v),
            _ => None,
        };
        let rpm = match self.query_mode02_pid(0x0C)? {
            Some(PidValue::Number(v)) => Some(v),
            _ => None,
        };
        let speed_kmh = match self.query_mode02_pid(0x0D)? {
            Some(PidValue::Number(v)) => Some(v),
            _ => None,
        };

        Ok(Some(FreezeFrameSnapshot {
            dtc_code,
            coolant_temp_c,
            rpm,
            speed_kmh,
        }))
    }

    fn query_mode02_pid(&mut self, pid: u8) -> Result<Option<PidValue>, String> {
        let cmd = format!("02{pid:02X}00");
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?
            .send_command(&cmd)
            .map_err(|e| e.to_string())?;
        let lines = match self.driver.parse_response(&raw) {
            Ok(l) => l,
            Err(_) => return Ok(None),
        };
        let payload = extract_iso_tp_payload(&lines).map_err(|e| e.to_string())?;
        if payload.len() < 4 || payload[0] != 0x42 || payload[1] != pid {
            return Ok(None);
        }
        let (val, _) = decode_mode02_pid(pid, &payload[3..]).map_err(|e| e.to_string())?;
        Ok(Some(val))
    }

    /// Scans Mode 03 (Active), Mode 07 (Pending), and Mode 0A (Permanent) DTCs enriched with catalog metadata.
    pub fn scan_dtcs(&mut self) -> Result<Vec<DtcReport>, String> {
        let mut reports = Vec::new();
        for (mode, cmd) in [(0x03u8, "03"), (0x07u8, "07"), (0x0Au8, "0A")] {
            let raw = self
                .transport
                .as_mut()
                .ok_or_else(|| "not connected".to_string())?
                .send_command(cmd)
                .map_err(|e| e.to_string())?;
            let lines = match self.driver.parse_response(&raw) {
                Ok(l) => l,
                Err(_) => continue,
            };
            let payload = extract_iso_tp_payload(&lines).map_err(|e| e.to_string())?;
            for dtc in decode_dtcs(mode, &payload) {
                if let Some(spec) = find_dtc(&dtc.code) {
                    let (title, plain_explanation) = localize_dtc_summary(
                        self.locale,
                        &dtc.code,
                        spec.title,
                        spec.plain_explanation,
                    );
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title,
                        plain_explanation,
                        likely_causes: spec
                            .likely_causes
                            .iter()
                            .map(|s| (*s).to_string())
                            .collect(),
                        severity: spec.severity,
                        related_pids: spec.related_pids.to_vec(),
                    });
                } else if let Some(oem) = find_oem_dtc(&self.last_vin, &dtc.code) {
                    let (title, plain_explanation) =
                        localize_dtc_summary(self.locale, &dtc.code, oem.title, oem.explanation);
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title,
                        plain_explanation,
                        likely_causes: oem.likely_causes.iter().map(|s| (*s).to_string()).collect(),
                        severity: DtcSeverity::Warning,
                        related_pids: oem.related_pids.to_vec(),
                    });
                } else if let Some(generic_title) = find_generic_dtc_title(&dtc.code) {
                    let (_, fallback_explanation) = describe_dtc_fallback(&dtc.code);
                    let (title, plain_explanation) = localize_dtc_summary(
                        self.locale,
                        &dtc.code,
                        generic_title,
                        &fallback_explanation,
                    );
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title,
                        plain_explanation,
                        likely_causes: Vec::new(),
                        severity: DtcSeverity::Warning,
                        related_pids: Vec::new(),
                    });
                } else {
                    let (title, explanation) = describe_dtc_fallback(&dtc.code);
                    let (title, plain_explanation) =
                        localize_dtc_summary(self.locale, &dtc.code, &title, &explanation);
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title,
                        plain_explanation,
                        likely_causes: Vec::new(),
                        severity: DtcSeverity::Warning,
                        related_pids: Vec::new(),
                    });
                }
            }
        }
        Ok(reports)
    }

    /// Queries key CAN Mode `06` on-board monitoring MIDs (`0x01`, `0x21`, `0xA2`, `0xA3`),
    /// returning decoded pass/fail test results with human-readable names.
    pub fn read_mode06_tests(&mut self) -> Result<Vec<Mode06TestReport>, String> {
        let mids: [u8; 4] = [0x01, 0x21, 0xA2, 0xA3];
        let mut out = Vec::new();
        for mid in mids {
            let cmd = format!("06{mid:02X}");
            let raw = self
                .transport
                .as_mut()
                .ok_or_else(|| "not connected".to_string())?
                .send_command(&cmd)
                .map_err(|e| e.to_string())?;
            let lines = match self.driver.parse_response(&raw) {
                Ok(l) => l,
                Err(_) => continue,
            };
            let payload = match extract_iso_tp_payload(&lines) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let results = match decode_mode06_results(&payload) {
                Ok(r) => r,
                Err(_) => continue,
            };
            for r in results {
                let (monitor_name, test_name) = describe_mode06_test(r.mid, r.tid);
                out.push(Mode06TestReport {
                    mid: r.mid,
                    tid: r.tid,
                    monitor_name: monitor_name.to_string(),
                    test_name: test_name.to_string(),
                    value: r.value,
                    min: r.min,
                    max: r.max,
                    passed: r.passed,
                });
            }
        }
        Ok(out)
    }

    /// Sends Mode 04 to clear active and pending DTCs and reset readiness monitors.
    pub fn clear_dtcs(&mut self) -> Result<(), String> {
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?
            .send_command("04")
            .map_err(|e| e.to_string())?;
        let lines = self
            .driver
            .parse_response(&raw)
            .map_err(|e| e.to_string())?;
        if lines.iter().any(|l| l.starts_with("44")) {
            Ok(())
        } else {
            Err("ECU did not acknowledge DTC clear (expected 44)".to_string())
        }
    }

    fn send_uds(&mut self, req: &[u8]) -> Result<Vec<u8>, String> {
        let cmd = format_frame_hex(req);
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| "not connected".to_string())?
            .send_command(&cmd)
            .map_err(|e| e.to_string())?;
        let lines = self
            .driver
            .parse_response(&raw)
            .map_err(|e| e.to_string())?;
        extract_iso_tp_payload(&lines).map_err(|e| e.to_string())
    }

    fn read_uds_did_ascii(&mut self, did: u16) -> Option<String> {
        let resp = self.send_uds(&encode_read_did(did)).ok()?;
        let bytes = decode_read_did_response(did, &resp).ok()?;
        let text = String::from_utf8_lossy(&bytes)
            .trim_matches(char::from(0))
            .trim()
            .to_string();
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    }

    pub fn read_ecu_identity(&mut self) -> Result<EcuIdentity, String> {
        if self.transport.is_none() {
            return Err("not connected".to_string());
        }
        let vin = self.read_uds_did_ascii(uds_did::VIN);
        let hardware_number = self.read_uds_did_ascii(uds_did::ECU_HARDWARE_NUMBER);
        let software_number = self.read_uds_did_ascii(uds_did::ECU_SOFTWARE_NUMBER);
        let app_software_id = self.read_uds_did_ascii(uds_did::APP_SOFTWARE_ID);
        let calibration_id = self.read_uds_did_ascii(uds_did::CALIBRATION_ID);
        let boot_software_id = self.read_uds_did_ascii(uds_did::BOOT_SOFTWARE_ID);
        let flash_counter = self
            .send_uds(&encode_read_did(uds_did::FLASH_COUNTER))
            .ok()
            .and_then(|resp| decode_read_did_response(uds_did::FLASH_COUNTER, &resp).ok())
            .and_then(|bytes| match bytes.as_slice() {
                [b] => Some(*b as u32),
                [b1, b2] => Some(u16::from_be_bytes([*b1, *b2]) as u32),
                [b1, b2, b3, b4] => Some(u32::from_be_bytes([*b1, *b2, *b3, *b4])),
                _ => None,
            });

        Ok(EcuIdentity {
            vin,
            hardware_number,
            software_number,
            app_software_id,
            calibration_id,
            boot_software_id,
            flash_counter,
        })
    }

    pub fn run_service_routine(
        &mut self,
        kind: ServiceRoutineKind,
        battery_voltage_v: f64,
        engine_rpm: f64,
    ) -> Result<ServiceRoutineOutcome, String> {
        if self.transport.is_none() {
            return Err("not connected".to_string());
        }
        let routine_id = kind.routine_id();
        let routine_name = kind.display_name().to_string();

        if !battery_voltage_v.is_finite() || battery_voltage_v < 12.2 {
            let message = if !battery_voltage_v.is_finite() {
                "Aborted: no live battery voltage reading received yet.".to_string()
            } else {
                format!(
                    "Aborted: battery voltage too low ({battery_voltage_v:.1} V). Connect a maintainer (>= 12.2 V)."
                )
            };
            return Ok(ServiceRoutineOutcome {
                routine_name,
                routine_id,
                succeeded: false,
                message,
                voltage_v: battery_voltage_v,
                rpm: engine_rpm,
            });
        }
        if !engine_rpm.is_finite() || engine_rpm > 10.0 {
            let message = if !engine_rpm.is_finite() {
                "Aborted: no live engine RPM reading received yet.".to_string()
            } else {
                format!("Aborted: engine must be OFF (KOEO). Current RPM: {engine_rpm:.0}.")
            };
            return Ok(ServiceRoutineOutcome {
                routine_name,
                routine_id,
                succeeded: false,
                message,
                voltage_v: battery_voltage_v,
                rpm: engine_rpm,
            });
        }

        let ext_resp = self.send_uds(&encode_session_control(UdsSession::Extended))?;
        decode_session_control_response(&ext_resp).map_err(|e| e.to_string())?;

        let rt_result = self
            .send_uds(&encode_routine_control(
                RoutineControlType::Start,
                routine_id,
                &[],
            ))
            .and_then(|resp| {
                decode_routine_control_response(routine_id, &resp).map_err(|e| e.to_string())
            });

        // Always best-effort return ECU to Default session.
        let _ = self.send_uds(&encode_session_control(UdsSession::Default));

        match rt_result {
            Ok(_) => Ok(ServiceRoutineOutcome {
                routine_name: routine_name.clone(),
                routine_id,
                succeeded: true,
                message: format!("{routine_name} completed successfully (0x{routine_id:04X})."),
                voltage_v: battery_voltage_v,
                rpm: engine_rpm,
            }),
            Err(err) => Ok(ServiceRoutineOutcome {
                routine_name: routine_name.clone(),
                routine_id,
                succeeded: false,
                message: format!("{routine_name} rejected by ECU: {err}"),
                voltage_v: battery_voltage_v,
                rpm: engine_rpm,
            }),
        }
    }

    pub fn current_oem_name(&self) -> Option<String> {
        self.last_oem_group.map(|g| g.display_name().to_string())
    }

    pub fn read_oem_pids(
        &mut self,
        oem_override: Option<&str>,
    ) -> Result<Vec<OemPidReading>, String> {
        if self.transport.is_none() {
            return Err("not connected".to_string());
        }
        let pack = match oem_override
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("vag") | Some("vw") | Some("audi") => {
                oem_pid_pack_for_group(OemGroup::VwAudiGroup)
            }
            Some("bmw") | Some("mini") => oem_pid_pack_for_group(OemGroup::BmwMini),
            Some("toyota") | Some("lexus") => oem_pid_pack_for_group(OemGroup::ToyotaLexus),
            Some("gm") | Some("chevrolet") | Some("chevy") => {
                oem_pid_pack_for_group(OemGroup::GmChevrolet)
            }
            _ => self
                .last_oem_group
                .and_then(oem_pid_pack_for_group)
                .or_else(|| oem_pid_pack_for_vin(&self.last_vin)),
        };

        let Some(pack) = pack else {
            return Ok(Vec::new());
        };

        let mut readings = Vec::new();
        for spec in &pack.pids {
            let header_cmd = format!("ATSH{}", spec.ecu_header.trim().to_ascii_uppercase());
            if let Some(t) = self.transport.as_mut() {
                let _ = t.send_command(&header_cmd);
            }
            let Ok(resp) = self.send_uds(&encode_read_did(spec.did)) else {
                continue;
            };
            let Ok(raw_bytes) = decode_read_did_response(spec.did, &resp) else {
                continue;
            };
            let Some(value) = decode_oem_pid_value(&spec.formula, &raw_bytes) else {
                continue;
            };
            let is_warning = spec.min_normal.is_some_and(|min| value < min)
                || spec.max_normal.is_some_and(|max| value > max);
            readings.push(OemPidReading {
                oem_name: pack.display_name.clone(),
                did: spec.did,
                short_name: spec.short_name.clone(),
                plain_name: spec.plain_name.clone(),
                value,
                unit: spec.unit.clone(),
                ecu_header: spec.ecu_header.clone(),
                is_warning,
            });
        }
        // Always restore default functional addressing.
        if let Some(t) = self.transport.as_mut() {
            let _ = t.send_command("ATSH7DF");
        }
        Ok(readings)
    }

    pub fn scan_all_modules(&mut self) -> Result<Vec<ModuleScanResult>, String> {
        let transport = self
            .transport
            .as_deref_mut()
            .ok_or_else(|| "not connected".to_string())?;
        Ok(scan_all_modules(transport, COMMON_CAN_MODULES))
    }

    pub fn configure_trip(&mut self, config: TripConfig) {
        self.trip.set_config(config);
    }

    pub fn start_trip(&mut self, now_ms: u64) {
        self.trip.start(now_ms);
    }

    pub fn update_trip(&mut self, input: TripSampleInput) -> TripSnapshot {
        self.trip.update(input)
    }

    pub fn reset_trip(&mut self) {
        self.trip.reset();
    }

    pub fn trip_snapshot(&self) -> TripSnapshot {
        self.trip.snapshot()
    }
}

// ---------------------------------------------------------------------------
// UniFFI Exports for Android (Kotlin) & iOS (Swift)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, uniffi::Error)]
pub enum FfiError {
    Message { detail: String },
}

impl fmt::Display for FfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FfiError::Message { detail } => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for FfiError {}

impl From<String> for FfiError {
    fn from(detail: String) -> Self {
        FfiError::Message { detail }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiElmState {
    Disconnected,
    Initializing,
    Ready,
    Error,
}

impl From<ElmState> for FfiElmState {
    fn from(s: ElmState) -> Self {
        match s {
            ElmState::Disconnected => FfiElmState::Disconnected,
            ElmState::Initializing => FfiElmState::Initializing,
            ElmState::Ready => FfiElmState::Ready,
            ElmState::Error => FfiElmState::Error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiPollPriority {
    Fast,
    Medium,
    Slow,
    OnDemand,
}

impl From<FfiPollPriority> for PollPriority {
    fn from(p: FfiPollPriority) -> Self {
        match p {
            FfiPollPriority::Fast => PollPriority::Fast,
            FfiPollPriority::Medium => PollPriority::Medium,
            FfiPollPriority::Slow => PollPriority::Slow,
            FfiPollPriority::OnDemand => PollPriority::OnDemand,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiSearchKind {
    Pid,
    Dtc,
    Symptom,
    GuidedCheck,
}

impl From<SearchKind> for FfiSearchKind {
    fn from(k: SearchKind) -> Self {
        match k {
            SearchKind::Pid => FfiSearchKind::Pid,
            SearchKind::Dtc => FfiSearchKind::Dtc,
            SearchKind::Symptom => FfiSearchKind::Symptom,
            SearchKind::GuidedCheck => FfiSearchKind::GuidedCheck,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiLocale {
    En,
    Fr,
    Es,
    De,
}

impl From<FfiLocale> for Locale {
    fn from(l: FfiLocale) -> Self {
        match l {
            FfiLocale::En => Locale::En,
            FfiLocale::Fr => Locale::Fr,
            FfiLocale::Es => Locale::Es,
            FfiLocale::De => Locale::De,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDtcStatus {
    Active,
    Pending,
    Permanent,
}

impl From<DtcStatus> for FfiDtcStatus {
    fn from(s: DtcStatus) -> Self {
        match s {
            DtcStatus::Active => FfiDtcStatus::Active,
            DtcStatus::Pending => FfiDtcStatus::Pending,
            DtcStatus::Permanent => FfiDtcStatus::Permanent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiDtcSeverity {
    Info,
    Warning,
    Critical,
}

impl From<DtcSeverity> for FfiDtcSeverity {
    fn from(s: DtcSeverity) -> Self {
        match s {
            DtcSeverity::Info => FfiDtcSeverity::Info,
            DtcSeverity::Warning => FfiDtcSeverity::Warning,
            DtcSeverity::Critical => FfiDtcSeverity::Critical,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSearchHit {
    pub kind: FfiSearchKind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub score: u32,
    pub match_reason: String,
    pub related_pids: Vec<u8>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiSample {
    pub timestamp_ms: u64,
    pub value: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLiveReading {
    pub pid: u8,
    pub short_name: String,
    pub plain_name: String,
    pub value: f64,
    pub unit: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDtcReport {
    pub code: String,
    pub status: FfiDtcStatus,
    pub title: String,
    pub plain_explanation: String,
    pub likely_causes: Vec<String>,
    pub severity: FfiDtcSeverity,
    pub related_pids: Vec<u8>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiGuidedCheck {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub steps: Vec<String>,
    pub pids_to_monitor: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiSimScenario {
    HealthyCruise,
    Overheating,
    Cylinder1Misfire,
    WeakAlternator,
    LeanFuelTrim,
    WotPull,
    Stage1Boost,
}

impl From<FfiSimScenario> for SimScenario {
    fn from(s: FfiSimScenario) -> Self {
        match s {
            FfiSimScenario::HealthyCruise => SimScenario::HealthyCruise,
            FfiSimScenario::Overheating => SimScenario::Overheating,
            FfiSimScenario::Cylinder1Misfire => SimScenario::Cylinder1Misfire,
            FfiSimScenario::WeakAlternator => SimScenario::WeakAlternator,
            FfiSimScenario::LeanFuelTrim => SimScenario::LeanFuelTrim,
            FfiSimScenario::WotPull => SimScenario::WotPull,
            FfiSimScenario::Stage1Boost => SimScenario::Stage1Boost,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMonitorStatus {
    pub name: String,
    pub supported: bool,
    pub complete: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiReadinessStatus {
    pub mil_on: bool,
    pub dtc_count: u8,
    pub ready_count: u8,
    pub supported_count: u8,
    pub monitors: Vec<FfiMonitorStatus>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiFreezeFrame {
    pub dtc_code: String,
    pub coolant_temp_c: Option<f64>,
    pub rpm: Option<f64>,
    pub speed_kmh: Option<f64>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMode06Test {
    pub mid: u8,
    pub tid: u8,
    pub monitor_name: String,
    pub test_name: String,
    pub value: u16,
    pub min: u16,
    pub max: u16,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiAccelMetric {
    ZeroTo60Kmh,
    ZeroTo100Kmh,
    HundredTo200Kmh,
    ZeroTo60Mph,
    SixtyTo130Mph,
    EighthMile,
    QuarterMile,
}

impl From<AccelMetric> for FfiAccelMetric {
    fn from(m: AccelMetric) -> Self {
        match m {
            AccelMetric::ZeroTo60Kmh => FfiAccelMetric::ZeroTo60Kmh,
            AccelMetric::ZeroTo100Kmh => FfiAccelMetric::ZeroTo100Kmh,
            AccelMetric::HundredTo200Kmh => FfiAccelMetric::HundredTo200Kmh,
            AccelMetric::ZeroTo60Mph => FfiAccelMetric::ZeroTo60Mph,
            AccelMetric::SixtyTo130Mph => FfiAccelMetric::SixtyTo130Mph,
            AccelMetric::EighthMile => FfiAccelMetric::EighthMile,
            AccelMetric::QuarterMile => FfiAccelMetric::QuarterMile,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiAccelRunResult {
    pub metric: FfiAccelMetric,
    pub elapsed_ms: u64,
    pub start_speed_kmh: f64,
    pub end_speed_kmh: f64,
    pub completed_at_ms: u64,
}

impl From<AccelRunResult> for FfiAccelRunResult {
    fn from(r: AccelRunResult) -> Self {
        Self {
            metric: r.metric.into(),
            elapsed_ms: r.elapsed_ms,
            start_speed_kmh: r.start_speed_kmh,
            end_speed_kmh: r.end_speed_kmh,
            completed_at_ms: r.completed_at_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct FfiVehicleDynamics {
    pub curb_weight_kg: f64,
    pub drag_coefficient: f64,
    pub frontal_area_m2: f64,
    pub rolling_resistance: f64,
    pub drivetrain_loss_pct: f64,
    pub air_density_kg_m3: f64,
    pub wot_throttle_threshold_pct: f64,
}

impl From<FfiVehicleDynamics> for VehicleDynamics {
    fn from(d: FfiVehicleDynamics) -> Self {
        Self {
            curb_weight_kg: d.curb_weight_kg,
            drag_coefficient: d.drag_coefficient,
            frontal_area_m2: d.frontal_area_m2,
            rolling_resistance: d.rolling_resistance,
            drivetrain_loss_pct: d.drivetrain_loss_pct,
            air_density_kg_m3: d.air_density_kg_m3,
            wot_throttle_threshold_pct: d.wot_throttle_threshold_pct,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDynoPoint {
    pub timestamp_ms: u64,
    pub rpm: f64,
    pub speed_kmh: f64,
    pub wheel_hp: f64,
    pub crank_hp: f64,
    pub wheel_torque_nm: f64,
    pub crank_torque_nm: f64,
}

impl From<DynoPoint> for FfiDynoPoint {
    fn from(p: DynoPoint) -> Self {
        Self {
            timestamp_ms: p.timestamp_ms,
            rpm: p.rpm,
            speed_kmh: p.speed_kmh,
            wheel_hp: p.wheel_hp,
            crank_hp: p.crank_hp,
            wheel_torque_nm: p.wheel_torque_nm,
            crank_torque_nm: p.crank_torque_nm,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiDynoPullSummary {
    pub peak_wheel_hp: f64,
    pub peak_wheel_hp_rpm: f64,
    pub peak_crank_hp: f64,
    pub peak_wheel_torque_nm: f64,
    pub peak_torque_rpm: f64,
    pub peak_crank_torque_nm: f64,
    pub points: Vec<FfiDynoPoint>,
}

impl From<DynoPullSummary> for FfiDynoPullSummary {
    fn from(s: DynoPullSummary) -> Self {
        Self {
            peak_wheel_hp: s.peak_wheel_hp,
            peak_wheel_hp_rpm: s.peak_wheel_hp_rpm,
            peak_crank_hp: s.peak_crank_hp,
            peak_wheel_torque_nm: s.peak_wheel_torque_nm,
            peak_torque_rpm: s.peak_torque_rpm,
            peak_crank_torque_nm: s.peak_crank_torque_nm,
            points: s.points.into_iter().map(FfiDynoPoint::from).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiTunerProfileId {
    TurboStagePull,
    NaTimingFuel,
    KnockFuelTrimHealth,
}

impl From<FfiTunerProfileId> for TunerProfileId {
    fn from(id: FfiTunerProfileId) -> Self {
        match id {
            FfiTunerProfileId::TurboStagePull => TunerProfileId::TurboStagePull,
            FfiTunerProfileId::NaTimingFuel => TunerProfileId::NaTimingFuel,
            FfiTunerProfileId::KnockFuelTrimHealth => TunerProfileId::KnockFuelTrimHealth,
        }
    }
}

impl From<TunerProfileId> for FfiTunerProfileId {
    fn from(id: TunerProfileId) -> Self {
        match id {
            TunerProfileId::TurboStagePull => FfiTunerProfileId::TurboStagePull,
            TunerProfileId::NaTimingFuel => FfiTunerProfileId::NaTimingFuel,
            TunerProfileId::KnockFuelTrimHealth => FfiTunerProfileId::KnockFuelTrimHealth,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTunerLogProfile {
    pub id: FfiTunerProfileId,
    pub name: String,
    pub description: String,
    pub pid_list: Vec<u8>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiEcuIdentity {
    pub vin: Option<String>,
    pub hardware_number: Option<String>,
    pub software_number: Option<String>,
    pub app_software_id: Option<String>,
    pub calibration_id: Option<String>,
    pub boot_software_id: Option<String>,
    pub flash_counter: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiServiceRoutineKind {
    ThrottleBodyAdaptation,
    ServiceIntervalReset,
    BatteryRegistration,
}

impl From<FfiServiceRoutineKind> for ServiceRoutineKind {
    fn from(k: FfiServiceRoutineKind) -> Self {
        match k {
            FfiServiceRoutineKind::ThrottleBodyAdaptation => {
                ServiceRoutineKind::ThrottleBodyAdaptation
            }
            FfiServiceRoutineKind::ServiceIntervalReset => ServiceRoutineKind::ServiceIntervalReset,
            FfiServiceRoutineKind::BatteryRegistration => ServiceRoutineKind::BatteryRegistration,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiServiceRoutineOutcome {
    pub routine_name: String,
    pub routine_id: u16,
    pub succeeded: bool,
    pub message: String,
    pub voltage_v: f64,
    pub rpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiTransportMedium {
    UsbWired,
    EthernetDoip,
    BluetoothClassic,
    Ble,
    WifiTcp,
    Simulator,
}

impl From<FfiTransportMedium> for TransportMedium {
    fn from(m: FfiTransportMedium) -> Self {
        match m {
            FfiTransportMedium::UsbWired => TransportMedium::UsbWired,
            FfiTransportMedium::EthernetDoip => TransportMedium::EthernetDoip,
            FfiTransportMedium::BluetoothClassic => TransportMedium::BluetoothClassic,
            FfiTransportMedium::Ble => TransportMedium::Ble,
            FfiTransportMedium::WifiTcp => TransportMedium::WifiTcp,
            FfiTransportMedium::Simulator => TransportMedium::Simulator,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiPreflightCheckItem {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiFlashPreflightReport {
    pub can_proceed: bool,
    pub checks: Vec<FfiPreflightCheckItem>,
    pub blocking_reasons: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiFlashAuditEntry {
    pub stage: String,
    pub message: String,
}

fn flash_stage_label(stage: FlashStage) -> &'static str {
    match stage {
        FlashStage::PreflightVerified => "Preflight Verified",
        FlashStage::SessionChanged => "Session Changed",
        FlashStage::SecurityUnlocked => "Security Unlocked",
        FlashStage::ErasingRegion => "Erasing Region",
        FlashStage::Transferring => "Transferring Data",
        FlashStage::ExitTransfer => "Transfer Exit",
        FlashStage::BackupCompleted => "Backup Completed",
        FlashStage::EcuReset => "ECU Reset",
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiStockRomBackup {
    pub profile_id: String,
    pub start_address: u32,
    pub data: Vec<u8>,
    pub checksum: u32,
    pub audit_log: Vec<FfiFlashAuditEntry>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiFlashOutcome {
    pub profile_id: String,
    pub bytes_written: u32,
    pub blocks_transferred: u32,
    pub checksum: u32,
    pub audit_log: Vec<FfiFlashAuditEntry>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiImageValidation {
    pub valid: bool,
    pub expected_size: u32,
    pub checksum: u32,
    pub detail: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiOemPidReading {
    pub oem_name: String,
    pub did: u16,
    pub short_name: String,
    pub plain_name: String,
    pub value: f64,
    pub unit: String,
    pub ecu_header: String,
    pub is_warning: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiModuleDtcEntry {
    pub code: String,
    pub status_mask: u8,
    pub active: bool,
    pub pending: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiModuleScanResult {
    pub tx_header: u16,
    pub rx_header: u16,
    pub short_name: String,
    pub name: String,
    pub responding: bool,
    pub dtcs: Vec<FfiModuleDtcEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiFuelType {
    Gasoline,
    Diesel,
    E85,
}

impl From<FfiFuelType> for FuelType {
    fn from(f: FfiFuelType) -> Self {
        match f {
            FfiFuelType::Gasoline => FuelType::Gasoline,
            FfiFuelType::Diesel => FuelType::Diesel,
            FfiFuelType::E85 => FuelType::E85,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTripConfig {
    pub fuel_type: FfiFuelType,
    pub fuel_price_per_liter: f64,
    pub engine_displacement_l: f64,
    pub volumetric_efficiency: f64,
}

impl From<FfiTripConfig> for TripConfig {
    fn from(c: FfiTripConfig) -> Self {
        Self {
            fuel_type: c.fuel_type.into(),
            fuel_price_per_liter: c.fuel_price_per_liter,
            engine_displacement_l: c.engine_displacement_l,
            volumetric_efficiency: c.volumetric_efficiency,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiTripSnapshot {
    pub active: bool,
    pub distance_km: f64,
    pub duration_sec: f64,
    pub fuel_used_l: f64,
    pub instant_l_per_hour: f64,
    pub instant_l_per_100km: Option<f64>,
    pub avg_l_per_100km: Option<f64>,
    pub avg_mpg_us: Option<f64>,
    pub avg_speed_kmh: f64,
    pub trip_cost: f64,
    pub used_maf_fallback: bool,
}

impl From<TripSnapshot> for FfiTripSnapshot {
    fn from(s: TripSnapshot) -> Self {
        Self {
            active: s.active,
            distance_km: s.distance_km,
            duration_sec: s.duration_sec,
            fuel_used_l: s.fuel_used_l,
            instant_l_per_hour: s.instant_l_per_hour,
            instant_l_per_100km: s.instant_l_per_100km,
            avg_l_per_100km: s.avg_l_per_100km,
            avg_mpg_us: s.avg_mpg_us,
            avg_speed_kmh: s.avg_speed_kmh,
            trip_cost: s.trip_cost,
            used_maf_fallback: s.used_maf_fallback,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiLinkTuningStats {
    pub sample_count: u32,
    pub avg_rtt_ms: Option<f64>,
    pub max_rtt_ms: Option<u64>,
    pub fast_interval_ms: u64,
    pub medium_interval_ms: u64,
    pub slow_interval_ms: u64,
    pub recommended_batch_size: u32,
    pub is_stn_adapter: bool,
    pub stn_stpx_enabled: bool,
}

impl From<FlashOutcome> for FfiFlashOutcome {
    fn from(o: FlashOutcome) -> Self {
        Self {
            profile_id: o.profile_id,
            bytes_written: o.bytes_written as u32,
            blocks_transferred: o.blocks_transferred as u32,
            checksum: o.checksum,
            audit_log: o
                .audit_log
                .into_iter()
                .map(|a| FfiFlashAuditEntry {
                    stage: flash_stage_label(a.stage).to_string(),
                    message: a.message,
                })
                .collect(),
        }
    }
}

impl From<TunerLogProfile> for FfiTunerLogProfile {
    fn from(p: TunerLogProfile) -> Self {
        Self {
            id: p.id.into(),
            name: p.name.to_string(),
            description: p.description.to_string(),
            pid_list: p.pids.iter().map(|&(pid, _)| pid).collect(),
        }
    }
}

fn describe_mode06_test(mid: u8, tid: u8) -> (&'static str, &'static str) {
    let monitor = match mid {
        0x01 => "O2 Sensor Monitor (B1S1)",
        0x21 => "Catalyst Monitor (Bank 1)",
        0xA2 => "Misfire Cylinder 1",
        0xA3 => "Misfire Cylinder 2",
        _ => "On-Board Monitor",
    };
    let test = match tid {
        0x01 => "Rich-to-Lean Threshold",
        0x0B => "EWMA Misfire Count",
        0x0C => "Current Drive Cycle Misfire",
        0x80 => "Manufacturer Conversion Margin",
        _ => "Test Value",
    };
    (monitor, test)
}

/// Callback interface implemented by Android (Kotlin) / iOS (Swift) transports.
#[uniffi::export(callback_interface)]
pub trait FfiTransport: Send + Sync {
    fn send_command(&self, cmd: String) -> Result<String, FfiError>;
}

struct CallbackTransportAdapter {
    inner: Box<dyn FfiTransport>,
}

impl Transport for CallbackTransportAdapter {
    fn send_command(&mut self, cmd: &str) -> Result<String, TransportError> {
        self.inner
            .send_command(cmd.to_string())
            .map_err(|e| TransportError::Io(e.to_string()))
    }
}

/// Thread-safe handle exported over UniFFI to Kotlin / Swift.
#[derive(uniffi::Object)]
pub struct ObdEngineHandle {
    inner: Mutex<OpenObdCore>,
}

#[uniffi::export]
impl ObdEngineHandle {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(OpenObdCore::new()),
        })
    }

    pub fn connect_simulator(&self) -> Result<String, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.connect_simulator().map_err(FfiError::from)
    }

    pub fn connect_simulator_scenario(&self, scenario: FfiSimScenario) -> Result<String, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.connect_simulator_scenario(scenario.into())
            .map_err(FfiError::from)
    }

    pub fn connect_external(&self, transport: Box<dyn FfiTransport>) -> Result<String, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.connect_transport(Box::new(CallbackTransportAdapter { inner: transport }))
            .map_err(FfiError::from)
    }

    pub fn discover_supported_pids(&self) -> Result<Vec<u8>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.discover_supported_pids().map_err(FfiError::from)
    }

    pub fn read_readiness(&self) -> Result<FfiReadinessStatus, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        let r = core.read_readiness().map_err(FfiError::from)?;
        let ready_count = r.ready_count() as u8;
        let supported_count = r.supported_count() as u8;
        Ok(FfiReadinessStatus {
            mil_on: r.mil_on,
            dtc_count: r.dtc_count,
            ready_count,
            supported_count,
            monitors: r
                .monitors
                .into_iter()
                .map(|m| FfiMonitorStatus {
                    name: m.name.to_string(),
                    supported: m.supported,
                    complete: m.complete,
                })
                .collect(),
        })
    }

    pub fn disconnect(&self) {
        if let Ok(mut core) = self.inner.lock() {
            core.disconnect();
        }
    }

    pub fn state(&self) -> FfiElmState {
        self.inner
            .lock()
            .map(|c| FfiElmState::from(c.state()))
            .unwrap_or(FfiElmState::Error)
    }

    pub fn set_locale(&self, locale: FfiLocale) {
        if let Ok(mut core) = self.inner.lock() {
            core.set_locale(locale.into());
        }
    }

    pub fn search(&self, query: String, limit: u32) -> Vec<FfiSearchHit> {
        let Ok(core) = self.inner.lock() else {
            return Vec::new();
        };
        core.search(&query, limit as usize)
            .into_iter()
            .map(|h| FfiSearchHit {
                kind: h.kind.into(),
                id: h.id,
                title: h.title,
                subtitle: h.subtitle,
                score: h.score,
                match_reason: h.match_reason,
                related_pids: h.related_pids,
            })
            .collect()
    }

    pub fn guided_checks(&self) -> Vec<FfiGuidedCheck> {
        all_guided_checks()
            .iter()
            .map(|c| FfiGuidedCheck {
                id: c.id.to_string(),
                title: c.title.to_string(),
                summary: c.summary.to_string(),
                steps: c.steps.iter().map(|s| (*s).to_string()).collect(),
                pids_to_monitor: c.pids_to_monitor.to_vec(),
            })
            .collect()
    }

    pub fn subscribe_pid(&self, pid: u8, priority: FfiPollPriority) {
        if let Ok(mut core) = self.inner.lock() {
            core.subscribe_pid(pid, priority.into());
        }
    }

    pub fn unsubscribe_pid(&self, pid: u8) {
        if let Ok(mut core) = self.inner.lock() {
            core.unsubscribe_pid(pid);
        }
    }

    pub fn poll_once(&self, now_ms: u64) -> Result<Vec<FfiLiveReading>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.poll_once(now_ms)
            .map(|items| {
                items
                    .into_iter()
                    .map(|r| FfiLiveReading {
                        pid: r.pid,
                        short_name: r.short_name,
                        plain_name: r.plain_name,
                        value: r.value,
                        unit: r.unit,
                        timestamp_ms: r.timestamp_ms,
                    })
                    .collect()
            })
            .map_err(FfiError::from)
    }

    pub fn get_history(&self, pid: u8) -> Vec<FfiSample> {
        let Ok(core) = self.inner.lock() else {
            return Vec::new();
        };
        core.get_history(pid)
            .into_iter()
            .map(|s| FfiSample {
                timestamp_ms: s.timestamp_ms,
                value: s.value,
            })
            .collect()
    }

    pub fn export_tuner_csv(&self, pids: Vec<u8>, include_derived: bool) -> String {
        let Ok(core) = self.inner.lock() else {
            return String::new();
        };
        core.export_tuner_csv(&pids, include_derived)
    }

    pub fn scan_dtcs(&self) -> Result<Vec<FfiDtcReport>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.scan_dtcs()
            .map(|items| {
                items
                    .into_iter()
                    .map(|d| FfiDtcReport {
                        code: d.code,
                        status: d.status.into(),
                        title: d.title,
                        plain_explanation: d.plain_explanation,
                        likely_causes: d.likely_causes,
                        severity: d.severity.into(),
                        related_pids: d.related_pids,
                    })
                    .collect()
            })
            .map_err(FfiError::from)
    }

    pub fn clear_dtcs(&self) -> Result<(), FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.clear_dtcs().map_err(FfiError::from)
    }

    pub fn read_freeze_frame(&self) -> Result<Option<FfiFreezeFrame>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.read_freeze_frame()
            .map(|opt| {
                opt.map(|ff| FfiFreezeFrame {
                    dtc_code: ff.dtc_code,
                    coolant_temp_c: ff.coolant_temp_c,
                    rpm: ff.rpm,
                    speed_kmh: ff.speed_kmh,
                })
            })
            .map_err(FfiError::from)
    }

    pub fn read_mode06_tests(&self) -> Result<Vec<FfiMode06Test>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.read_mode06_tests()
            .map(|items| {
                items
                    .into_iter()
                    .map(|r| FfiMode06Test {
                        mid: r.mid,
                        tid: r.tid,
                        monitor_name: r.monitor_name,
                        test_name: r.test_name,
                        value: r.value,
                        min: r.min,
                        max: r.max,
                        passed: r.passed,
                    })
                    .collect()
            })
            .map_err(FfiError::from)
    }

    pub fn tuner_profiles(&self) -> Vec<FfiTunerLogProfile> {
        all_tuner_profiles()
            .into_iter()
            .map(FfiTunerLogProfile::from)
            .collect()
    }

    pub fn apply_tuner_profile(&self, profile: FfiTunerProfileId) -> FfiTunerLogProfile {
        let mut core = self.inner.lock().expect("engine mutex poisoned");
        core.apply_tuner_profile(profile.into()).into()
    }

    pub fn update_performance(&self, timestamp_ms: u64, speed_kmh: f64) -> Vec<FfiAccelRunResult> {
        let Ok(mut core) = self.inner.lock() else {
            return Vec::new();
        };
        core.update_performance(timestamp_ms, speed_kmh)
            .into_iter()
            .map(FfiAccelRunResult::from)
            .collect()
    }

    pub fn best_performance_runs(&self) -> Vec<FfiAccelRunResult> {
        let Ok(core) = self.inner.lock() else {
            return Vec::new();
        };
        core.best_performance_runs()
            .into_iter()
            .map(FfiAccelRunResult::from)
            .collect()
    }

    pub fn reset_performance(&self) {
        if let Ok(mut core) = self.inner.lock() {
            core.reset_performance();
        }
    }

    pub fn configure_virtual_dyno(&self, dynamics: FfiVehicleDynamics) {
        if let Ok(mut core) = self.inner.lock() {
            core.configure_virtual_dyno(dynamics.into());
        }
    }

    pub fn update_virtual_dyno(
        &self,
        timestamp_ms: u64,
        speed_kmh: f64,
        rpm: f64,
        throttle_pct: f64,
    ) -> Option<FfiDynoPullSummary> {
        let mut core = self.inner.lock().ok()?;
        core.update_virtual_dyno(timestamp_ms, speed_kmh, rpm, throttle_pct)
            .map(FfiDynoPullSummary::from)
    }

    pub fn finish_virtual_dyno_pull(&self) -> Option<FfiDynoPullSummary> {
        let mut core = self.inner.lock().ok()?;
        core.finish_virtual_dyno_pull()
            .map(FfiDynoPullSummary::from)
    }

    pub fn last_virtual_dyno_pull(&self) -> Option<FfiDynoPullSummary> {
        let core = self.inner.lock().ok()?;
        core.last_virtual_dyno_pull().map(FfiDynoPullSummary::from)
    }

    pub fn read_ecu_identity(&self) -> Result<FfiEcuIdentity, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        let id = core.read_ecu_identity().map_err(FfiError::from)?;
        Ok(FfiEcuIdentity {
            vin: id.vin,
            hardware_number: id.hardware_number,
            software_number: id.software_number,
            app_software_id: id.app_software_id,
            calibration_id: id.calibration_id,
            boot_software_id: id.boot_software_id,
            flash_counter: id.flash_counter,
        })
    }

    pub fn run_service_routine(
        &self,
        routine: FfiServiceRoutineKind,
        battery_voltage_v: f64,
        engine_rpm: f64,
    ) -> Result<FfiServiceRoutineOutcome, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        let out = core
            .run_service_routine(routine.into(), battery_voltage_v, engine_rpm)
            .map_err(FfiError::from)?;
        Ok(FfiServiceRoutineOutcome {
            routine_name: out.routine_name,
            routine_id: out.routine_id,
            succeeded: out.succeeded,
            message: out.message,
            voltage_v: out.voltage_v,
            rpm: out.rpm,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_flash_preflight(
        &self,
        medium: FfiTransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> FfiFlashPreflightReport {
        let core = self.inner.lock().expect("engine mutex poisoned");
        let report = core.evaluate_flash_preflight(
            medium.into(),
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        );
        FfiFlashPreflightReport {
            can_proceed: report.can_proceed,
            checks: report
                .checks
                .into_iter()
                .map(|c| FfiPreflightCheckItem {
                    id: c.id.to_string(),
                    label: c.label.to_string(),
                    passed: c.passed,
                    detail: c.detail,
                })
                .collect(),
            blocking_reasons: report.blocking_reasons,
        }
    }

    pub fn validate_calibration_image(&self, image: Vec<u8>) -> FfiImageValidation {
        let core = self.inner.lock().expect("engine mutex poisoned");
        let (valid, expected_size, checksum, detail) = core.validate_calibration_image(&image);
        FfiImageValidation {
            valid,
            expected_size: expected_size as u32,
            checksum,
            detail,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn backup_stock_rom(
        &self,
        medium: FfiTransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<FfiStockRomBackup, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        let b = core
            .backup_stock_rom(
                medium.into(),
                battery_voltage_v,
                engine_rpm,
                vehicle_speed_kmh,
                link_latency_ms,
                link_error_count,
                user_acknowledged,
            )
            .map_err(FfiError::from)?;
        Ok(FfiStockRomBackup {
            profile_id: b.profile_id,
            start_address: b.start_address,
            data: b.data,
            checksum: b.checksum,
            audit_log: b
                .audit_log
                .into_iter()
                .map(|a| FfiFlashAuditEntry {
                    stage: flash_stage_label(a.stage).to_string(),
                    message: a.message,
                })
                .collect(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn flash_calibration_image(
        &self,
        image: Vec<u8>,
        medium: FfiTransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<FfiFlashOutcome, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.flash_calibration_image(
            &image,
            medium.into(),
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        )
        .map(FfiFlashOutcome::from)
        .map_err(FfiError::from)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn restore_stock_backup(
        &self,
        medium: FfiTransportMedium,
        battery_voltage_v: f64,
        engine_rpm: f64,
        vehicle_speed_kmh: f64,
        link_latency_ms: u32,
        link_error_count: u32,
        user_acknowledged: bool,
    ) -> Result<FfiFlashOutcome, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.restore_stock_backup(
            medium.into(),
            battery_voltage_v,
            engine_rpm,
            vehicle_speed_kmh,
            link_latency_ms,
            link_error_count,
            user_acknowledged,
        )
        .map(FfiFlashOutcome::from)
        .map_err(FfiError::from)
    }

    pub fn current_oem_name(&self) -> Option<String> {
        let core = self.inner.lock().ok()?;
        core.current_oem_name()
    }

    pub fn read_oem_pids(
        &self,
        oem_override: Option<String>,
    ) -> Result<Vec<FfiOemPidReading>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.read_oem_pids(oem_override.as_deref())
            .map(|list| {
                list.into_iter()
                    .map(|r| FfiOemPidReading {
                        oem_name: r.oem_name,
                        did: r.did,
                        short_name: r.short_name,
                        plain_name: r.plain_name,
                        value: r.value,
                        unit: r.unit,
                        ecu_header: r.ecu_header,
                        is_warning: r.is_warning,
                    })
                    .collect()
            })
            .map_err(FfiError::from)
    }

    pub fn scan_all_modules(&self) -> Result<Vec<FfiModuleScanResult>, FfiError> {
        let mut core = self
            .inner
            .lock()
            .map_err(|_| FfiError::from("engine mutex poisoned".to_string()))?;
        core.scan_all_modules()
            .map(|mods| {
                mods.into_iter()
                    .map(|m| FfiModuleScanResult {
                        tx_header: m.tx_header,
                        rx_header: m.rx_header,
                        short_name: m.short_name,
                        name: m.name,
                        responding: m.responding,
                        dtcs: m
                            .dtcs
                            .into_iter()
                            .map(|d| FfiModuleDtcEntry {
                                code: d.code,
                                status_mask: d.status_mask,
                                active: d.active,
                                pending: d.pending,
                            })
                            .collect(),
                    })
                    .collect()
            })
            .map_err(FfiError::from)
    }

    pub fn configure_trip(&self, config: FfiTripConfig) {
        if let Ok(mut core) = self.inner.lock() {
            core.configure_trip(config.into());
        }
    }

    pub fn start_trip(&self, now_ms: u64) {
        if let Ok(mut core) = self.inner.lock() {
            core.start_trip(now_ms);
        }
    }

    pub fn update_trip(
        &self,
        timestamp_ms: u64,
        speed_kmh: f64,
        maf_gs: Option<f64>,
        map_kpa: Option<f64>,
        iat_c: Option<f64>,
        rpm: Option<f64>,
    ) -> FfiTripSnapshot {
        let Ok(mut core) = self.inner.lock() else {
            return TripSnapshot::default().into();
        };
        core.update_trip(TripSampleInput {
            timestamp_ms,
            speed_kmh,
            maf_gs,
            map_kpa,
            iat_c,
            rpm,
        })
        .into()
    }

    pub fn reset_trip(&self) {
        if let Ok(mut core) = self.inner.lock() {
            core.reset_trip();
        }
    }

    pub fn trip_snapshot(&self) -> FfiTripSnapshot {
        self.inner
            .lock()
            .map(|c| c.trip_snapshot().into())
            .unwrap_or_else(|_| TripSnapshot::default().into())
    }

    pub fn link_tuning_stats(&self) -> FfiLinkTuningStats {
        let Ok(core) = self.inner.lock() else {
            return FfiLinkTuningStats {
                sample_count: 0,
                avg_rtt_ms: None,
                max_rtt_ms: None,
                fast_interval_ms: 50,
                medium_interval_ms: 250,
                slow_interval_ms: 2000,
                recommended_batch_size: MAX_MODE01_BATCH_SIZE as u32,
                is_stn_adapter: false,
                stn_stpx_enabled: false,
            };
        };
        let snap = core.scheduler.tuning_snapshot(MAX_MODE01_BATCH_SIZE);
        let caps = core.driver.capabilities();
        FfiLinkTuningStats {
            sample_count: snap.sample_count as u32,
            avg_rtt_ms: snap.avg_rtt_ms,
            max_rtt_ms: snap.max_rtt_ms,
            fast_interval_ms: snap.fast_interval_ms,
            medium_interval_ms: snap.medium_interval_ms,
            slow_interval_ms: snap.slow_interval_ms,
            recommended_batch_size: snap.recommended_batch_size as u32,
            is_stn_adapter: caps.is_stn_adapter,
            stn_stpx_enabled: caps.stn_stpx_enabled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_to_end_find_monitor_diagnose_and_clear() {
        let mut core = OpenObdCore::new();
        let vin = core.connect_simulator().unwrap();
        assert_eq!(vin, "1HGCM82633A004352");
        assert_eq!(core.state(), ElmState::Ready);

        // User searches a plain-language symptom
        let hits = core.search("overheating", 5);
        assert!(!hits.is_empty());
        let related = &hits[0].related_pids;
        assert!(related.contains(&0x05));

        // Subscribe related PIDs and poll twice
        for &pid in related {
            core.subscribe_pid(pid, PollPriority::Fast);
        }
        let first = core.poll_once(0).unwrap();
        let second = core.poll_once(100).unwrap();
        assert_eq!(first.len(), related.len());
        assert_eq!(second.len(), related.len());
        assert_eq!(core.get_history(0x05).len(), 2);

        // Scan DTCs (2 active, 1 pending, 1 permanent in VirtualEcuTransport)
        let dtcs = core.scan_dtcs().unwrap();
        assert_eq!(dtcs.len(), 4);
        assert!(dtcs
            .iter()
            .any(|d| d.code == "P0301" && d.status == DtcStatus::Active));

        // Clear DTCs (clears active & pending; permanent remains per OBD-II spec)
        core.clear_dtcs().unwrap();
        let after = core.scan_dtcs().unwrap();
        assert!(after.iter().all(|d| d.status == DtcStatus::Permanent));
    }

    #[test]
    fn ffi_handle_exposes_core_operations() {
        let handle = ObdEngineHandle::new();
        assert_eq!(handle.state(), FfiElmState::Disconnected);
        assert!(!handle.guided_checks().is_empty());

        let vin = handle.connect_simulator().unwrap();
        assert_eq!(vin, "1HGCM82633A004352");
        assert_eq!(handle.state(), FfiElmState::Ready);

        let hits = handle.search("coolnt".to_string(), 5);
        assert!(hits
            .iter()
            .any(|h| h.kind == FfiSearchKind::Pid && h.id == "0105"));

        handle.subscribe_pid(0x0C, FfiPollPriority::Fast);
        let readings = handle.poll_once(0).unwrap();
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].pid, 0x0C);
        assert_eq!(handle.get_history(0x0C).len(), 1);

        let dtcs = handle.scan_dtcs().unwrap();
        assert_eq!(dtcs.len(), 4);
        handle.clear_dtcs().unwrap();
        let remaining = handle.scan_dtcs().unwrap();
        assert!(remaining
            .iter()
            .all(|d| d.status == FfiDtcStatus::Permanent));

        handle.disconnect();
        assert_eq!(handle.state(), FfiElmState::Disconnected);
    }

    #[test]
    fn ffi_handle_supports_pid_discovery_readiness_and_scenarios() {
        let handle = ObdEngineHandle::new();
        let vin = handle
            .connect_simulator_scenario(FfiSimScenario::Overheating)
            .unwrap();
        assert_eq!(vin, "1HGCM82633A004352");

        let pids = handle.discover_supported_pids().unwrap();
        assert!(pids.contains(&0x05));
        assert!(pids.contains(&0x0C));
        assert!(pids.contains(&0x42));

        let readiness = handle.read_readiness().unwrap();
        assert!(readiness.mil_on);
        assert_eq!(readiness.dtc_count, 1);
        assert!(readiness.supported_count >= 5);

        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();
        let healthy = handle.read_readiness().unwrap();
        assert!(!healthy.mil_on);
        assert_eq!(healthy.dtc_count, 0);
        assert_eq!(healthy.ready_count, healthy.supported_count);
        assert!(handle.read_freeze_frame().unwrap().is_none());
    }

    #[test]
    fn ffi_reads_freeze_frame_for_overheating_scenario() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::Overheating)
            .unwrap();
        let ff = handle
            .read_freeze_frame()
            .unwrap()
            .expect("freeze frame expected");
        assert_eq!(ff.dtc_code, "P0217");
        assert!(ff.coolant_temp_c.unwrap() >= 110.0);
        assert!(ff.rpm.is_some());
        assert!(ff.speed_kmh.is_some());
    }

    struct SinglePidOnlyClone {
        inner: VirtualEcuTransport,
    }

    impl Transport for SinglePidOnlyClone {
        fn send_command(&mut self, cmd: &str) -> Result<String, obd_engine::TransportError> {
            // Simulate a clone adapter that rejects batched Mode 01 requests (> 4 hex chars).
            if cmd.starts_with("01") && cmd.len() > 4 {
                return Ok("NO DATA\r>".to_string());
            }
            self.inner.send_command(cmd)
        }
    }

    #[test]
    fn poll_once_falls_back_to_single_pid_on_clone_adapter() {
        let mut core = OpenObdCore::new();
        core.connect_transport(Box::new(SinglePidOnlyClone {
            inner: VirtualEcuTransport::new(),
        }))
        .unwrap();
        assert!(core.driver.capabilities().supports_batching);

        core.subscribe_pid(0x0C, PollPriority::Fast);
        core.subscribe_pid(0x0D, PollPriority::Fast);
        let readings = core.poll_once(0).unwrap();
        assert_eq!(readings.len(), 2);
        assert!(!core.driver.capabilities().supports_batching);
    }

    struct MockFfiTransport {
        ecu: Mutex<VirtualEcuTransport>,
    }

    impl FfiTransport for MockFfiTransport {
        fn send_command(&self, cmd: String) -> Result<String, FfiError> {
            self.ecu
                .lock()
                .map_err(|_| FfiError::from("mock mutex poisoned".to_string()))?
                .send_command(&cmd)
                .map_err(|e| FfiError::from(e.to_string()))
        }
    }

    #[test]
    fn ffi_handle_connects_external_transport_callback() {
        let handle = ObdEngineHandle::new();
        let vin = handle
            .connect_external(Box::new(MockFfiTransport {
                ecu: Mutex::new(VirtualEcuTransport::with_scenario(
                    SimScenario::HealthyCruise,
                )),
            }))
            .unwrap();
        assert_eq!(vin, "1HGCM82633A004352");
        assert_eq!(handle.state(), FfiElmState::Ready);
        let readiness = handle.read_readiness().unwrap();
        assert!(!readiness.mil_on);
    }

    #[test]
    fn ffi_reads_mode06_tests_for_misfire_and_healthy_scenarios() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::Cylinder1Misfire)
            .unwrap();
        let misfire_tests = handle.read_mode06_tests().unwrap();
        assert_eq!(misfire_tests.len(), 4);
        assert!(misfire_tests.iter().any(|t| t.mid == 0xA2 && !t.passed));
        assert!(misfire_tests.iter().any(|t| t.mid == 0x21 && !t.passed));

        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();
        let healthy_tests = handle.read_mode06_tests().unwrap();
        assert_eq!(healthy_tests.len(), 4);
        assert!(healthy_tests.iter().all(|t| t.passed));
    }

    #[test]
    fn every_catalog_pid_has_protocol_decoder_length() {
        for spec in obd_catalog::all_pids() {
            assert!(
                obd_protocol::mode01_data_len(spec.code).is_some(),
                "Catalog PID 0x{:02X} ({}) is missing from obd_protocol::mode01_data_len",
                spec.code,
                spec.short_name
            );
        }
    }

    #[test]
    fn ffi_exposes_performance_virtual_dyno_and_tuner_profiles() {
        let handle = ObdEngineHandle::new();

        let profiles = handle.tuner_profiles();
        assert_eq!(profiles.len(), 3);
        let applied = handle.apply_tuner_profile(FfiTunerProfileId::TurboStagePull);
        assert_eq!(applied.id, FfiTunerProfileId::TurboStagePull);
        assert!(applied.pid_list.contains(&0x0B));
        assert!(applied.pid_list.contains(&0x44));

        // Acceleration timer run: 0 -> 100 km/h in 5000ms
        assert!(handle.update_performance(0, 0.0).is_empty());
        assert!(handle.update_performance(2000, 40.0).is_empty());
        let done = handle.update_performance(5000, 100.0);
        assert!(done
            .iter()
            .any(|r| r.metric == FfiAccelMetric::ZeroTo60Kmh && r.elapsed_ms == 3000));
        assert!(done
            .iter()
            .any(|r| r.metric == FfiAccelMetric::ZeroTo100Kmh && r.elapsed_ms == 5000));
        assert!(!handle.best_performance_runs().is_empty());
        handle.reset_performance();
        assert!(handle.best_performance_runs().is_empty());

        // Virtual dyno pull
        handle.configure_virtual_dyno(FfiVehicleDynamics {
            curb_weight_kg: 1450.0,
            drag_coefficient: 0.29,
            frontal_area_m2: 2.15,
            rolling_resistance: 0.015,
            drivetrain_loss_pct: 15.0,
            air_density_kg_m3: 1.225,
            wot_throttle_threshold_pct: 75.0,
        });
        assert!(handle.update_virtual_dyno(0, 60.0, 3000.0, 95.0).is_none());
        assert!(handle
            .update_virtual_dyno(1000, 75.0, 3800.0, 98.0)
            .is_none());
        assert!(handle
            .update_virtual_dyno(2000, 90.0, 4600.0, 100.0)
            .is_none());
        assert!(handle
            .update_virtual_dyno(3000, 105.0, 5400.0, 100.0)
            .is_none());
        let pull = handle
            .finish_virtual_dyno_pull()
            .expect("expected dyno pull summary");
        assert_eq!(pull.points.len(), 3);
        assert!(pull.peak_wheel_hp > 0.0);
        assert!(handle.last_virtual_dyno_pull().is_some());
    }

    #[test]
    fn ffi_exports_tuner_csv_for_stage1_boost_and_exposes_pre_post_tune_check() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::Stage1Boost)
            .unwrap();
        let checks = handle.guided_checks();
        assert!(checks.iter().any(|c| c.id == "pre_post_tune_health_check"));

        let profile = handle.apply_tuner_profile(FfiTunerProfileId::TurboStagePull);
        assert!(profile.pid_list.contains(&0x0B));
        assert!(profile.pid_list.contains(&0x44));

        for i in 0..10u64 {
            handle.poll_once(i * 100).unwrap();
        }

        let csv = handle.export_tuner_csv(vec![0x0C, 0x0D, 0x0B, 0x44], true);
        let mut lines = csv.lines();
        let header = lines.next().expect("expected CSV header");
        assert_eq!(
            header,
            "Time (s),RPM (rpm),Speed (km/h),MAP (kPa),Lambda (ratio),Boost (kPa),AFR (gas)"
        );
        assert!(lines.count() >= 1);

        let all_csv = handle.export_tuner_csv(Vec::new(), true);
        assert!(all_csv.lines().next().unwrap().contains("Boost (kPa)"));
    }

    #[test]
    fn ffi_reads_ecu_identity_via_uds() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();
        let id = handle.read_ecu_identity().unwrap();
        assert_eq!(id.vin.as_deref(), Some("1HGCM82633A004352"));
        assert_eq!(id.hardware_number.as_deref(), Some("HW-BOSCH-MED17-SIM"));
        assert_eq!(id.software_number.as_deref(), Some("SW-01A2B3C4"));
        assert_eq!(id.calibration_id.as_deref(), Some("CAL-STG0-STOCK01"));
        assert_eq!(id.boot_software_id.as_deref(), Some("BOOT-OPENOBD-1.0"));
        assert_eq!(id.flash_counter, Some(1));
    }

    #[test]
    fn ffi_service_routine_enforces_voltage_and_rpm_guards_and_succeeds_when_safe() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();

        let low_v = handle
            .run_service_routine(FfiServiceRoutineKind::ThrottleBodyAdaptation, 11.8, 0.0)
            .unwrap();
        assert!(!low_v.succeeded);
        assert!(low_v.message.contains("voltage"));

        let running = handle
            .run_service_routine(FfiServiceRoutineKind::ServiceIntervalReset, 12.6, 850.0)
            .unwrap();
        assert!(!running.succeeded);
        assert!(running.message.contains("OFF"));

        let ok = handle
            .run_service_routine(FfiServiceRoutineKind::BatteryRegistration, 12.6, 0.0)
            .unwrap();
        assert!(ok.succeeded);
        assert_eq!(ok.routine_id, 0x0203);
    }

    #[test]
    fn ffi_flash_preflight_blocks_wireless_and_low_voltage_and_passes_when_safe() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();

        let wireless = handle.evaluate_flash_preflight(
            FfiTransportMedium::BluetoothClassic,
            13.2,
            0.0,
            0.0,
            10,
            0,
            true,
        );
        assert!(!wireless.can_proceed);

        let low_v = handle.evaluate_flash_preflight(
            FfiTransportMedium::Simulator,
            12.0,
            0.0,
            0.0,
            10,
            0,
            true,
        );
        assert!(!low_v.can_proceed);

        let ok = handle.evaluate_flash_preflight(
            FfiTransportMedium::Simulator,
            13.2,
            0.0,
            0.0,
            10,
            0,
            true,
        );
        assert!(ok.can_proceed);
        assert_eq!(ok.checks.len(), 6);
    }

    #[test]
    fn ffi_backup_flash_and_restore_stock_recovery_flow() {
        let handle = ObdEngineHandle::new();
        handle
            .connect_simulator_scenario(FfiSimScenario::HealthyCruise)
            .unwrap();

        // Flashing without a backup fails.
        let mut tuned = vec![0x77u8; 512];
        DemoOpenEcuProfile.fix_checksum(&mut tuned);
        assert!(handle.validate_calibration_image(tuned.clone()).valid);
        assert!(handle
            .flash_calibration_image(
                tuned.clone(),
                FfiTransportMedium::Simulator,
                13.2,
                0.0,
                0.0,
                10,
                0,
                true
            )
            .is_err());

        // Backup -> flash -> recovery restore.
        let backup = handle
            .backup_stock_rom(FfiTransportMedium::Simulator, 13.2, 0.0, 0.0, 10, 0, true)
            .unwrap();
        assert_eq!(backup.data.len(), 512);
        assert!(!backup.audit_log.is_empty());

        let flashed = handle
            .flash_calibration_image(
                tuned,
                FfiTransportMedium::Simulator,
                13.2,
                0.0,
                0.0,
                10,
                0,
                true,
            )
            .unwrap();
        assert_eq!(flashed.bytes_written, 512);
        assert_eq!(flashed.blocks_transferred, 4);

        let restored = handle
            .restore_stock_backup(FfiTransportMedium::Simulator, 13.2, 0.0, 0.0, 10, 0, true)
            .unwrap();
        assert_eq!(restored.bytes_written, 512);
    }

    #[test]
    fn ffi_resolves_honda_oem_dtc_overlay_and_french_localization() {
        let handle = ObdEngineHandle::new();
        handle.set_locale(FfiLocale::Fr);
        handle
            .connect_external(Box::new(MockFfiTransport {
                ecu: Mutex::new(
                    VirtualEcuTransport::with_scenario(SimScenario::HealthyCruise).with_dtcs(
                        vec![[0x12, 0x59], [0x03, 0x01]],
                        Vec::new(),
                        Vec::new(),
                    ),
                ),
            }))
            .unwrap();

        let dtcs = handle.scan_dtcs().unwrap();
        let vtec = dtcs.iter().find(|d| d.code == "P1259").unwrap();
        assert!(vtec.title.contains("VTEC"));

        let p0301 = dtcs.iter().find(|d| d.code == "P0301").unwrap();
        assert!(p0301.title.contains("cylindre 1"));

        handle.subscribe_pid(0x0C, FfiPollPriority::Fast);
        let live = handle.poll_once(0).unwrap();
        assert_eq!(live[0].plain_name, "Régime moteur");
    }

    #[test]
    fn ffi_exposes_oem_mode22_pids_full_module_scan_trip_and_link_stats() {
        let handle = ObdEngineHandle::new();
        // Connect with a VAG VIN to auto-select the VAG Mode 22 pack.
        handle
            .connect_external(Box::new(MockFfiTransport {
                ecu: Mutex::new(
                    VirtualEcuTransport::with_scenario(SimScenario::Cylinder1Misfire)
                        .with_vin("WVWZZZ1KZ6W123456"),
                ),
            }))
            .unwrap();

        assert_eq!(
            handle.current_oem_name().as_deref(),
            Some("VW / Audi / Skoda / Seat")
        );

        let vag_pids = handle.read_oem_pids(None).unwrap();
        assert_eq!(vag_pids.len(), 5);
        let oil = vag_pids.iter().find(|p| p.did == 0x2001).unwrap();
        assert!((oil.value - 95.0).abs() < 1e-6);

        let bmw_pids = handle.read_oem_pids(Some("bmw".to_string())).unwrap();
        assert_eq!(bmw_pids.len(), 5);
        assert!(bmw_pids.iter().any(|p| p.short_name == "BMW_VANOS_IN"));

        let modules = handle.scan_all_modules().unwrap();
        assert!(modules
            .iter()
            .any(|m| m.short_name == "ECM" && m.responding));
        assert!(modules
            .iter()
            .any(|m| m.short_name == "TCM" && m.dtcs.iter().any(|d| d.code == "P0700")));
        assert!(modules
            .iter()
            .any(|m| m.short_name == "ABS" && m.dtcs.iter().any(|d| d.code == "C0035")));

        handle.configure_trip(FfiTripConfig {
            fuel_type: FfiFuelType::Gasoline,
            fuel_price_per_liter: 1.8,
            engine_displacement_l: 2.0,
            volumetric_efficiency: 0.85,
        });
        handle.start_trip(0);
        let snap = handle.update_trip(4_000, 90.0, Some(15.0), None, None, Some(2200.0));
        assert!(snap.active);
        assert!(snap.distance_km > 0.09);
        assert!(snap.fuel_used_l > 0.0);

        handle.subscribe_pid(0x0C, FfiPollPriority::Fast);
        let _ = handle.poll_once(0).unwrap();
        let stats = handle.link_tuning_stats();
        assert!(stats.sample_count >= 1);
        assert_eq!(stats.recommended_batch_size, 6);
    }
}
