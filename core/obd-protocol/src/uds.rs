//! UDS (ISO 14229-1) core request/response codecs and Negative Response Code (NRC) decoder.

use std::fmt;

use crate::dtc::{decode_dtc_pair, DtcStatus};

/// Standard UDS (ISO 14229-1) Service Identifiers (SIDs).
pub mod uds_sid {
    pub const DIAGNOSTIC_SESSION_CONTROL: u8 = 0x10;
    pub const ECU_RESET: u8 = 0x11;
    pub const READ_DTC_INFORMATION: u8 = 0x19;
    pub const READ_DATA_BY_IDENTIFIER: u8 = 0x22;
    pub const SECURITY_ACCESS: u8 = 0x27;
    pub const WRITE_DATA_BY_IDENTIFIER: u8 = 0x2E;
    pub const ROUTINE_CONTROL: u8 = 0x31;
    pub const REQUEST_DOWNLOAD: u8 = 0x34;
    pub const REQUEST_UPLOAD: u8 = 0x35;
    pub const TRANSFER_DATA: u8 = 0x36;
    pub const REQUEST_TRANSFER_EXIT: u8 = 0x37;
    pub const TESTER_PRESENT: u8 = 0x3E;
    pub const NEGATIVE_RESPONSE: u8 = 0x7F;
}

