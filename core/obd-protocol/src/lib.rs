//! Core OBD-II protocol parsing, PID/DTC/VIN decoding, readiness status, and unit conversions.

pub mod dtc;
pub mod frame;
pub mod isotp;
pub mod pid;
pub mod uds;
pub mod units;

pub use dtc::{decode_dtcs, Dtc, DtcCategory, DtcStatus};
pub use frame::{extract_iso_tp_payload, normalize_response_lines, parse_hex_bytes, FrameError};
pub use isotp::{
    format_frame_hex, segment_iso_tp_payload, FlowControl, FlowStatus, IsoTpError, IsoTpFrame,
    IsoTpRxReassembler, IsoTpTxSession, MAX_ISO_TP_PAYLOAD_LEN,
};
pub use pid::{
    decode_calibration_id, decode_cvn, decode_ecu_name, decode_mode01_pid, decode_mode01_stream,
    decode_mode02_pid, decode_mode06_results, decode_readiness_status, decode_supported_pids,
    decode_vin, mode01_data_len, Mode06Result, MonitorStatus, Pid, PidError, PidValue,
    ReadinessStatus, Unit,
};
pub use uds::{
    decode_ecu_reset_response, decode_read_did_response, decode_read_dtc_by_status_mask_response,
    decode_request_download_response, decode_request_transfer_exit_response,
    decode_request_upload_response, decode_routine_control_response, decode_security_key_response,
    decode_security_seed_response, decode_session_control_response, decode_tester_present_response,
    decode_transfer_data_response, decode_uds_response, decode_write_did_response,
    encode_ecu_reset, encode_read_did, encode_read_dtc_by_status_mask, encode_request_download,
    encode_request_transfer_exit, encode_request_upload, encode_routine_control,
    encode_security_request_seed, encode_security_send_key, encode_session_control,
    encode_tester_present, encode_transfer_data, encode_write_did, uds_did, uds_sid, EcuResetType,
    RoutineControlType, UdsDtcRecord, UdsError, UdsNrc, UdsRoutineResponse, UdsSession,
    UdsSessionTiming,
};
pub use units::{c_to_f, kmh_to_mph, kpa_to_psi};
