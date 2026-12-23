//! Core OBD-II protocol parsing, PID/DTC/VIN decoding, and unit conversions.

pub mod dtc;
pub mod frame;
pub mod pid;
pub mod units;

pub use dtc::{decode_dtcs, Dtc, DtcCategory, DtcStatus};
pub use frame::{
    extract_iso_tp_payload, normalize_response_lines, parse_hex_bytes, FrameError,
};
pub use pid::{decode_mode01_pid, decode_mode01_stream, decode_vin, Pid, PidError, PidValue, Unit};
pub use units::{c_to_f, kmh_to_mph, kpa_to_psi};