/// Commonly used ISO 14229 / vehicle identification Data Identifiers (DIDs).
pub mod uds_did {
    pub const BOOT_SOFTWARE_ID: u16 = 0xF180;
    pub const APP_SOFTWARE_ID: u16 = 0xF181;
    pub const CALIBRATION_ID: u16 = 0xF182;
    pub const VIN: u16 = 0xF190;
    pub const ECU_HARDWARE_NUMBER: u16 = 0xF191;
    pub const ECU_SOFTWARE_NUMBER: u16 = 0xF195;
    pub const FLASH_COUNTER: u16 = 0xF19A;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum UdsSession {
    Default = 0x01,
    Programming = 0x02,
    Extended = 0x03,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EcuResetType {
    HardReset = 0x01,
    KeyOffOnReset = 0x02,
    SoftReset = 0x03,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RoutineControlType {
    Start = 0x01,
    Stop = 0x02,
    RequestResults = 0x03,
}

/// Standard ISO 14229-1 Negative Response Codes (NRC) returned via `0x7F <sid> <nrc>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UdsNrc {
    GeneralReject,
    ServiceNotSupported,
    SubFunctionNotSupported,
    IncorrectMessageLengthOrFormat,
    ResponseTooLong,
    BusyRepeatRequest,
    ConditionsNotCorrect,
    RequestSequenceError,
    RequestOutOfRange,
    SecurityAccessDenied,
    InvalidKey,
    ExceedNumberOfAttempts,
    RequiredTimeDelayNotExpired,
    UploadDownloadNotAccepted,
    TransferDataSuspended,
    GeneralProgrammingFailure,
    WrongBlockSequenceCounter,
    RequestCorrectlyReceivedResponsePending,
    SubFunctionNotSupportedInActiveSession,
    ServiceNotSupportedInActiveSession,
    Unknown(u8),
}

impl UdsNrc {
    pub fn from_byte(code: u8) -> Self {
        match code {
            0x10 => UdsNrc::GeneralReject,
            0x11 => UdsNrc::ServiceNotSupported,
            0x12 => UdsNrc::SubFunctionNotSupported,
            0x13 => UdsNrc::IncorrectMessageLengthOrFormat,
            0x14 => UdsNrc::ResponseTooLong,
            0x21 => UdsNrc::BusyRepeatRequest,
            0x22 => UdsNrc::ConditionsNotCorrect,
            0x24 => UdsNrc::RequestSequenceError,
            0x31 => UdsNrc::RequestOutOfRange,
            0x33 => UdsNrc::SecurityAccessDenied,
            0x35 => UdsNrc::InvalidKey,
            0x36 => UdsNrc::ExceedNumberOfAttempts,
            0x37 => UdsNrc::RequiredTimeDelayNotExpired,
            0x70 => UdsNrc::UploadDownloadNotAccepted,
            0x71 => UdsNrc::TransferDataSuspended,
            0x72 => UdsNrc::GeneralProgrammingFailure,
            0x73 => UdsNrc::WrongBlockSequenceCounter,
            0x78 => UdsNrc::RequestCorrectlyReceivedResponsePending,
            0x7E => UdsNrc::SubFunctionNotSupportedInActiveSession,
            0x7F => UdsNrc::ServiceNotSupportedInActiveSession,
            other => UdsNrc::Unknown(other),
        }
    }

    pub fn code(&self) -> u8 {
        match *self {
            UdsNrc::GeneralReject => 0x10,
            UdsNrc::ServiceNotSupported => 0x11,
            UdsNrc::SubFunctionNotSupported => 0x12,
            UdsNrc::IncorrectMessageLengthOrFormat => 0x13,
            UdsNrc::ResponseTooLong => 0x14,
            UdsNrc::BusyRepeatRequest => 0x21,
            UdsNrc::ConditionsNotCorrect => 0x22,
            UdsNrc::RequestSequenceError => 0x24,
            UdsNrc::RequestOutOfRange => 0x31,
            UdsNrc::SecurityAccessDenied => 0x33,
            UdsNrc::InvalidKey => 0x35,
            UdsNrc::ExceedNumberOfAttempts => 0x36,
            UdsNrc::RequiredTimeDelayNotExpired => 0x37,
            UdsNrc::UploadDownloadNotAccepted => 0x70,
            UdsNrc::TransferDataSuspended => 0x71,
            UdsNrc::GeneralProgrammingFailure => 0x72,
            UdsNrc::WrongBlockSequenceCounter => 0x73,
            UdsNrc::RequestCorrectlyReceivedResponsePending => 0x78,
            UdsNrc::SubFunctionNotSupportedInActiveSession => 0x7E,
            UdsNrc::ServiceNotSupportedInActiveSession => 0x7F,
            UdsNrc::Unknown(c) => c,
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            UdsNrc::GeneralReject => "general reject",
            UdsNrc::ServiceNotSupported => "service not supported",
            UdsNrc::SubFunctionNotSupported => "sub-function not supported",
            UdsNrc::IncorrectMessageLengthOrFormat => "incorrect message length or invalid format",
            UdsNrc::ResponseTooLong => "response too long",
            UdsNrc::BusyRepeatRequest => "busy, repeat request",
            UdsNrc::ConditionsNotCorrect => "conditions not correct",
            UdsNrc::RequestSequenceError => "request sequence error",
            UdsNrc::RequestOutOfRange => "request out of range",
            UdsNrc::SecurityAccessDenied => "security access denied",
            UdsNrc::InvalidKey => "invalid security key",
            UdsNrc::ExceedNumberOfAttempts => "exceeded number of security attempts",
            UdsNrc::RequiredTimeDelayNotExpired => "required time delay not expired",
            UdsNrc::UploadDownloadNotAccepted => "upload/download not accepted",
            UdsNrc::TransferDataSuspended => "transfer data suspended",
            UdsNrc::GeneralProgrammingFailure => "general programming failure",
            UdsNrc::WrongBlockSequenceCounter => "wrong block sequence counter",
            UdsNrc::RequestCorrectlyReceivedResponsePending => "response pending",
            UdsNrc::SubFunctionNotSupportedInActiveSession => {
                "sub-function not supported in active session"
            }
            UdsNrc::ServiceNotSupportedInActiveSession => "service not supported in active session",
            UdsNrc::Unknown(_) => "unknown negative response code",
        }
    }

    pub fn is_response_pending(&self) -> bool {
        matches!(self, UdsNrc::RequestCorrectlyReceivedResponsePending)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UdsError {
    EmptyResponse,
    NegativeResponse { service_id: u8, nrc: UdsNrc },
    UnexpectedService { expected: u8, got: u8 },
    MalformedPayload(String),
}

impl fmt::Display for UdsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UdsError::EmptyResponse => write!(f, "empty UDS response"),
            UdsError::NegativeResponse { service_id, nrc } => write!(
                f,
                "UDS negative response for SID 0x{service_id:02X}: NRC 0x{:02X} ({})",
                nrc.code(),
                nrc.description()
            ),
            UdsError::UnexpectedService { expected, got } => write!(
                f,
                "unexpected UDS response SID: expected 0x{expected:02X}, got 0x{got:02X}"
            ),
            UdsError::MalformedPayload(msg) => write!(f, "malformed UDS payload: {msg}"),
        }
    }
}

impl std::error::Error for UdsError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdsSessionTiming {
    pub session: u8,
    pub p2_server_max_ms: u16,
    pub p2_star_server_max_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdsRoutineResponse {
    pub control_type: u8,
    pub routine_id: u16,
    pub status_record: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdsDtcRecord {
    pub code: String,
    pub raw_bytes: [u8; 3],
    pub status_mask: u8,
}

// ---------------------------------------------------------------------------
// Request Encoders
// ---------------------------------------------------------------------------

pub fn encode_session_control(session: UdsSession) -> Vec<u8> {
    vec![uds_sid::DIAGNOSTIC_SESSION_CONTROL, session as u8]
}

pub fn encode_ecu_reset(reset_type: EcuResetType) -> Vec<u8> {
    vec![uds_sid::ECU_RESET, reset_type as u8]
}

pub fn encode_read_dtc_by_status_mask(status_mask: u8) -> Vec<u8> {
    vec![uds_sid::READ_DTC_INFORMATION, 0x02, status_mask]
}

pub fn encode_read_did(did: u16) -> Vec<u8> {
    let [hi, lo] = did.to_be_bytes();
    vec![uds_sid::READ_DATA_BY_IDENTIFIER, hi, lo]
}

pub fn encode_write_did(did: u16, data: &[u8]) -> Vec<u8> {
    let [hi, lo] = did.to_be_bytes();
    let mut out = Vec::with_capacity(3 + data.len());
    out.push(uds_sid::WRITE_DATA_BY_IDENTIFIER);
    out.push(hi);
    out.push(lo);
    out.extend_from_slice(data);
    out
}

pub fn encode_security_request_seed(seed_level: u8) -> Vec<u8> {
    vec![uds_sid::SECURITY_ACCESS, seed_level]
}

pub fn encode_security_send_key(seed_level: u8, key: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + key.len());
    out.push(uds_sid::SECURITY_ACCESS);
    out.push(seed_level.saturating_add(1));
    out.extend_from_slice(key);
    out
}

pub fn encode_routine_control(
    control_type: RoutineControlType,
    routine_id: u16,
    option_record: &[u8],
) -> Vec<u8> {
    let [hi, lo] = routine_id.to_be_bytes();
    let mut out = Vec::with_capacity(4 + option_record.len());
    out.push(uds_sid::ROUTINE_CONTROL);
    out.push(control_type as u8);
    out.push(hi);
    out.push(lo);
    out.extend_from_slice(option_record);
    out
}

pub fn encode_tester_present(suppress_positive_response: bool) -> Vec<u8> {
    let subfn = if suppress_positive_response {
        0x80
    } else {
        0x00
    };
    vec![uds_sid::TESTER_PRESENT, subfn]
}

pub fn encode_request_download(memory_address: u32, memory_size: u32, data_format: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(11);
    out.push(uds_sid::REQUEST_DOWNLOAD);
    out.push(data_format);
    out.push(0x44); // 4-byte address, 4-byte size
    out.extend_from_slice(&memory_address.to_be_bytes());
    out.extend_from_slice(&memory_size.to_be_bytes());
    out
}

pub fn encode_request_upload(memory_address: u32, memory_size: u32, data_format: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(11);
    out.push(uds_sid::REQUEST_UPLOAD);
    out.push(data_format);
    out.push(0x44); // 4-byte address, 4-byte size
    out.extend_from_slice(&memory_address.to_be_bytes());
    out.extend_from_slice(&memory_size.to_be_bytes());
    out
}

pub fn encode_transfer_data(block_seq: u8, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + data.len());
    out.push(uds_sid::TRANSFER_DATA);
    out.push(block_seq);
    out.extend_from_slice(data);
    out
}

pub fn encode_request_transfer_exit(params: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + params.len());
    out.push(uds_sid::REQUEST_TRANSFER_EXIT);
    out.extend_from_slice(params);
    out
}

