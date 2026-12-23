/// Reset adapter.
pub const AT_RESET: &str = "ATZ";
/// Disable command echo for lower bandwidth.
pub const AT_ECHO_OFF: &str = "ATE0";
/// Disable linefeeds for compact responses.
pub const AT_LINEFEEDS_OFF: &str = "ATL0";
/// Disable whitespace inside hex responses.
pub const AT_SPACES_OFF: &str = "ATS0";
/// Hide CAN/OBD headers during standard PID reads.
pub const AT_HEADERS_OFF: &str = "ATH0";
/// Automatically negotiate the vehicle's OBD-II protocol.
pub const AT_AUTO_PROTOCOL: &str = "ATSP0";
/// Read vehicle battery voltage directly from the adapter pin.
pub const AT_VOLTAGE: &str = "ATRV";
/// Query the currently active OBD-II protocol number.
pub const AT_PROTOCOL_NUMBER: &str = "ATDPN";
/// Disable adaptive timing for deterministic low-latency polling (optional).
pub const AT_ADAPTIVE_TIMING_OFF: &str = "ATAT0";

/// Maximum number of Mode 01 PIDs batched into a single CAN request.
pub const MAX_MODE01_BATCH_SIZE: usize = 6;

/// Builds a Mode 01 single or batched hex request command (e.g. `010C0D05`).
///
/// Caps the batch at [`MAX_MODE01_BATCH_SIZE`] to stay within standard ELM327 frame limits.
pub fn build_mode01_batch_command(pids: &[u8]) -> String {
    let mut cmd = String::with_capacity(2 + pids.len().min(MAX_MODE01_BATCH_SIZE) * 2);
    cmd.push_str("01");
    for pid in pids.iter().take(MAX_MODE01_BATCH_SIZE) {
        use std::fmt::Write;
        let _ = write!(cmd, "{pid:02X}");
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_single_and_batched_mode01_commands() {
        assert_eq!(build_mode01_batch_command(&[0x0C]), "010C");
        assert_eq!(build_mode01_batch_command(&[0x0C, 0x0D, 0x05]), "010C0D05");
    }

    #[test]
    fn caps_batch_at_six_pids() {
        let cmd = build_mode01_batch_command(&[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(cmd, "01010203040506");
    }
}
