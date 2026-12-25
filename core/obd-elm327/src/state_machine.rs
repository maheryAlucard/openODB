use std::fmt;

use obd_protocol::normalize_response_lines;

use crate::commands::{
    build_at_set_timeout, build_mode01_batch_command, build_stn_stpx_pid_command,
    AT_ADAPTIVE_TIMING_AUTO1, AT_ADAPTIVE_TIMING_AUTO2, AT_ADAPTIVE_TIMING_OFF, AT_AUTO_PROTOCOL,
    AT_CAN_AUTO_FORMATTING_ON, AT_ECHO_OFF, AT_HEADERS_OFF, AT_LINEFEEDS_OFF, AT_RESET,
    AT_SPACES_OFF, ST_BAUD_RATE_115200, ST_EXTENDED_TIMEOUT, ST_IDENTIFY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElmState {
    Disconnected,
    Initializing,
    Ready,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMedium {
    UsbWired,
    EthernetDoip,
    BluetoothClassic,
    Ble,
    WifiTcp,
    Simulator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashAdapterTier {
    QualifiedWired,
    QualifiedSimulator,
    BlockedCloneOrWireless,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterQualification {
    pub qualified_for_flashing: bool,
    pub tier: FlashAdapterTier,
    pub adapter_banner: String,
    pub reason: String,
}

const QUALIFIED_WIRE_KEYWORDS: &[&str] = &[
    "STN21", "STN11", "OBDLINK", "J2534", "OPENPORT", "TACTRIX", "DOIP", "ENET", "CANABLE",
];

/// Evaluates whether the connected adapter is safe and reliable enough for ECU flashing.
///
/// Wireless adapters (BT Classic, BLE, Wi-Fi) and unverified/clone ELM327 dongles are
/// unconditionally blocked to avoid bricking ECUs on dropped frames.
pub fn qualify_adapter_for_flashing(
    banner: &str,
    medium: TransportMedium,
    capabilities: ElmCapabilities,
) -> AdapterQualification {
    let trimmed = banner.trim().to_string();
    let upper = trimmed.to_ascii_uppercase();

    match medium {
        TransportMedium::Simulator => AdapterQualification {
            qualified_for_flashing: true,
            tier: FlashAdapterTier::QualifiedSimulator,
            adapter_banner: trimmed,
            reason: "Virtual ECU simulator qualified for dry-run flash testing.".to_string(),
        },
        TransportMedium::BluetoothClassic | TransportMedium::Ble | TransportMedium::WifiTcp => {
            AdapterQualification {
                qualified_for_flashing: false,
                tier: FlashAdapterTier::BlockedCloneOrWireless,
                adapter_banner: trimmed,
                reason: "Wireless adapters (Bluetooth/BLE/Wi-Fi) are blocked for flashing. Use a verified wired USB/STN/J2534/DoIP adapter.".to_string(),
            }
        }
        TransportMedium::UsbWired | TransportMedium::EthernetDoip => {
            if !capabilities.supports_batching {
                return AdapterQualification {
                    qualified_for_flashing: false,
                    tier: FlashAdapterTier::BlockedCloneOrWireless,
                    adapter_banner: trimmed,
                    reason: "Adapter failed CAN batching check (clone ELM327 behavior) and is blocked for flashing.".to_string(),
                };
            }
            let keyword_hit = QUALIFIED_WIRE_KEYWORDS.iter().any(|k| upper.contains(k));
            if capabilities.is_stn_adapter || keyword_hit {
                AdapterQualification {
                    qualified_for_flashing: true,
                    tier: FlashAdapterTier::QualifiedWired,
                    adapter_banner: trimmed,
                    reason: "Verified wired high-buffer adapter qualified for flashing.".to_string(),
                }
            } else {
                AdapterQualification {
                    qualified_for_flashing: false,
                    tier: FlashAdapterTier::BlockedCloneOrWireless,
                    adapter_banner: trimmed,
                    reason: "Unverified adapter firmware banner. Use a genuine OBDLink EX/STN21xx, J2534, Tactrix, CANable, or DoIP/ENET interface.".to_string(),
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElmError {
    NoData,
    UnableToConnect,
    BusError,
    Timeout,
    InvalidResponse(String),
}

impl fmt::Display for ElmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElmError::NoData => write!(f, "adapter returned NO DATA"),
            ElmError::UnableToConnect => write!(f, "unable to connect to vehicle ECU"),
            ElmError::BusError => write!(f, "OBD/CAN bus error"),
            ElmError::Timeout => write!(f, "adapter response timed out"),
            ElmError::InvalidResponse(s) => write!(f, "invalid adapter response: {s}"),
        }
    }
}

impl std::error::Error for ElmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElmCapabilities {
    pub supports_batching: bool,
    pub spaces_off: bool,
    pub is_stn_adapter: bool,
    pub stn_stpx_enabled: bool,
}

impl Default for ElmCapabilities {
    fn default() -> Self {
        Self {
            supports_batching: true,
            spaces_off: true,
            is_stn_adapter: false,
            stn_stpx_enabled: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Elm327Driver {
    state: ElmState,
    capabilities: ElmCapabilities,
}

impl Default for Elm327Driver {
    fn default() -> Self {
        Self::new()
    }
}

impl Elm327Driver {
    pub fn new() -> Self {
        Self {
            state: ElmState::Disconnected,
            capabilities: ElmCapabilities::default(),
        }
    }

    pub fn capabilities(&self) -> ElmCapabilities {
        self.capabilities
    }

    /// Disables multi-PID CAN batching (automatic fallback for clone ELM327 adapters).
    pub fn disable_batching(&mut self) {
        self.capabilities.supports_batching = false;
    }

    /// Disables STN `STPX` fast-path command formatting (automatic fallback if rejected).
    pub fn disable_stn_stpx(&mut self) {
        self.capabilities.stn_stpx_enabled = false;
    }

    /// Detects genuine STN11xx / STN21xx / OBDLink adapters from an `ATI`/`STI` response string.
    pub fn detect_stn_from_response(&mut self, resp: &str) -> bool {
        let upper = resp.to_ascii_uppercase();
        let is_stn =
            upper.contains("STN11") || upper.contains("STN21") || upper.contains("OBDLINK");
        if is_stn {
            self.capabilities.is_stn_adapter = true;
        }
        is_stn
    }

    /// Low-latency STN11xx / OBDLink initialization sequence using `ST` fast-path commands.
    pub fn stn_fast_init_sequence(&self) -> &'static [&'static str] {
        &[
            ST_IDENTIFY,
            AT_ECHO_OFF,
            AT_LINEFEEDS_OFF,
            AT_SPACES_OFF,
            AT_HEADERS_OFF,
            AT_CAN_AUTO_FORMATTING_ON,
            AT_ADAPTIVE_TIMING_OFF,
            ST_BAUD_RATE_115200,
            ST_EXTENDED_TIMEOUT,
            AT_AUTO_PROTOCOL,
        ]
    }

    pub fn state(&self) -> ElmState {
        self.state
    }

    pub fn set_state(&mut self, state: ElmState) {
        self.state = state;
    }

    /// Standard low-overhead ELM327 initialization sequence with connect-time link trimming.
    pub fn init_sequence(&self) -> &'static [&'static str] {
        &[
            AT_RESET,
            AT_ECHO_OFF,
            AT_LINEFEEDS_OFF,
            AT_SPACES_OFF,
            AT_HEADERS_OFF,
            AT_CAN_AUTO_FORMATTING_ON,
            AT_AUTO_PROTOCOL,
        ]
    }

    /// Builds a Mode 01 request for one or more PIDs.
    ///
    /// Automatically sends only the first PID when batching has been disabled for clone adapters.
    pub fn build_pid_request(&self, pids: &[u8]) -> String {
        if self.capabilities.supports_batching || pids.len() <= 1 {
            build_mode01_batch_command(pids)
        } else {
            build_mode01_batch_command(&pids[..1])
        }
    }

    /// Builds a fast-path Mode 01 request, using STN `STPX` when supported and enabled.
    pub fn build_fast_pid_request(&self, pids: &[u8]) -> String {
        if self.capabilities.is_stn_adapter && self.capabilities.stn_stpx_enabled {
            if self.capabilities.supports_batching || pids.len() <= 1 {
                build_stn_stpx_pid_command(pids)
            } else {
                build_stn_stpx_pid_command(&pids[..1])
            }
        } else {
            self.build_pid_request(pids)
        }
    }

    /// Returns `ATSTxx` and `ATATx` commands tuned from measured average adapter RTT.
    pub fn build_timeout_tuning_commands(&self, avg_latency_ms: f64) -> Vec<String> {
        let clamped = if avg_latency_ms.is_finite() {
            avg_latency_ms.max(1.0)
        } else {
            50.0
        };
        let timeout_ms = (clamped * 3.0 + 40.0).round().clamp(40.0, 1000.0) as u32;
        let adaptive = if clamped <= 25.0 {
            AT_ADAPTIVE_TIMING_OFF
        } else if clamped <= 80.0 {
            AT_ADAPTIVE_TIMING_AUTO1
        } else {
            AT_ADAPTIVE_TIMING_AUTO2
        };
        vec![build_at_set_timeout(timeout_ms), adaptive.to_string()]
    }

    /// Parses a raw ELM327 response into normalized data lines or a typed [`ElmError`].
    pub fn parse_response(&self, raw: &str) -> Result<Vec<String>, ElmError> {
        let upper = raw.to_ascii_uppercase();
        if upper.contains("NO DATA") {
            return Err(ElmError::NoData);
        }
        if upper.contains("UNABLE TO CONNECT") {
            return Err(ElmError::UnableToConnect);
        }
        if upper.contains("BUS ERROR") || upper.contains("CAN ERROR") {
            return Err(ElmError::BusError);
        }
        if upper.contains("TIMEOUT") {
            return Err(ElmError::Timeout);
        }
        if upper.replace('>', "").trim() == "?" || upper.contains("\r?") {
            return Err(ElmError::InvalidResponse(raw.trim().to_string()));
        }

        let lines = normalize_response_lines(raw);
        if lines.is_empty() {
            return Err(ElmError::InvalidResponse(raw.trim().to_string()));
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_standard_init_sequence() {
        let driver = Elm327Driver::new();
        assert_eq!(driver.init_sequence()[0], "ATZ");
        assert_eq!(driver.init_sequence().last().copied(), Some("ATSP0"));
    }

    #[test]
    fn classifies_elm_errors() {
        let driver = Elm327Driver::new();
        assert_eq!(driver.parse_response("NO DATA\r>"), Err(ElmError::NoData));
        assert_eq!(
            driver.parse_response("UNABLE TO CONNECT\r>"),
            Err(ElmError::UnableToConnect)
        );
        assert_eq!(
            driver.parse_response("BUS ERROR\r>"),
            Err(ElmError::BusError)
        );
        assert!(matches!(
            driver.parse_response("?\r>"),
            Err(ElmError::InvalidResponse(_))
        ));
    }

    #[test]
    fn cleans_valid_response() {
        let driver = Elm327Driver::new();
        let lines = driver
            .parse_response("SEARCHING...\r\n41 0C 1A F8\r\n>")
            .unwrap();
        assert_eq!(lines, vec!["410C1AF8"]);
    }

    #[test]
    fn disables_batching_for_clone_adapters() {
        let mut driver = Elm327Driver::new();
        assert!(driver.capabilities().supports_batching);
        assert_eq!(driver.build_pid_request(&[0x0C, 0x0D]), "010C0D");

        driver.disable_batching();
        assert!(!driver.capabilities().supports_batching);
        assert_eq!(driver.build_pid_request(&[0x0C, 0x0D]), "010C");
    }

    #[test]
    fn detects_stn_adapter_and_exposes_fast_init() {
        let mut driver = Elm327Driver::new();
        assert!(!driver.capabilities().is_stn_adapter);
        assert!(!driver.detect_stn_from_response("ELM327 v1.5"));
        assert!(driver.detect_stn_from_response("STN1170 v4.3.1 OBDLink MX+"));
        assert!(driver.capabilities().is_stn_adapter);
        assert_eq!(driver.stn_fast_init_sequence()[0], "STI");
        assert!(driver.stn_fast_init_sequence().contains(&"STPT200"));
    }

    #[test]
    fn qualifies_only_verified_wired_and_simulator_adapters_for_flashing() {
        let mut caps = ElmCapabilities::default();

        // OBDLink EX over USB passes.
        let obdlink_usb = qualify_adapter_for_flashing(
            "STN2120 v5.6 OBDLink EX",
            TransportMedium::UsbWired,
            caps,
        );
        assert!(obdlink_usb.qualified_for_flashing);
        assert_eq!(obdlink_usb.tier, FlashAdapterTier::QualifiedWired);

        // OBDLink over BT is blocked (wireless).
        let obdlink_bt = qualify_adapter_for_flashing(
            "STN1170 OBDLink MX+",
            TransportMedium::BluetoothClassic,
            caps,
        );
        assert!(!obdlink_bt.qualified_for_flashing);
        assert_eq!(obdlink_bt.tier, FlashAdapterTier::BlockedCloneOrWireless);

        // Cheap ELM327 v2.1 over USB is blocked (unverified banner).
        let cheap_usb =
            qualify_adapter_for_flashing("ELM327 v2.1", TransportMedium::UsbWired, caps);
        assert!(!cheap_usb.qualified_for_flashing);

        // STN banner with batching disabled is blocked (clone fallback).
        caps.supports_batching = false;
        let clone_stn = qualify_adapter_for_flashing("STN2120", TransportMedium::UsbWired, caps);
        assert!(!clone_stn.qualified_for_flashing);

        // J2534 USB & DoIP Ethernet pass with batching enabled.
        caps.supports_batching = true;
        assert!(
            qualify_adapter_for_flashing(
                "Tactrix OpenPort 2.0 J2534",
                TransportMedium::UsbWired,
                caps
            )
            .qualified_for_flashing
        );
        assert!(
            qualify_adapter_for_flashing("BMW ENET DoIP", TransportMedium::EthernetDoip, caps)
                .qualified_for_flashing
        );

        // Simulator passes for dry-run testing.
        let sim = qualify_adapter_for_flashing(
            "ELM327 v2.3 (OpenOBD Virtual ECU)",
            TransportMedium::Simulator,
            caps,
        );
        assert!(sim.qualified_for_flashing);
        assert_eq!(sim.tier, FlashAdapterTier::QualifiedSimulator);
    }

    #[test]
    fn adapter_field_matrix_covers_all_five_hardware_classes() {
        // 1. Genuine OBDLink / STN2120 USB: fast-path + batching + flash-qualified
        let mut stn = Elm327Driver::new();
        assert!(stn.detect_stn_from_response("STN2120 v5.6.5 OBDLink EX"));
        assert!(stn.capabilities().is_stn_adapter);
        assert_eq!(stn.build_pid_request(&[0x0C, 0x0D, 0x05]), "010C0D05");
        assert!(
            qualify_adapter_for_flashing(
                "STN2120 v5.6.5 OBDLink EX",
                TransportMedium::UsbWired,
                stn.capabilities(),
            )
            .qualified_for_flashing
        );

        // 2. Cheap ELM327 v1.5 BT clone: chatter stripping, single-PID fallback, flash-blocked
        let mut bt_clone = Elm327Driver::new();
        assert!(!bt_clone.detect_stn_from_response("ELM327 v1.5"));
        assert!(matches!(
            bt_clone.parse_response("NO DATA\r>"),
            Err(ElmError::NoData)
        ));
        bt_clone.disable_batching();
        assert_eq!(bt_clone.build_pid_request(&[0x0C, 0x0D]), "010C");
        assert!(
            !qualify_adapter_for_flashing(
                "ELM327 v1.5",
                TransportMedium::BluetoothClassic,
                bt_clone.capabilities(),
            )
            .qualified_for_flashing
        );

        // 3. BLE 4.0 dongle: valid response parsing, wireless blocked for flashing
        let ble = Elm327Driver::new();
        assert_eq!(
            ble.parse_response("SEARCHING...\r\n41 05 7A\r>").unwrap(),
            vec!["41057A"]
        );
        assert!(
            !qualify_adapter_for_flashing(
                "Veepeak OBDCheck BLE",
                TransportMedium::Ble,
                ble.capabilities(),
            )
            .qualified_for_flashing
        );

        // 4. CH340 USB serial cable: unverified ELM327 banner blocked for flashing
        let ch340 = Elm327Driver::new();
        assert!(
            !qualify_adapter_for_flashing(
                "ELM327 v1.5 USB CH340",
                TransportMedium::UsbWired,
                ch340.capabilities(),
            )
            .qualified_for_flashing
        );

        // 5. Wi-Fi ELM327 clone: bus/timeout errors classified, wireless blocked for flashing
        let wifi = Elm327Driver::new();
        assert_eq!(wifi.parse_response("CAN ERROR\r>"), Err(ElmError::BusError));
        assert_eq!(wifi.parse_response("TIMEOUT\r>"), Err(ElmError::Timeout));
        assert!(
            !qualify_adapter_for_flashing(
                "ELM327 v2.1 WiFi",
                TransportMedium::WifiTcp,
                wifi.capabilities(),
            )
            .qualified_for_flashing
        );
    }

    #[test]
    fn link_trim_stpx_fast_path_and_timeout_tuning_work() {
        let mut driver = Elm327Driver::new();
        assert!(driver.init_sequence().contains(&"ATCAF1"));
        assert!(driver.stn_fast_init_sequence().contains(&"ATCAF1"));
        assert_eq!(driver.build_fast_pid_request(&[0x0C, 0x0D]), "010C0D");

        assert!(driver.detect_stn_from_response("STN2120 v5.6 OBDLink EX"));
        assert_eq!(
            driver.build_fast_pid_request(&[0x0C, 0x0D]),
            "STPX d:010C0D, r:1"
        );
        driver.disable_stn_stpx();
        assert_eq!(driver.build_fast_pid_request(&[0x0C, 0x0D]), "010C0D");

        assert_eq!(
            driver.build_timeout_tuning_commands(10.0),
            vec!["ATST12", "ATAT0"]
        );
        assert_eq!(
            driver.build_timeout_tuning_commands(50.0),
            vec!["ATST30", "ATAT1"]
        );
        assert_eq!(
            driver.build_timeout_tuning_commands(120.0),
            vec!["ATST64", "ATAT2"]
        );
    }
}