// ---------------------------------------------------------------------------
// Response Decoders
// ---------------------------------------------------------------------------

/// Validates the positive response SID (`expected_request_sid + 0x40`) or decodes a `0x7F` NRC.
pub fn decode_uds_response(expected_request_sid: u8, payload: &[u8]) -> Result<&[u8], UdsError> {
    if payload.is_empty() {
        return Err(UdsError::EmptyResponse);
    }
    if payload[0] == uds_sid::NEGATIVE_RESPONSE {
        if payload.len() < 3 {
            return Err(UdsError::MalformedPayload(
                "negative response shorter than 3 bytes".to_string(),
            ));
        }
        return Err(UdsError::NegativeResponse {
            service_id: payload[1],
            nrc: UdsNrc::from_byte(payload[2]),
        });
    }
    let expected_pos = expected_request_sid.wrapping_add(0x40);
    if payload[0] != expected_pos {
        return Err(UdsError::UnexpectedService {
            expected: expected_pos,
            got: payload[0],
        });
    }
    Ok(&payload[1..])
}

pub fn decode_session_control_response(payload: &[u8]) -> Result<UdsSessionTiming, UdsError> {
    let body = decode_uds_response(uds_sid::DIAGNOSTIC_SESSION_CONTROL, payload)?;
    if body.is_empty() {
        return Err(UdsError::MalformedPayload(
            "missing session byte in 0x50 response".to_string(),
        ));
    }
    let (p2_ms, p2_star_ms) = if body.len() >= 5 {
        let p2 = u16::from_be_bytes([body[1], body[2]]);
        // P2* is encoded in 10 ms units per ISO 14229-1.
        let p2_star = (u16::from_be_bytes([body[3], body[4]]) as u32) * 10;
        (p2, p2_star)
    } else {
        (50, 5_000)
    };
    Ok(UdsSessionTiming {
        session: body[0],
        p2_server_max_ms: p2_ms,
        p2_star_server_max_ms: p2_star_ms,
    })
}

