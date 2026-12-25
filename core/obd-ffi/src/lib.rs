//! High-level facade coordinating ELM327, adaptive scheduler, Smart Finder, and ring buffers.
//!
//! Exported cleanly to Android (Kotlin) and iOS (Swift) via UniFFI.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use obd_catalog::{
    all_guided_checks, describe_dtc_fallback, find_dtc, find_generic_dtc_title, find_pid,
    DtcSeverity,
};
use obd_elm327::{Elm327Driver, ElmError, ElmState, MAX_MODE01_BATCH_SIZE};
use obd_engine::{
    AdaptiveScheduler, PollPriority, Sample, TelemetryRingBuffer, Transport, TransportError,
};
use obd_protocol::{
    decode_dtcs, decode_mode01_stream, decode_mode02_pid, decode_mode06_results,
    decode_readiness_status, decode_supported_pids, decode_vin, extract_iso_tp_payload, DtcStatus,
    PidValue, ReadinessStatus,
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

pub struct OpenObdCore {
    driver: Elm327Driver,
    scheduler: AdaptiveScheduler,
    finder: SmartFinder,
    history: HashMap<u8, TelemetryRingBuffer>,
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
            transport: None,
            ring_capacity: DEFAULT_RING_CAPACITY,
        }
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

        for cmd in self.driver.init_sequence() {
            let _ = t.send_command(cmd).map_err(|e| {
                self.driver.set_state(ElmState::Error);
                e.to_string()
            })?;
        }
        self.driver.set_state(ElmState::Ready);

        // Best-effort VIN read for automatic vehicle profile matching.
        let vin = self.read_vin().unwrap_or_else(|_| "UNKNOWN".to_string());
        Ok(vin)
    }

    pub fn disconnect(&mut self) {
        self.transport = None;
        self.driver.set_state(ElmState::Disconnected);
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

    /// Polls one prioritized batch of due Mode 01 PIDs and appends readings to ring buffers.
    ///
    /// Automatically disables batching and retries PIDs individually if a clone ELM327 adapter
    /// rejects a multi-PID CAN request.
    pub fn poll_once(&mut self, now_ms: u64) -> Result<Vec<LiveReading>, String> {
        let batch = self.scheduler.next_due_batch(now_ms, MAX_MODE01_BATCH_SIZE);
        if batch.is_empty() {
            return Ok(Vec::new());
        }

        let use_batch = batch.len() > 1 && self.driver.capabilities().supports_batching;
        if use_batch {
            match self.poll_pids(&batch, now_ms) {
                Ok(readings) => {
                    self.scheduler.mark_polled(&batch, now_ms);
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
        Ok(readings)
    }

    fn poll_pids(&mut self, pids: &[u8], now_ms: u64) -> Result<Vec<LiveReading>, ElmError> {
        let cmd = self.driver.build_pid_request(pids);
        let raw = self
            .transport
            .as_mut()
            .ok_or_else(|| ElmError::InvalidResponse("not connected".to_string()))?
            .send_command(&cmd)
            .map_err(|e| ElmError::InvalidResponse(e.to_string()))?;

        let lines = self.driver.parse_response(&raw)?;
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
                    Some(spec) => (spec.short_name.to_string(), spec.plain_name.to_string()),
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
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title: spec.title.to_string(),
                        plain_explanation: spec.plain_explanation.to_string(),
                        likely_causes: spec
                            .likely_causes
                            .iter()
                            .map(|s| (*s).to_string())
                            .collect(),
                        severity: spec.severity,
                        related_pids: spec.related_pids.to_vec(),
                    });
                } else if let Some(generic_title) = find_generic_dtc_title(&dtc.code) {
                    let (_, fallback_explanation) = describe_dtc_fallback(&dtc.code);
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title: generic_title.to_string(),
                        plain_explanation: fallback_explanation,
                        likely_causes: Vec::new(),
                        severity: DtcSeverity::Warning,
                        related_pids: Vec::new(),
                    });
                } else {
                    let (title, explanation) = describe_dtc_fallback(&dtc.code);
                    reports.push(DtcReport {
                        code: dtc.code,
                        status: dtc.status,
                        title,
                        plain_explanation: explanation,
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
}

impl From<FfiSimScenario> for SimScenario {
    fn from(s: FfiSimScenario) -> Self {
        match s {
            FfiSimScenario::HealthyCruise => SimScenario::HealthyCruise,
            FfiSimScenario::Overheating => SimScenario::Overheating,
            FfiSimScenario::Cylinder1Misfire => SimScenario::Cylinder1Misfire,
            FfiSimScenario::WeakAlternator => SimScenario::WeakAlternator,
            FfiSimScenario::LeanFuelTrim => SimScenario::LeanFuelTrim,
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
}
