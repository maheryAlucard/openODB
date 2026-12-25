//! Core OBD-II protocol parsing, PID/DTC/VIN decoding, readiness status, and unit conversions.

pub mod dtc;
pub mod frame;
pub mod pid;
pub mod units;

pub use dtc::{decode_dtcs, Dtc, DtcCategory, DtcStatus};
pub use frame::{extract_iso_tp_payload, normalize_response_lines, parse_hex_bytes, FrameError};
pub use pid::{
    decode_calibration_id, decode_cvn, decode_ecu_name, decode_mode01_pid, decode_mode01_stream,
    decode_mode02_pid, decode_mode06_results, decode_readiness_status, decode_supported_pids,
    decode_vin, mode01_data_len, Mode06Result, MonitorStatus, Pid, PidError, PidValue,
    ReadinessStatus, Unit,
};
pub use units::{c_to_f, kmh_to_mph, kpa_to_psi};