pub fn decode_ecu_reset_response(payload: &[u8]) -> Result<u8, UdsError> {
    let body = decode_uds_response(uds_sid::ECU_RESET, payload)?;
    body.first().copied().ok_or_else(|| {
        UdsError::MalformedPayload("missing reset type in 0x51 response".to_string())
    })
}

pub fn decode_read_did_response(expected_did: u16, payload: &[u8]) -> Result<Vec<u8>, UdsError> {
    let body = decode_uds_response(uds_sid::READ_DATA_BY_IDENTIFIER, payload)?;
    if body.len() < 2 {
        return Err(UdsError::MalformedPayload(
            "0x62 response shorter than 2-byte DID".to_string(),
        ));
    }
    let got_did = u16::from_be_bytes([body[0], body[1]]);
    if got_did != expected_did {
        return Err(UdsError::MalformedPayload(format!(
            "DID mismatch: expected 0x{expected_did:04X}, got 0x{got_did:04X}"
        )));
    }
    Ok(body[2..].to_vec())
}

pub fn decode_write_did_response(expected_did: u16, payload: &[u8]) -> Result<(), UdsError> {
    let body = decode_uds_response(uds_sid::WRITE_DATA_BY_IDENTIFIER, payload)?;
    if body.len() < 2 {
        return Err(UdsError::MalformedPayload(
            "0x6E response shorter than 2-byte DID".to_string(),
        ));
    }
    let got_did = u16::from_be_bytes([body[0], body[1]]);
    if got_did != expected_did {
        return Err(UdsError::MalformedPayload(format!(
            "DID mismatch: expected 0x{expected_did:04X}, got 0x{got_did:04X}"
        )));
    }
    Ok(())
}

