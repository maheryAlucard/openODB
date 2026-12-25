use std::fmt;

use obd_protocol::normalize_response_lines;

use crate::commands::{
    build_mode01_batch_command, AT_ADAPTIVE_TIMING_OFF, AT_AUTO_PROTOCOL, AT_ECHO_OFF,
    AT_HEADERS_OFF, AT_LINEFEEDS_OFF, AT_RESET, AT_SPACES_OFF, ST_BAUD_RATE_115200,
    ST_EXTENDED_TIMEOUT, ST_IDENTIFY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElmState {
    Disconnected,
    Initializing,
    Ready,
    Error,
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
}

impl Default for ElmCapabilities {
    fn default() -> Self {
        Self {
            supports_batching: true,
            spaces_off: true,
            is_stn_adapter: false,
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

    /// Standard low-overhead ELM327 initialization sequence.
    pub fn init_sequence(&self) -> &'static [&'static str] {
        &[
            AT_RESET,
            AT_ECHO_OFF,
            AT_LINEFEEDS_OFF,
            AT_SPACES_OFF,
            AT_HEADERS_OFF,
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
}
