//! Built-in Virtual ECU ELM327 simulator for offline development and automated tests.

use std::collections::HashMap;

use obd_engine::{
    DemoOpenEcuProfile, EcuTargetProfile, Transport, TransportError, DEMO_ERASE_ROUTINE_ID,
    DEMO_FLASH_SIZE_BYTES, DEMO_FLASH_START_ADDR,
};
use obd_protocol::{parse_hex_bytes, uds_did, uds_sid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UdsTransferState {
    Idle,
    Downloading { offset: usize, remaining: usize },
    Uploading { offset: usize, remaining: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimScenario {
    HealthyCruise,
    Overheating,
    Cylinder1Misfire,
    WeakAlternator,
    LeanFuelTrim,
    WotPull,
    Stage1Boost,
}

const SUPPORTED_MODE01_PIDS: &[u8] = &[
    0x01, 0x04, 0x05, 0x06, 0x07, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x1F, 0x20, 0x21, 0x23,
    0x2C, 0x2F, 0x31, 0x33, 0x3C, 0x40, 0x42, 0x43, 0x44, 0x46, 0x5C,
];

#[derive(Debug, Clone)]
pub struct VirtualEcuTransport {
    tick: u64,
    vin: String,
    scenario: SimScenario,
    active_can_header: u16,
    active_dtcs: Vec<[u8; 2]>,
    pending_dtcs: Vec<[u8; 2]>,
    permanent_dtcs: Vec<[u8; 2]>,
    coolant_base_c: f64,
    voltage_v: f64,
    stft_base_pct: f64,
    ltft_base_pct: f64,
    uds_session: u8,
    uds_security_unlocked: bool,
    uds_pending_seed: Option<[u8; 4]>,
    uds_dids: HashMap<u16, Vec<u8>>,
    uds_flash_mem: Vec<u8>,
    uds_transfer: UdsTransferState,
}

impl Default for VirtualEcuTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualEcuTransport {
    /// Creates a simulated ECU with realistic cruising telemetry and sample DTCs (`P0301`, `P0420`).
    pub fn new() -> Self {
        Self::with_scenario(SimScenario::Cylinder1Misfire)
    }

    pub fn with_scenario(scenario: SimScenario) -> Self {
        let vin = "1HGCM82633A004352".to_string();
        let mut uds_dids = HashMap::new();
        uds_dids.insert(uds_did::BOOT_SOFTWARE_ID, b"BOOT-OPENOBD-1.0".to_vec());
        uds_dids.insert(uds_did::APP_SOFTWARE_ID, b"ECU-SW-2026.04".to_vec());
        uds_dids.insert(uds_did::CALIBRATION_ID, b"CAL-STG0-STOCK01".to_vec());
        uds_dids.insert(uds_did::VIN, vin.as_bytes().to_vec());
        uds_dids.insert(uds_did::ECU_HARDWARE_NUMBER, b"HW-BOSCH-MED17-SIM".to_vec());
        uds_dids.insert(uds_did::ECU_SOFTWARE_NUMBER, b"SW-01A2B3C4".to_vec());
        uds_dids.insert(uds_did::FLASH_COUNTER, vec![0x00, 0x01]);
        uds_dids.insert(0x0100, vec![0x01]);

        // Pre-populate OEM Mode 0x22 DIDs for VAG, BMW, Toyota, and GM packs.
        // VAG (0x2001..=0x2005)
        uds_dids.insert(0x2001, vec![145]); // 95 °C oil temp
        uds_dids.insert(0x2002, vec![0x05, 0xDC]); // 15.00 g DPF soot
        uds_dids.insert(0x2003, vec![122]); // 82 °C DSG fluid
        uds_dids.insert(0x2004, (-15i16).to_be_bytes().to_vec()); // -1.5° knock retard
        uds_dids.insert(0x2005, 1450u16.to_be_bytes().to_vec()); // 145.0 kPa boost spec
                                                                 // BMW (0x2101..=0x2105)
        uds_dids.insert(0x2101, vec![146]); // 98 °C oil temp
        uds_dids.insert(0x2102, 240u16.to_be_bytes().to_vec()); // 12.0 g DPF soot
        uds_dids.insert(0x2103, vec![118]); // 78 °C ZF ATF temp
        uds_dids.insert(0x2104, 180i16.to_be_bytes().to_vec()); // 18.0° VANOS intake
        uds_dids.insert(0x2105, vec![176]); // 88.0% 12V battery SoC
                                            // Toyota (0x2201..=0x2205)
        uds_dids.insert(0x2201, vec![133]); // 93 °C oil temp
        uds_dids.insert(0x2202, vec![70]); // 28.0% DPF soot
        uds_dids.insert(0x2203, 1210u16.to_be_bytes().to_vec()); // 81.0 °C ATF pan temp
        uds_dids.insert(0x2204, vec![128]); // 64.0% HV battery SoC
        uds_dids.insert(0x2205, 140i16.to_be_bytes().to_vec()); // 14.0° VVT-i advance
                                                                // GM (0x2301..=0x2305)
        uds_dids.insert(0x2301, vec![136]); // 96 °C oil temp
        uds_dids.insert(0x2302, 165u16.to_be_bytes().to_vec()); // 16.5 g DPF soot
        uds_dids.insert(0x2303, vec![119]); // 79 °C trans fluid temp
        uds_dids.insert(0x2304, vec![184]); // ~72.2% oil life
        uds_dids.insert(0x2305, vec![78]); // 312 kPa oil pressure

        let mut uds_flash_mem: Vec<u8> = (0..DEMO_FLASH_SIZE_BYTES)
            .map(|i| (i & 0xFF) as u8)
            .collect();
        DemoOpenEcuProfile.fix_checksum(&mut uds_flash_mem);

        let mut ecu = Self {
            tick: 0,
            vin,
            scenario,
            active_can_header: 0x7DF,
            active_dtcs: Vec::new(),
            pending_dtcs: Vec::new(),
            permanent_dtcs: Vec::new(),
            coolant_base_c: 92.0,
            voltage_v: 14.1,
            stft_base_pct: 0.0,
            ltft_base_pct: 3.5,
            uds_session: 0x01,
            uds_security_unlocked: false,
            uds_pending_seed: None,
            uds_dids,
            uds_flash_mem,
            uds_transfer: UdsTransferState::Idle,
        };
        ecu.set_scenario(scenario);
        ecu
    }

    pub fn scenario(&self) -> SimScenario {
        self.scenario
    }

    pub fn set_scenario(&mut self, scenario: SimScenario) {
        self.scenario = scenario;
        match scenario {
            SimScenario::HealthyCruise => {
                self.active_dtcs = Vec::new();
                self.pending_dtcs = Vec::new();
                self.permanent_dtcs = Vec::new();
                self.coolant_base_c = 90.0;
                self.voltage_v = 14.2;
                self.stft_base_pct = 0.5;
                self.ltft_base_pct = 1.8;
            }
            SimScenario::Overheating => {
                self.active_dtcs = vec![[0x02, 0x17]]; // P0217
                self.pending_dtcs = vec![[0x01, 0x18]]; // P0118
                self.permanent_dtcs = vec![[0x02, 0x17]];
                self.coolant_base_c = 112.0;
                self.voltage_v = 13.8;
                self.stft_base_pct = -1.5;
                self.ltft_base_pct = 2.0;
            }
            SimScenario::Cylinder1Misfire => {
                self.active_dtcs = vec![[0x03, 0x01], [0x04, 0x20]]; // P0301, P0420
                self.pending_dtcs = vec![[0x01, 0x71]]; // P0171
                self.permanent_dtcs = vec![[0x03, 0x01]];
                self.coolant_base_c = 92.0;
                self.voltage_v = 14.1;
                self.stft_base_pct = 0.0;
                self.ltft_base_pct = 3.5;
            }
            SimScenario::WeakAlternator => {
                self.active_dtcs = vec![[0x05, 0x62]]; // P0562
                self.pending_dtcs = vec![[0xC1, 0x00]]; // U0100
                self.permanent_dtcs = Vec::new();
                self.coolant_base_c = 88.0;
                self.voltage_v = 11.7;
                self.stft_base_pct = 1.0;
                self.ltft_base_pct = 2.5;
            }
            SimScenario::LeanFuelTrim => {
                self.active_dtcs = vec![[0x01, 0x71]]; // P0171
                self.pending_dtcs = vec![[0x01, 0x74]]; // P0174
                self.permanent_dtcs = vec![[0x01, 0x71]];
                self.coolant_base_c = 94.0;
                self.voltage_v = 14.0;
                self.stft_base_pct = 18.0;
                self.ltft_base_pct = 19.5;
            }
            SimScenario::WotPull | SimScenario::Stage1Boost => {
                self.active_dtcs = Vec::new();
                self.pending_dtcs = Vec::new();
                self.permanent_dtcs = Vec::new();
                self.coolant_base_c = 90.0;
                self.voltage_v = 14.2;
                self.stft_base_pct = 0.5;
                self.ltft_base_pct = 1.2;
            }
        }
    }

    pub fn with_dtcs(
        mut self,
        active: Vec<[u8; 2]>,
        pending: Vec<[u8; 2]>,
        permanent: Vec<[u8; 2]>,
    ) -> Self {
        self.active_dtcs = active;
        self.pending_dtcs = pending;
        self.permanent_dtcs = permanent;
        self
    }

    pub fn with_vin(mut self, vin: impl Into<String>) -> Self {
        let vin = vin.into();
        self.uds_dids.insert(uds_did::VIN, vin.as_bytes().to_vec());
        self.vin = vin;
        self
    }

    fn encode_supported_bitmask(base_pid: u8) -> String {
        let mut bytes = [0u8; 4];
        for &pid in SUPPORTED_MODE01_PIDS {
            if pid > base_pid && pid <= base_pid.saturating_add(32) {
                let idx = (pid - base_pid - 1) as usize;
                bytes[idx / 8] |= 1 << (7 - (idx % 8));
            }
        }
        format!(
            "{base_pid:02X}{:02X}{:02X}{:02X}{:02X}",
            bytes[0], bytes[1], bytes[2], bytes[3]
        )
    }

    fn encode_readiness(&self) -> String {
        let count = (self.active_dtcs.len() as u8).min(127);
        let mil = if count > 0 { 0x80 } else { 0x00 };
        let a = mil | count;
        // Spark ignition; Misfire + Fuel + Components supported (0x07).
        // If active DTCs exist, Fuel monitor shows incomplete (0x20).
        let b = if count > 0 { 0x27 } else { 0x07 };
        // Non-continuous supported: Catalyst (0), Evap (2), O2 Sensor (5), O2 Heater (6), EGR (7) = 0xE5
        let c = 0xE5;
        // Incomplete: Catalyst (0) when active DTCs exist, else all complete (0x00)
        let d = if count > 0 { 0x01 } else { 0x00 };
        format!("01{a:02X}{b:02X}{c:02X}{d:02X}")
    }

    fn wot_pull_override(&self, pid: u8) -> Option<String> {
        let stage1 = matches!(self.scenario, SimScenario::Stage1Boost);
        let cycle = self.tick % 24;
        let (
            load,
            map_kpa,
            rpm,
            speed_kmh,
            timing_deg,
            maf_gs,
            throttle_pct,
            fuel_rail_kpa,
            lambda,
        ): (f64, f64, f64, f64, f64, f64, f64, f64, f64) = if cycle <= 3 {
            (35.0, 55.0, 2200.0, 40.0, 18.0, 18.0, 15.0, 4500.0, 1.00)
        } else if cycle <= 17 {
            let progress = (cycle - 4) as f64 / 13.0;
            if stage1 {
                (
                    96.0,
                    125.0 + 110.0 * progress,
                    2800.0 + 3600.0 * progress,
                    45.0 + 140.0 * progress,
                    13.0 + 6.0 * progress,
                    55.0 + 190.0 * progress,
                    98.0,
                    9000.0 + 7500.0 * progress,
                    0.81,
                )
            } else {
                (
                    96.0,
                    115.0 + 70.0 * progress,
                    2800.0 + 3600.0 * progress,
                    45.0 + 120.0 * progress,
                    11.0 + 5.0 * progress,
                    45.0 + 150.0 * progress,
                    98.0,
                    8000.0 + 6000.0 * progress,
                    0.84,
                )
            }
        } else {
            let coast = (cycle - 18) as f64 / 5.0;
            let peak_spd = if stage1 { 185.0 } else { 165.0 };
            (
                12.0,
                32.0,
                6000.0 - 2600.0 * coast,
                peak_spd - 45.0 * coast,
                22.0,
                12.0,
                4.0,
                4200.0,
                1.05,
            )
        };

        match pid {
            0x04 => {
                let a = (load * 255.0 / 100.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("04{a:02X}"))
            }
            0x0B => {
                let a = map_kpa.round().clamp(0.0, 255.0) as u8;
                Some(format!("0B{a:02X}"))
            }
            0x0C => {
                let raw = (rpm * 4.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("0C{raw:04X}"))
            }
            0x0D => {
                let a = speed_kmh.round().clamp(0.0, 255.0) as u8;
                Some(format!("0D{a:02X}"))
            }
            0x0E => {
                let a = ((timing_deg + 64.0) * 2.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("0E{a:02X}"))
            }
            0x10 => {
                let raw = (maf_gs * 100.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("10{raw:04X}"))
            }
            0x11 => {
                let a = (throttle_pct * 255.0 / 100.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("11{a:02X}"))
            }
            0x23 => {
                let raw = (fuel_rail_kpa / 10.0).round().clamp(0.0, 6553.0) as u16;
                Some(format!("23{raw:04X}"))
            }
            0x44 => {
                let raw = (lambda * 65536.0 / 2.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("44{raw:04X}"))
            }
            _ => None,
        }
    }

    fn encode_mode01_pid(&self, pid: u8) -> Option<String> {
        if matches!(
            self.scenario,
            SimScenario::WotPull | SimScenario::Stage1Boost
        ) {
            if let Some(val) = self.wot_pull_override(pid) {
                return Some(val);
            }
        }
        let phase = (self.tick as f64) * 0.25;
        let wave = phase.sin();
        match pid {
            0x00 | 0x20 | 0x40 => Some(Self::encode_supported_bitmask(pid)),
            0x01 => Some(self.encode_readiness()),
            0x04 => {
                // Engine load %
                let v = (38.0 + 18.0 * wave).clamp(0.0, 100.0);
                let a = (v * 255.0 / 100.0).round() as u8;
                Some(format!("04{a:02X}"))
            }
            0x05 => {
                // Coolant temp °C
                let v = (self.coolant_base_c + 4.0 * wave).clamp(-40.0, 215.0);
                let a = (v + 40.0).round() as u8;
                Some(format!("05{a:02X}"))
            }
            0x06 => {
                // Short-term fuel trim %
                let v = (self.stft_base_pct + 2.5 * wave).clamp(-100.0, 99.2);
                let a = ((v * 128.0 / 100.0) + 128.0).round() as u8;
                Some(format!("06{a:02X}"))
            }
            0x07 => {
                // Long-term fuel trim %
                let v = (self.ltft_base_pct + 1.0 * wave).clamp(-100.0, 99.2);
                let a = ((v * 128.0 / 100.0) + 128.0).round() as u8;
                Some(format!("07{a:02X}"))
            }
            0x0B => {
                // MAP kPa
                let a = (48.0 + 16.0 * wave).round().clamp(0.0, 255.0) as u8;
                Some(format!("0B{a:02X}"))
            }
            0x0C => {
                // RPM
                let rpm = (1850.0 + 650.0 * wave).clamp(700.0, 6200.0);
                let raw = (rpm * 4.0).round() as u16;
                Some(format!("0C{raw:04X}"))
            }
            0x0D => {
                // Speed km/h
                let spd = (68.0 + 22.0 * wave).round().clamp(0.0, 220.0) as u8;
                Some(format!("0D{spd:02X}"))
            }
            0x0E => {
                // Timing advance °
                let deg = (16.0 + 5.0 * wave).clamp(-64.0, 63.5);
                let a = ((deg + 64.0) * 2.0).round() as u8;
                Some(format!("0E{a:02X}"))
            }
            0x0F => {
                // Intake air temp °C
                let c = (31.0 + 3.0 * wave).clamp(-40.0, 215.0);
                let a = (c + 40.0).round() as u8;
                Some(format!("0F{a:02X}"))
            }
            0x10 => {
                // MAF g/s
                let maf = (18.4 + 6.5 * wave).clamp(0.0, 655.0);
                let raw = (maf * 100.0).round() as u16;
                Some(format!("10{raw:04X}"))
            }
            0x11 => {
                // Throttle %
                let thr = (24.0 + 14.0 * wave).clamp(0.0, 100.0);
                let a = (thr * 255.0 / 100.0).round() as u8;
                Some(format!("11{a:02X}"))
            }
            0x1F => {
                // Engine run time since start (s)
                let secs = (420u16).wrapping_add((self.tick / 4) as u16);
                Some(format!("1F{secs:04X}"))
            }
            0x21 => {
                // Distance traveled with MIL on (km)
                let km = if self.active_dtcs.is_empty() {
                    0u16
                } else {
                    42u16
                };
                Some(format!("21{km:04X}"))
            }
            0x23 => {
                // Fuel rail gauge pressure (kPa) = raw * 10
                let raw = (350.0 + 25.0 * wave).round().clamp(0.0, 6553.0) as u16;
                Some(format!("23{raw:04X}"))
            }
            0x2C => {
                // Commanded EGR (%)
                let egr = (18.0 + 8.0 * wave).clamp(0.0, 100.0);
                let a = (egr * 255.0 / 100.0).round() as u8;
                Some(format!("2C{a:02X}"))
            }
            0x2F => {
                // Fuel level %
                let fuel = 62.0_f64;
                let a = (fuel * 255.0 / 100.0).round() as u8;
                Some(format!("2F{a:02X}"))
            }
            0x31 => Some("3104D2".to_string()), // 1234 km since codes cleared
            0x33 => Some("3365".to_string()),   // 101 kPa
            0x3C => {
                // Catalyst temp B1S1 (°C) = raw / 10 - 40
                let c = (480.0 + 40.0 * wave).clamp(-40.0, 6513.5);
                let raw = ((c + 40.0) * 10.0).round() as u16;
                Some(format!("3C{raw:04X}"))
            }
            0x42 => {
                // Control module voltage V
                let v = (self.voltage_v + 0.15 * wave).clamp(0.0, 65.535);
                let raw = (v * 1000.0).round() as u16;
                Some(format!("42{raw:04X}"))
            }
            0x43 => {
                // Absolute load %
                let load = (45.0 + 18.0 * wave).clamp(0.0, 25700.0);
                let raw = (load * 255.0 / 100.0).round() as u16;
                Some(format!("43{raw:04X}"))
            }
            0x44 => {
                // Commanded equivalence ratio (lambda) = raw * 2 / 65536
                let lambda = (1.0 + 0.02 * wave).clamp(0.5, 1.999);
                let raw = (lambda * 65536.0 / 2.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("44{raw:04X}"))
            }
            0x46 => Some("463E".to_string()), // 22 °C ambient
            0x5C => {
                // Engine oil temp °C
                let c = (self.coolant_base_c + 6.0 + 2.0 * wave).clamp(-40.0, 215.0);
                let a = (c + 40.0).round() as u8;
                Some(format!("5C{a:02X}"))
            }
            _ => None,
        }
    }

    fn format_dtc_response(resp_mode: u8, dtcs: &[[u8; 2]]) -> String {
        let mut out = format!("{resp_mode:02X}{:02X}", dtcs.len() as u8);
        for [b1, b2] in dtcs {
            out.push_str(&format!("{b1:02X}{b2:02X}"));
        }
        format!("{out}\r>")
    }

    fn handle_mode02(&self, cmd: &str) -> String {
        let pid = &cmd[2..4];
        match pid {
            "02" => {
                let [b1, b2] = self.active_dtcs.first().copied().unwrap_or([0x00, 0x00]);
                format!("420200{b1:02X}{b2:02X}\r>")
            }
            "05" => {
                let a = (self.coolant_base_c + 40.0).round().clamp(0.0, 255.0) as u8;
                format!("420500{a:02X}\r>")
            }
            "0C" => {
                let raw = (2100.0_f64 * 4.0).round() as u16;
                format!("420C00{raw:04X}\r>")
            }
            "0D" => "420D0044\r>".to_string(),
            _ => "NO DATA\r>".to_string(),
        }
    }

    fn handle_mode06(&self, cmd: &str) -> String {
        let mid = &cmd[2..4];
        let misfire = matches!(self.scenario, SimScenario::Cylinder1Misfire);
        let record = |m: u8, tid: u8, uas: u8, val: u16, min: u16, max: u16| {
            format!("46{m:02X}{tid:02X}{uas:02X}{val:04X}{min:04X}{max:04X}\r>")
        };
        match mid {
            // O2 Sensor Bank 1 Sensor 1
            "01" => record(0x01, 0x01, 0x0A, 480, 150, 850),
            // Catalyst Monitor Bank 1 (failing margin in misfire scenario)
            "21" => {
                let val = if misfire { 280 } else { 780 };
                record(0x21, 0x80, 0x0A, val, 400, 1000)
            }
            // Misfire Cylinder 1 EWMA / Current Drive Cycle
            "A2" => {
                let val = if misfire { 42 } else { 0 };
                record(0xA2, 0x0B, 0x24, val, 0, 10)
            }
            // Misfire Cylinder 2
            "A3" => record(0xA3, 0x0B, 0x24, 0, 0, 10),
            _ => "NO DATA\r>".to_string(),
        }
    }
    fn fmt_hex_resp(bytes: &[u8]) -> String {
        let mut s = String::with_capacity(bytes.len() * 2 + 2);
        for b in bytes {
            s.push_str(&format!("{b:02X}"));
        }
        s.push_str("\r>");
        s
    }

    fn handle_uds(&mut self, req: &[u8]) -> String {
        let sid = req[0];
        let nrc = |s: u8, code: u8| Self::fmt_hex_resp(&[uds_sid::NEGATIVE_RESPONSE, s, code]);

        // Route TesterPresent (0x3E) and ReadDTCInformation (0x19) by addressed CAN ECU header.
        if matches!(sid, uds_sid::TESTER_PRESENT | uds_sid::READ_DTC_INFORMATION) {
            match self.active_can_header {
                0x7DF | 0x7E0 => {}
                0x7E1 => {
                    // TCM
                    if sid == uds_sid::TESTER_PRESENT {
                        return if req.get(1).copied().unwrap_or(0) & 0x80 != 0 {
                            "NO DATA\r>".to_string()
                        } else {
                            "7E00\r>".to_string()
                        };
                    }
                    if req.len() < 3 || req[1] != 0x02 {
                        return nrc(sid, 0x12);
                    }
                    let mask = req[2];
                    let mut resp = vec![0x59, 0x02, 0xFF];
                    if !matches!(self.scenario, SimScenario::HealthyCruise) && (0x08 & mask) != 0 {
                        resp.extend_from_slice(&[0x07, 0x00, 0x00, 0x08]); // P0700
                    }
                    return Self::fmt_hex_resp(&resp);
                }
                0x7E2 => {
                    // ABS / ESP
                    if sid == uds_sid::TESTER_PRESENT {
                        return if req.get(1).copied().unwrap_or(0) & 0x80 != 0 {
                            "NO DATA\r>".to_string()
                        } else {
                            "7E00\r>".to_string()
                        };
                    }
                    if req.len() < 3 || req[1] != 0x02 {
                        return nrc(sid, 0x12);
                    }
                    let mask = req[2];
                    let mut resp = vec![0x59, 0x02, 0xFF];
                    if matches!(
                        self.scenario,
                        SimScenario::Cylinder1Misfire | SimScenario::WeakAlternator
                    ) && (0x08 & mask) != 0
                    {
                        resp.extend_from_slice(&[0x40, 0x35, 0x00, 0x08]); // C0035
                    }
                    return Self::fmt_hex_resp(&resp);
                }
                0x760 => {
                    // BCM (healthy)
                    if sid == uds_sid::TESTER_PRESENT {
                        return if req.get(1).copied().unwrap_or(0) & 0x80 != 0 {
                            "NO DATA\r>".to_string()
                        } else {
                            "7E00\r>".to_string()
                        };
                    }
                    if req.len() < 3 || req[1] != 0x02 {
                        return nrc(sid, 0x12);
                    }
                    return Self::fmt_hex_resp(&[0x59, 0x02, 0xFF]);
                }
                _ => return "NO DATA\r>".to_string(),
            }
        }

        match sid {
            uds_sid::DIAGNOSTIC_SESSION_CONTROL => {
                if req.len() < 2 {
                    return nrc(sid, 0x13);
                }
                let target = req[1];
                if !matches!(target, 0x01..=0x03) {
                    return nrc(sid, 0x12);
                }
                self.uds_session = target;
                if target == 0x01 {
                    self.uds_security_unlocked = false;
                    self.uds_pending_seed = None;
                }
                Self::fmt_hex_resp(&[0x50, target, 0x00, 0x32, 0x01, 0xF4])
            }
            uds_sid::ECU_RESET => {
                if req.len() < 2 {
                    return nrc(sid, 0x13);
                }
                let reset_type = req[1];
                if !matches!(reset_type, 0x01..=0x03) {
                    return nrc(sid, 0x12);
                }
                self.uds_session = 0x01;
                self.uds_security_unlocked = false;
                self.uds_pending_seed = None;
                Self::fmt_hex_resp(&[0x51, reset_type])
            }
            uds_sid::TESTER_PRESENT => {
                if req.len() < 2 {
                    return nrc(sid, 0x13);
                }
                if req[1] & 0x80 != 0 {
                    "NO DATA\r>".to_string()
                } else {
                    "7E00\r>".to_string()
                }
            }
            uds_sid::READ_DATA_BY_IDENTIFIER => {
                if req.len() < 3 {
                    return nrc(sid, 0x13);
                }
                let did = u16::from_be_bytes([req[1], req[2]]);
                let Some(val) = self.uds_dids.get(&did) else {
                    return nrc(sid, 0x31);
                };
                let mut resp = vec![0x62, req[1], req[2]];
                resp.extend_from_slice(val);
                Self::fmt_hex_resp(&resp)
            }
            uds_sid::SECURITY_ACCESS => {
                if !matches!(self.uds_session, 0x02 | 0x03) {
                    return nrc(sid, 0x7F);
                }
                if req.len() < 2 {
                    return nrc(sid, 0x13);
                }
                let subfn = req[1];
                if subfn % 2 == 1 {
                    if self.uds_security_unlocked {
                        return Self::fmt_hex_resp(&[0x67, subfn, 0x00, 0x00, 0x00, 0x00]);
                    }
                    let seed = [0x12, 0x34, 0x56, 0x78];
                    self.uds_pending_seed = Some(seed);
                    Self::fmt_hex_resp(&[0x67, subfn, seed[0], seed[1], seed[2], seed[3]])
                } else {
                    let Some(seed) = self.uds_pending_seed else {
                        return nrc(sid, 0x24);
                    };
                    if req.len() < 2 + seed.len() {
                        return nrc(sid, 0x13);
                    }
                    let expected: Vec<u8> = seed.iter().map(|b| b ^ 0xA5).collect();
                    if req[2..2 + seed.len()] == expected[..] {
                        self.uds_security_unlocked = true;
                        self.uds_pending_seed = None;
                        Self::fmt_hex_resp(&[0x67, subfn])
                    } else {
                        nrc(sid, 0x35)
                    }
                }
            }
            uds_sid::WRITE_DATA_BY_IDENTIFIER => {
                if !self.uds_security_unlocked {
                    return nrc(sid, 0x33);
                }
                if req.len() < 4 {
                    return nrc(sid, 0x13);
                }
                let did = u16::from_be_bytes([req[1], req[2]]);
                self.uds_dids.insert(did, req[3..].to_vec());
                Self::fmt_hex_resp(&[0x6E, req[1], req[2]])
            }
            uds_sid::ROUTINE_CONTROL => {
                if !matches!(self.uds_session, 0x02 | 0x03) {
                    return nrc(sid, 0x7F);
                }
                if req.len() < 4 {
                    return nrc(sid, 0x13);
                }
                let ctrl = req[1];
                let rid = u16::from_be_bytes([req[2], req[3]]);
                if matches!(rid, 0x0201..=0x0203) {
                    Self::fmt_hex_resp(&[0x71, ctrl, req[2], req[3], 0x00])
                } else if rid == DEMO_ERASE_ROUTINE_ID {
                    if !self.uds_security_unlocked {
                        return nrc(sid, 0x33);
                    }
                    self.uds_flash_mem.fill(0xFF);
                    let counter = self
                        .uds_dids
                        .get(&uds_did::FLASH_COUNTER)
                        .and_then(|b| {
                            if b.len() >= 2 {
                                Some(u16::from_be_bytes([b[0], b[1]]))
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0)
                        .saturating_add(1);
                    self.uds_dids
                        .insert(uds_did::FLASH_COUNTER, counter.to_be_bytes().to_vec());
                    Self::fmt_hex_resp(&[0x71, ctrl, req[2], req[3], 0x00])
                } else {
                    nrc(sid, 0x31)
                }
            }
            uds_sid::REQUEST_DOWNLOAD | uds_sid::REQUEST_UPLOAD => {
                if !self.uds_security_unlocked {
                    return nrc(sid, 0x33);
                }
                if req.len() < 11 || req[2] != 0x44 {
                    return nrc(sid, 0x13);
                }
                let addr = u32::from_be_bytes([req[3], req[4], req[5], req[6]]);
                let size = u32::from_be_bytes([req[7], req[8], req[9], req[10]]);
                if addr != DEMO_FLASH_START_ADDR || size != DEMO_FLASH_SIZE_BYTES {
                    return nrc(sid, 0x31);
                }
                if sid == uds_sid::REQUEST_DOWNLOAD {
                    self.uds_transfer = UdsTransferState::Downloading {
                        offset: 0,
                        remaining: size as usize,
                    };
                    // Max block length 130 bytes (2 header + 128 payload).
                    Self::fmt_hex_resp(&[0x74, 0x20, 0x00, 0x82])
                } else {
                    self.uds_transfer = UdsTransferState::Uploading {
                        offset: 0,
                        remaining: size as usize,
                    };
                    Self::fmt_hex_resp(&[0x75, 0x20, 0x00, 0x82])
                }
            }
            uds_sid::TRANSFER_DATA => {
                if req.len() < 2 {
                    return nrc(sid, 0x13);
                }
                let seq = req[1];
                match self.uds_transfer {
                    UdsTransferState::Downloading { offset, remaining } => {
                        let data = &req[2..];
                        if data.len() > remaining {
                            return nrc(sid, 0x31);
                        }
                        self.uds_flash_mem[offset..offset + data.len()].copy_from_slice(data);
                        self.uds_transfer = UdsTransferState::Downloading {
                            offset: offset + data.len(),
                            remaining: remaining - data.len(),
                        };
                        Self::fmt_hex_resp(&[0x76, seq])
                    }
                    UdsTransferState::Uploading { offset, remaining } => {
                        let chunk_len = remaining.min(128);
                        if chunk_len == 0 {
                            return nrc(sid, 0x24);
                        }
                        let mut resp = vec![0x76, seq];
                        resp.extend_from_slice(&self.uds_flash_mem[offset..offset + chunk_len]);
                        self.uds_transfer = UdsTransferState::Uploading {
                            offset: offset + chunk_len,
                            remaining: remaining - chunk_len,
                        };
                        Self::fmt_hex_resp(&resp)
                    }
                    UdsTransferState::Idle => nrc(sid, 0x24),
                }
            }
            uds_sid::REQUEST_TRANSFER_EXIT => {
                if self.uds_transfer == UdsTransferState::Idle {
                    return nrc(sid, 0x24);
                }
                self.uds_transfer = UdsTransferState::Idle;
                Self::fmt_hex_resp(&[0x77, 0x00])
            }
            uds_sid::READ_DTC_INFORMATION => {
                if req.len() < 3 || req[1] != 0x02 {
                    return nrc(sid, 0x12);
                }
                let mask = req[2];
                let mut resp = vec![0x59, 0x02, 0xFF];
                for &[b1, b2] in &self.active_dtcs {
                    if (0x08 & mask) != 0 {
                        resp.extend_from_slice(&[b1, b2, 0x00, 0x08]);
                    }
                }
                for &[b1, b2] in &self.pending_dtcs {
                    if (0x04 & mask) != 0 {
                        resp.extend_from_slice(&[b1, b2, 0x00, 0x04]);
                    }
                }
                Self::fmt_hex_resp(&resp)
            }
            _ => "?\r>".to_string(),
        }
    }
}

impl Transport for VirtualEcuTransport {
    fn send_command(&mut self, cmd: &str) -> Result<String, TransportError> {
        let raw_trimmed = cmd.trim().to_ascii_uppercase();
        // Support STN11xx direct transmit: `STPX d:<hex>, r:1`
        if let Some(rest) = raw_trimmed.strip_prefix("STPX") {
            if let Some(after_d) = rest.trim().strip_prefix("D:") {
                let payload = after_d.split(',').next().unwrap_or("").trim();
                return self.send_command(payload);
            }
        }

        let cleaned = raw_trimmed.replace(' ', "");
        self.tick = self.tick.wrapping_add(1);

        if let Some(hex) = cleaned.strip_prefix("ATSH") {
            if let Ok(hdr) = u16::from_str_radix(hex, 16) {
                self.active_can_header = hdr;
                return Ok("OK\r>".to_string());
            }
        }

        match cleaned.as_str() {
            "ATZ" => {
                self.active_can_header = 0x7DF;
                Ok("ELM327 v2.3 (OpenOBD Virtual ECU)\r>".to_string())
            }
            "ATE0" | "ATL0" | "ATS0" | "ATH0" | "ATCAF1" | "ATSP0" | "ATAT0" | "ATAT1"
            | "ATAT2" => Ok("OK\r>".to_string()),
            c if c.starts_with("ATST") || c.starts_with("STBR") || c.starts_with("STPT") => {
                Ok("OK\r>".to_string())
            }
            "STI" => Ok("?\r>".to_string()),
            "ATRV" => Ok(format!("{:.1}V\r>", self.voltage_v)),
            "ATDPN" => Ok("A6\r>".to_string()),
            "03" => Ok(Self::format_dtc_response(0x43, &self.active_dtcs)),
            "07" => Ok(Self::format_dtc_response(0x47, &self.pending_dtcs)),
            "0A" => Ok(Self::format_dtc_response(0x4A, &self.permanent_dtcs)),
            "04" => {
                self.active_dtcs.clear();
                self.pending_dtcs.clear();
                Ok("44\r>".to_string())
            }
            "0902" => {
                let mut hex = String::from("490201");
                for b in self.vin.as_bytes() {
                    hex.push_str(&format!("{b:02X}"));
                }
                Ok(format!("{hex}\r>"))
            }
            c if c.starts_with("02") && c.len() == 6 => Ok(self.handle_mode02(c)),
            c if c.starts_with("06") && c.len() == 4 => Ok(self.handle_mode06(c)),
            c if c.starts_with("01") && c.len() >= 4 => {
                let bytes =
                    parse_hex_bytes(&c[2..]).map_err(|e| TransportError::Io(e.to_string()))?;
                let mut resp = String::from("41");
                let mut any = false;
                for pid in bytes {
                    if let Some(chunk) = self.encode_mode01_pid(pid) {
                        resp.push_str(&chunk);
                        any = true;
                    }
                }
                if any {
                    Ok(format!("{resp}\r>"))
                } else {
                    Ok("NO DATA\r>".to_string())
                }
            }
            other => {
                if let Ok(req) = parse_hex_bytes(other) {
                    if let Some(&sid) = req.first() {
                        if matches!(
                            sid,
                            uds_sid::DIAGNOSTIC_SESSION_CONTROL
                                | uds_sid::ECU_RESET
                                | uds_sid::READ_DTC_INFORMATION
                                | uds_sid::READ_DATA_BY_IDENTIFIER
                                | uds_sid::SECURITY_ACCESS
                                | uds_sid::WRITE_DATA_BY_IDENTIFIER
                                | uds_sid::ROUTINE_CONTROL
                                | uds_sid::REQUEST_DOWNLOAD
                                | uds_sid::REQUEST_UPLOAD
                                | uds_sid::TRANSFER_DATA
                                | uds_sid::REQUEST_TRANSFER_EXIT
                                | uds_sid::TESTER_PRESENT
                        ) {
                            return Ok(self.handle_uds(&req));
                        }
                    }
                }
                Ok("?\r>".to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use obd_protocol::{
        decode_dtcs, decode_mode01_stream, decode_mode02_pid, decode_readiness_status,
        decode_supported_pids, decode_vin, normalize_response_lines, PidValue,
    };

    #[test]
    fn simulator_handles_init_polling_vin_and_dtc_clear() {
        let mut ecu = VirtualEcuTransport::new();
        assert!(ecu.send_command("ATZ").unwrap().contains("ELM327"));
        assert!(ecu.send_command("ATE0").unwrap().contains("OK"));

        let live_raw = ecu.send_command("010C0D0542").unwrap();
        let line = &normalize_response_lines(&live_raw)[0];
        let payload = parse_hex_bytes(line).unwrap();
        let items = decode_mode01_stream(&payload).unwrap();
        assert_eq!(items.len(), 4);

        let vin_raw = ecu.send_command("0902").unwrap();
        let vin_payload = parse_hex_bytes(&normalize_response_lines(&vin_raw)[0]).unwrap();
        assert_eq!(decode_vin(&vin_payload).unwrap(), "1HGCM82633A004352");

        let dtc_raw = ecu.send_command("03").unwrap();
        let dtc_payload = parse_hex_bytes(&normalize_response_lines(&dtc_raw)[0]).unwrap();
        let dtcs = decode_dtcs(0x03, &dtc_payload);
        assert_eq!(dtcs.len(), 2);
        assert_eq!(dtcs[0].code, "P0301");

        assert!(ecu.send_command("04").unwrap().contains("44"));
        let dtc_after = ecu.send_command("03").unwrap();
        let payload_after = parse_hex_bytes(&normalize_response_lines(&dtc_after)[0]).unwrap();
        assert!(decode_dtcs(0x03, &payload_after).is_empty());
    }

    #[test]
    fn simulator_supports_pid_discovery_readiness_and_freeze_frame() {
        let mut ecu = VirtualEcuTransport::with_scenario(SimScenario::Overheating);

        let p00 = parse_hex_bytes(&normalize_response_lines(&ecu.send_command("0100").unwrap())[0])
            .unwrap();
        let list00 = decode_supported_pids(0x00, &p00[2..]).unwrap();
        assert!(list00.contains(&0x05));
        assert!(list00.contains(&0x0C));
        assert!(list00.contains(&0x20));

        let r01 = parse_hex_bytes(&normalize_response_lines(&ecu.send_command("0101").unwrap())[0])
            .unwrap();
        let readiness = decode_readiness_status(&r01[2..]).unwrap();
        assert!(readiness.mil_on);
        assert_eq!(readiness.dtc_count, 1);

        let ff02 =
            parse_hex_bytes(&normalize_response_lines(&ecu.send_command("020200").unwrap())[0])
                .unwrap();
        let (dtc, _) = decode_mode02_pid(0x02, &ff02[3..]).unwrap();
        assert_eq!(dtc, PidValue::Text("P0217".to_string()));
    }

    #[test]
    fn healthy_scenario_clears_mil_and_keeps_all_monitors_ready() {
        let mut ecu = VirtualEcuTransport::with_scenario(SimScenario::HealthyCruise);
        let r01 = parse_hex_bytes(&normalize_response_lines(&ecu.send_command("0101").unwrap())[0])
            .unwrap();
        let readiness = decode_readiness_status(&r01[2..]).unwrap();
        assert!(!readiness.mil_on);
        assert_eq!(readiness.dtc_count, 0);
        assert_eq!(readiness.ready_count(), readiness.supported_count());
    }

    #[test]
    fn simulator_mode06_reports_misfire_and_healthy_limits() {
        use obd_protocol::decode_mode06_results;

        let mut misfire_ecu = VirtualEcuTransport::with_scenario(SimScenario::Cylinder1Misfire);
        let cyl1_raw = misfire_ecu.send_command("06A2").unwrap();
        let cyl1_payload = parse_hex_bytes(&normalize_response_lines(&cyl1_raw)[0]).unwrap();
        let cyl1 = decode_mode06_results(&cyl1_payload).unwrap();
        assert_eq!(cyl1.len(), 1);
        assert!(!cyl1[0].passed);
        assert_eq!(cyl1[0].mid, 0xA2);

        let mut healthy_ecu = VirtualEcuTransport::with_scenario(SimScenario::HealthyCruise);
        let healthy_raw = healthy_ecu.send_command("06A2").unwrap();
        let healthy_payload = parse_hex_bytes(&normalize_response_lines(&healthy_raw)[0]).unwrap();
        let healthy = decode_mode06_results(&healthy_payload).unwrap();
        assert!(healthy[0].passed);
    }

    #[test]
    fn wot_pull_and_stage1_boost_scenarios_produce_higher_stage1_boost_and_valid_lambda() {
        let sample_peak = |scenario: SimScenario| {
            let mut ecu = VirtualEcuTransport::with_scenario(scenario);
            let r01 =
                parse_hex_bytes(&normalize_response_lines(&ecu.send_command("0101").unwrap())[0])
                    .unwrap();
            let readiness = decode_readiness_status(&r01[2..]).unwrap();
            assert!(!readiness.mil_on);
            assert_eq!(readiness.dtc_count, 0);

            let mut max_map = 0.0_f64;
            let mut max_speed = 0.0_f64;
            let mut min_lambda = 2.0_f64;
            for _ in 0..24 {
                let raw = ecu.send_command("010B0D44").unwrap();
                let payload = parse_hex_bytes(&normalize_response_lines(&raw)[0]).unwrap();
                let items = decode_mode01_stream(&payload).unwrap();
                for (pid, val, _) in items {
                    if let PidValue::Number(v) = val {
                        match pid {
                            0x0B => max_map = max_map.max(v),
                            0x0D => max_speed = max_speed.max(v),
                            0x44 => min_lambda = min_lambda.min(v),
                            _ => {}
                        }
                    }
                }
            }
            (max_map, max_speed, min_lambda)
        };

        let (wot_map, wot_spd, wot_lam) = sample_peak(SimScenario::WotPull);
        let (s1_map, s1_spd, s1_lam) = sample_peak(SimScenario::Stage1Boost);

        assert!(
            s1_map > wot_map,
            "expected Stage1 MAP ({s1_map}) > WOT ({wot_map})"
        );
        assert!(
            s1_spd > wot_spd,
            "expected Stage1 speed ({s1_spd}) > WOT ({wot_spd})"
        );
        assert!(
            (wot_lam - 0.84).abs() < 0.02,
            "unexpected WOT lambda {wot_lam}"
        );
        assert!(
            (s1_lam - 0.81).abs() < 0.02,
            "unexpected Stage1 lambda {s1_lam}"
        );
    }

    #[test]
    fn simulator_handles_full_uds_workflow() {
        use obd_protocol::{
            decode_ecu_reset_response, decode_read_did_response,
            decode_read_dtc_by_status_mask_response, decode_routine_control_response,
            decode_security_key_response, decode_security_seed_response,
            decode_session_control_response, decode_tester_present_response,
            decode_write_did_response, encode_ecu_reset, encode_read_did,
            encode_read_dtc_by_status_mask, encode_routine_control, encode_security_request_seed,
            encode_security_send_key, encode_session_control, encode_tester_present,
            encode_write_did, format_frame_hex, EcuResetType, RoutineControlType, UdsError, UdsNrc,
            UdsSession,
        };

        let mut ecu = VirtualEcuTransport::with_scenario(SimScenario::Cylinder1Misfire);
        let send = |e: &mut VirtualEcuTransport, req: Vec<u8>| {
            let raw = e.send_command(&format_frame_hex(&req)).unwrap();
            let line = normalize_response_lines(&raw);
            if line.is_empty() || line[0] == "NODATA" {
                Vec::new()
            } else {
                parse_hex_bytes(&line[0]).unwrap()
            }
        };

        // Read DID (VIN & Calibration ID) in default session
        let vin_resp = send(&mut ecu, encode_read_did(uds_did::VIN));
        assert_eq!(
            String::from_utf8(decode_read_did_response(uds_did::VIN, &vin_resp).unwrap()).unwrap(),
            "1HGCM82633A004352"
        );
        let cal_resp = send(&mut ecu, encode_read_did(uds_did::CALIBRATION_ID));
        assert_eq!(
            decode_read_did_response(uds_did::CALIBRATION_ID, &cal_resp).unwrap(),
            b"CAL-STG0-STOCK01"
        );

        // SecurityAccess fails in Default session
        let denied = send(&mut ecu, encode_security_request_seed(0x01));
        assert_eq!(
            decode_security_seed_response(0x01, &denied),
            Err(UdsError::NegativeResponse {
                service_id: uds_sid::SECURITY_ACCESS,
                nrc: UdsNrc::ServiceNotSupportedInActiveSession,
            })
        );

        // Enter Extended Session & TesterPresent
        let sess_resp = send(&mut ecu, encode_session_control(UdsSession::Extended));
        let timing = decode_session_control_response(&sess_resp).unwrap();
        assert_eq!(timing.session, 0x03);
        let tp_resp = send(&mut ecu, encode_tester_present(false));
        decode_tester_present_response(&tp_resp).unwrap();

        // SecurityAccess: wrong key rejected, XOR 0xA5 key accepted
        let seed_resp = send(&mut ecu, encode_security_request_seed(0x01));
        let seed = decode_security_seed_response(0x01, &seed_resp).unwrap();
        let bad_resp = send(&mut ecu, encode_security_send_key(0x01, &[0, 0, 0, 0]));
        assert_eq!(
            decode_security_key_response(0x01, &bad_resp),
            Err(UdsError::NegativeResponse {
                service_id: uds_sid::SECURITY_ACCESS,
                nrc: UdsNrc::InvalidKey,
            })
        );
        let valid_key: Vec<u8> = seed.iter().map(|b| b ^ 0xA5).collect();
        let ok_resp = send(&mut ecu, encode_security_send_key(0x01, &valid_key));
        decode_security_key_response(0x01, &ok_resp).unwrap();

        // Write DID & read back
        let wr_resp = send(&mut ecu, encode_write_did(0x0100, &[0x02]));
        decode_write_did_response(0x0100, &wr_resp).unwrap();
        let rd_resp = send(&mut ecu, encode_read_did(0x0100));
        assert_eq!(
            decode_read_did_response(0x0100, &rd_resp).unwrap(),
            vec![0x02]
        );

        // RoutineControl (throttle body adaptation 0x0201)
        let rt_resp = send(
            &mut ecu,
            encode_routine_control(RoutineControlType::Start, 0x0201, &[]),
        );
        let rt = decode_routine_control_response(0x0201, &rt_resp).unwrap();
        assert_eq!(rt.status_record, vec![0x00]);

        // ReadDTCInformation (active + pending = mask 0x0C)
        let dtc_resp = send(&mut ecu, encode_read_dtc_by_status_mask(0x0C));
        let dtcs = decode_read_dtc_by_status_mask_response(&dtc_resp).unwrap();
        assert_eq!(dtcs.len(), 3);
        assert!(dtcs
            .iter()
            .any(|d| d.code == "P0301" && d.status_mask == 0x08));

        // ECU Reset clears session & security lock
        let rst_resp = send(&mut ecu, encode_ecu_reset(EcuResetType::SoftReset));
        assert_eq!(decode_ecu_reset_response(&rst_resp).unwrap(), 0x03);
        let locked_wr = send(&mut ecu, encode_write_did(0x0100, &[0x03]));
        assert_eq!(
            decode_write_did_response(0x0100, &locked_wr),
            Err(UdsError::NegativeResponse {
                service_id: uds_sid::WRITE_DATA_BY_IDENTIFIER,
                nrc: UdsNrc::SecurityAccessDenied,
            })
        );
    }

    #[test]
    fn flash_transfer_engine_backs_up_verifies_and_flashes_calibration() {
        use obd_engine::{
            evaluate_flash_preflight, FlashError, FlashPreflightInput, FlashTransferEngine,
        };
        use obd_protocol::{decode_read_did_response, encode_read_did, format_frame_hex};

        let mut ecu = VirtualEcuTransport::with_scenario(SimScenario::HealthyCruise);
        let profile = DemoOpenEcuProfile;
        let ok_preflight = evaluate_flash_preflight(&FlashPreflightInput {
            adapter_qualified: true,
            adapter_reason: "Simulator qualified".to_string(),
            battery_voltage_v: 13.4,
            engine_rpm: 0.0,
            vehicle_speed_kmh: 0.0,
            link_latency_ms: 8,
            link_error_count: 0,
            user_acknowledged: true,
        });
        let blocked_preflight = evaluate_flash_preflight(&FlashPreflightInput {
            adapter_qualified: false,
            adapter_reason: "Clone adapter".to_string(),
            battery_voltage_v: 13.4,
            engine_rpm: 0.0,
            vehicle_speed_kmh: 0.0,
            link_latency_ms: 8,
            link_error_count: 0,
            user_acknowledged: true,
        });

        let mut stage1_image = vec![0x55u8; DEMO_FLASH_SIZE_BYTES as usize];
        // Bad checksum rejected before touching ECU.
        let dummy_backup = FlashTransferEngine::backup_stock_rom(&mut ecu, &profile, &ok_preflight)
            .expect("stock backup should succeed");
        assert_eq!(dummy_backup.data.len(), DEMO_FLASH_SIZE_BYTES as usize);
        assert!(profile.verify_checksum(&dummy_backup.data));

        // Blocked preflight fails immediately.
        assert!(matches!(
            FlashTransferEngine::flash_calibration(
                &mut ecu,
                &profile,
                &blocked_preflight,
                Some(&dummy_backup),
                &stage1_image
            ),
            Err(FlashError::PreflightBlocked(_))
        ));

        // Missing backup fails immediately.
        profile.fix_checksum(&mut stage1_image);
        assert_eq!(
            FlashTransferEngine::flash_calibration(
                &mut ecu,
                &profile,
                &ok_preflight,
                None,
                &stage1_image
            ),
            Err(FlashError::BackupRequired)
        );

        // Corrupt checksum fails immediately.
        let mut bad_image = stage1_image.clone();
        bad_image[4] ^= 0xFF;
        assert_eq!(
            FlashTransferEngine::flash_calibration(
                &mut ecu,
                &profile,
                &ok_preflight,
                Some(&dummy_backup),
                &bad_image
            ),
            Err(FlashError::InvalidChecksum)
        );

        // Valid flash writes all 512 bytes across 4 blocks (128 bytes each) and resets ECU.
        let outcome = FlashTransferEngine::flash_calibration(
            &mut ecu,
            &profile,
            &ok_preflight,
            Some(&dummy_backup),
            &stage1_image,
        )
        .expect("calibration flash should succeed");
        assert_eq!(outcome.bytes_written, 512);
        assert_eq!(outcome.blocks_transferred, 4);
        assert!(outcome.audit_log.len() >= 6);

        // Flash counter incremented from 1 -> 2.
        let counter_raw = ecu
            .send_command(&format_frame_hex(&encode_read_did(uds_did::FLASH_COUNTER)))
            .unwrap();
        let counter_bytes = parse_hex_bytes(&normalize_response_lines(&counter_raw)[0]).unwrap();
        let counter_val = decode_read_did_response(uds_did::FLASH_COUNTER, &counter_bytes).unwrap();
        assert_eq!(counter_val, vec![0x00, 0x02]);

        // Reading back via backup returns exact Stage 1 bytes.
        let readback = FlashTransferEngine::backup_stock_rom(&mut ecu, &profile, &ok_preflight)
            .expect("readback backup should succeed");
        assert_eq!(readback.data, stage1_image);
    }

    #[test]
    fn simulator_supports_multi_ecu_module_scan_and_oem_dids() {
        use obd_engine::{scan_all_modules, COMMON_CAN_MODULES};
        use obd_protocol::{decode_read_did_response, encode_read_did, format_frame_hex};

        let mut ecu = VirtualEcuTransport::with_scenario(SimScenario::Cylinder1Misfire);
        let results = scan_all_modules(&mut ecu, COMMON_CAN_MODULES);
        assert_eq!(results.len(), COMMON_CAN_MODULES.len());

        let ecm = results.iter().find(|m| m.short_name == "ECM").unwrap();
        assert!(ecm.responding);
        assert!(ecm.dtcs.iter().any(|d| d.code == "P0301"));

        let tcm = results.iter().find(|m| m.short_name == "TCM").unwrap();
        assert!(tcm.responding);
        assert!(tcm.dtcs.iter().any(|d| d.code == "P0700"));

        let abs = results.iter().find(|m| m.short_name == "ABS").unwrap();
        assert!(abs.responding);
        assert!(abs.dtcs.iter().any(|d| d.code == "C0035"));

        let bcm = results.iter().find(|m| m.short_name == "BCM").unwrap();
        assert!(bcm.responding);
        assert!(bcm.dtcs.is_empty());

        let srs = results.iter().find(|m| m.short_name == "SRS").unwrap();
        assert!(!srs.responding);

        // Pre-populated OEM Mode 0x22 DIDs respond cleanly.
        let raw = ecu
            .send_command(&format_frame_hex(&encode_read_did(0x2001)))
            .unwrap();
        let bytes = parse_hex_bytes(&normalize_response_lines(&raw)[0]).unwrap();
        assert_eq!(decode_read_did_response(0x2001, &bytes).unwrap(), vec![145]);

        // STPX wrapper unwraps and executes Mode 01 request.
        let stpx_raw = ecu.send_command("STPX d:010C0D, r:1").unwrap();
        assert!(stpx_raw.starts_with("410C"));
    }
}