pub fn decode_security_seed_response(
    expected_seed_level: u8,
    payload: &[u8],
) -> Result<Vec<u8>, UdsError> {
    let body = decode_uds_response(uds_sid::SECURITY_ACCESS, payload)?;
    if body.is_empty() {
        return Err(UdsError::MalformedPayload(
            "0x67 seed response missing sub-function".to_string(),
        ));
    }
    if body[0] != expected_seed_level {
        return Err(UdsError::MalformedPayload(format!(
            "security level mismatch: expected 0x{expected_seed_level:02X}, got 0x{:02X}",
            body[0]
        )));
    }
    Ok(body[1..].to_vec())
}

pub fn decode_security_key_response(
    expected_seed_level: u8,
    payload: &[u8],
) -> Result<(), UdsError> {
    let body = decode_uds_response(uds_sid::SECURITY_ACCESS, payload)?;
    let expected_key_level = expected_seed_level.saturating_add(1);
    let got = body.first().copied().ok_or_else(|| {
        UdsError::MalformedPayload("0x67 key response missing sub-function".to_string())
    })?;
    if got != expected_key_level {
        return Err(UdsError::MalformedPayload(format!(
            "security key level mismatch: expected 0x{expected_key_level:02X}, got 0x{got:02X}"
        )));
    }
    Ok(())
}

pub fn decode_routine_control_response(
    expected_routine_id: u16,
    payload: &[u8],
) -> Result<UdsRoutineResponse, UdsError> {
    let body = decode_uds_response(uds_sid::ROUTINE_CONTROL, payload)?;
    if body.len() < 3 {
        return Err(UdsError::MalformedPayload(
            "0x71 routine control response shorter than 3 bytes".to_string(),
        ));
    }
    let got_id = u16::from_be_bytes([body[1], body[2]]);
    if got_id != expected_routine_id {
        return Err(UdsError::MalformedPayload(format!(
            "routine ID mismatch: expected 0x{expected_routine_id:04X}, got 0x{got_id:04X}"
        )));
    }
    Ok(UdsRoutineResponse {
        control_type: body[0],
        routine_id: got_id,
        status_record: body[3..].to_vec(),
    })
}

pub fn decode_tester_present_response(payload: &[u8]) -> Result<(), UdsError> {
    let _ = decode_uds_response(uds_sid::TESTER_PRESENT, payload)?;
    Ok(())
}

fn decode_max_block_len(body: &[u8], resp_sid_label: &str) -> Result<usize, UdsError> {
    if body.is_empty() {
        return Err(UdsError::MalformedPayload(format!(
            "{resp_sid_label} response missing lengthFormatIdentifier"
        )));
    }
    let num_bytes = (body[0] >> 4) as usize;
    if num_bytes == 0 || body.len() < 1 + num_bytes {
        return Err(UdsError::MalformedPayload(format!(
            "{resp_sid_label} response shorter than declared maxNumberOfBlockLength ({num_bytes} bytes)"
        )));
    }
    let mut max_len: usize = 0;
    for &b in &body[1..1 + num_bytes] {
        max_len = (max_len << 8) | (b as usize);
    }
    Ok(max_len)
}

pub fn decode_request_download_response(payload: &[u8]) -> Result<usize, UdsError> {
    let body = decode_uds_response(uds_sid::REQUEST_DOWNLOAD, payload)?;
    decode_max_block_len(body, "0x74")
}

pub fn decode_request_upload_response(payload: &[u8]) -> Result<usize, UdsError> {
    let body = decode_uds_response(uds_sid::REQUEST_UPLOAD, payload)?;
    decode_max_block_len(body, "0x75")
}

pub fn decode_transfer_data_response(
    expected_block_seq: u8,
    payload: &[u8],
) -> Result<Vec<u8>, UdsError> {
    let body = decode_uds_response(uds_sid::TRANSFER_DATA, payload)?;
    let Some(&got_seq) = body.first() else {
        return Err(UdsError::MalformedPayload(
            "0x76 transfer data response missing blockSequenceCounter".to_string(),
        ));
    };
    if got_seq != expected_block_seq {
        return Err(UdsError::MalformedPayload(format!(
            "block sequence mismatch: expected 0x{expected_block_seq:02X}, got 0x{got_seq:02X}"
        )));
    }
    Ok(body[1..].to_vec())
}

pub fn decode_request_transfer_exit_response(payload: &[u8]) -> Result<Vec<u8>, UdsError> {
    let body = decode_uds_response(uds_sid::REQUEST_TRANSFER_EXIT, payload)?;
    Ok(body.to_vec())
}

pub fn decode_read_dtc_by_status_mask_response(
    payload: &[u8],
) -> Result<Vec<UdsDtcRecord>, UdsError> {
    let body = decode_uds_response(uds_sid::READ_DTC_INFORMATION, payload)?;
    if body.len() < 2 {
        return Err(UdsError::MalformedPayload(
            "0x59 response shorter than sub-function + status availability mask".to_string(),
        ));
    }
    if body[0] != 0x02 {
        return Err(UdsError::MalformedPayload(format!(
            "expected ReadDTCInformation sub-function 0x02, got 0x{:02X}",
            body[0]
        )));
    }
    let records_bytes = &body[2..];
    if !records_bytes.len().is_multiple_of(4) {
        return Err(UdsError::MalformedPayload(format!(
            "DTC record list length {} is not a multiple of 4",
            records_bytes.len()
        )));
    }
    let mut records = Vec::with_capacity(records_bytes.len() / 4);
    for chunk in records_bytes.as_chunks::<4>().0 {
        let code = decode_dtc_pair(chunk[0], chunk[1], DtcStatus::Active)
            .map(|d| d.code)
            .unwrap_or_else(|| format!("{:02X}{:02X}{:02X}", chunk[0], chunk[1], chunk[2]));
        records.push(UdsDtcRecord {
            code,
            raw_bytes: [chunk[0], chunk[1], chunk[2]],
            status_mask: chunk[3],
        });
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_decodes_session_control_and_tester_present() {
        assert_eq!(
            encode_session_control(UdsSession::Extended),
            vec![0x10, 0x03]
        );
        let timing =
            decode_session_control_response(&[0x50, 0x03, 0x00, 0x32, 0x01, 0xF4]).unwrap();
        assert_eq!(timing.session, 0x03);
        assert_eq!(timing.p2_server_max_ms, 50);
        assert_eq!(timing.p2_star_server_max_ms, 5_000);

        assert_eq!(encode_tester_present(false), vec![0x3E, 0x00]);
        assert_eq!(encode_tester_present(true), vec![0x3E, 0x80]);
        decode_tester_present_response(&[0x7E, 0x00]).unwrap();
    }

    #[test]
    fn encodes_and_decodes_did_read_write_and_ecu_reset() {
        assert_eq!(encode_read_did(uds_did::VIN), vec![0x22, 0xF1, 0x90]);
        let vin = decode_read_did_response(uds_did::VIN, &[0x62, 0xF1, 0x90, b'A', b'B']).unwrap();
        assert_eq!(vin, b"AB");

        assert_eq!(
            encode_write_did(0x0100, &[0x02]),
            vec![0x2E, 0x01, 0x00, 0x02]
        );
        decode_write_did_response(0x0100, &[0x6E, 0x01, 0x00]).unwrap();

        assert_eq!(encode_ecu_reset(EcuResetType::SoftReset), vec![0x11, 0x03]);
        assert_eq!(decode_ecu_reset_response(&[0x51, 0x03]).unwrap(), 0x03);
    }

    #[test]
    fn encodes_and_decodes_security_access_and_routine_control() {
        assert_eq!(encode_security_request_seed(0x01), vec![0x27, 0x01]);
        let seed =
            decode_security_seed_response(0x01, &[0x67, 0x01, 0x12, 0x34, 0x56, 0x78]).unwrap();
        assert_eq!(seed, vec![0x12, 0x34, 0x56, 0x78]);

        assert_eq!(
            encode_security_send_key(0x01, &[0xAA, 0xBB]),
            vec![0x27, 0x02, 0xAA, 0xBB]
        );
        decode_security_key_response(0x01, &[0x67, 0x02]).unwrap();

        assert_eq!(
            encode_routine_control(RoutineControlType::Start, 0x0201, &[0x01]),
            vec![0x31, 0x01, 0x02, 0x01, 0x01]
        );
        let rt = decode_routine_control_response(0x0201, &[0x71, 0x01, 0x02, 0x01, 0x00]).unwrap();
        assert_eq!(rt.control_type, 0x01);
        assert_eq!(rt.routine_id, 0x0201);
        assert_eq!(rt.status_record, vec![0x00]);
    }

    #[test]
    fn decodes_read_dtc_by_status_mask_and_nrc_errors() {
        assert_eq!(encode_read_dtc_by_status_mask(0x0C), vec![0x19, 0x02, 0x0C]);
        let records = decode_read_dtc_by_status_mask_response(&[
            0x59, 0x02, 0xFF, 0x03, 0x01, 0x00, 0x08, 0x01, 0x71, 0x00, 0x04,
        ])
        .unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].code, "P0301");
        assert_eq!(records[0].status_mask, 0x08);
        assert_eq!(records[1].code, "P0171");
        assert_eq!(records[1].status_mask, 0x04);

        let err = decode_uds_response(0x27, &[0x7F, 0x27, 0x35]).unwrap_err();
        assert_eq!(
            err,
            UdsError::NegativeResponse {
                service_id: 0x27,
                nrc: UdsNrc::InvalidKey
            }
        );
        assert!(UdsNrc::from_byte(0x78).is_response_pending());
        assert_eq!(UdsNrc::from_byte(0xFE).code(), 0xFE);
    }

    #[test]
    fn encodes_and_decodes_flash_transfer_services() {
        let dl = encode_request_download(0x0008_0000, 0x0000_0200, 0x00);
        assert_eq!(
            dl,
            vec![0x34, 0x00, 0x44, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00]
        );
        assert_eq!(
            decode_request_download_response(&[0x74, 0x20, 0x00, 0x82]).unwrap(),
            130
        );

        let ul = encode_request_upload(0x0008_0000, 0x0000_0200, 0x00);
        assert_eq!(ul[0], 0x35);
        assert_eq!(
            decode_request_upload_response(&[0x75, 0x20, 0x00, 0x42]).unwrap(),
            66
        );

        let td = encode_transfer_data(1, &[0xDE, 0xAD]);
        assert_eq!(td, vec![0x36, 0x01, 0xDE, 0xAD]);
        assert_eq!(
            decode_transfer_data_response(1, &[0x76, 0x01, 0xBE, 0xEF]).unwrap(),
            vec![0xBE, 0xEF]
        );
        assert!(decode_transfer_data_response(2, &[0x76, 0x01]).is_err());

        assert_eq!(encode_request_transfer_exit(&[]), vec![0x37]);
        assert_eq!(
            decode_request_transfer_exit_response(&[0x77, 0x00]).unwrap(),
            vec![0x00]
        );
    }
}
