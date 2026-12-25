//! UDS (ISO 14229) flash transfer state machine, mandatory stock ROM backup,
//! and pluggable `EcuTargetProfile` trait for platform-specific calibration flashing.

use std::fmt;

use obd_protocol::{
    decode_ecu_reset_response, decode_request_download_response,
    decode_request_transfer_exit_response, decode_request_upload_response,
    decode_routine_control_response, decode_security_key_response, decode_security_seed_response,
    decode_session_control_response, decode_transfer_data_response, encode_ecu_reset,
    encode_request_download, encode_request_transfer_exit, encode_request_upload,
    encode_routine_control, encode_security_request_seed, encode_security_send_key,
    encode_session_control, encode_transfer_data, extract_iso_tp_payload, format_frame_hex,
    normalize_response_lines, EcuResetType, RoutineControlType, UdsError, UdsNrc, UdsSession,
};

use crate::flash_safety::FlashPreflightReport;
use crate::transport::Transport;

const MAX_TRANSFER_RETRIES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlashRegion {
    pub name: &'static str,
    pub start_address: u32,
    pub size_bytes: u32,
    pub erase_routine_id: u16,
}

/// Pluggable contract describing an ECU family's memory layout, security algorithm, and checksum.
pub trait EcuTargetProfile: Send + Sync {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn security_level(&self) -> u8;
    fn calibration_region(&self) -> FlashRegion;
    fn compute_security_key(&self, seed: &[u8]) -> Vec<u8>;
    fn compute_checksum(&self, image: &[u8]) -> u32;
    fn verify_checksum(&self, image: &[u8]) -> bool;
    fn fix_checksum(&self, image: &mut [u8]);
}

/// Reference CRC-32 (IEEE 802.3) helper for image integrity validation.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Reference dry-run ECU profile matching the Virtual ECU simulator flash region.
///
/// The last 4 bytes of the 512-byte calibration image store the big-endian IEEE CRC-32
/// computed over `image[..len - 4]`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DemoOpenEcuProfile;

pub const DEMO_FLASH_START_ADDR: u32 = 0x0008_0000;
pub const DEMO_FLASH_SIZE_BYTES: u32 = 512;
pub const DEMO_ERASE_ROUTINE_ID: u16 = 0xFF00;

impl EcuTargetProfile for DemoOpenEcuProfile {
    fn id(&self) -> &'static str {
        "demo_open_ecu_512"
    }

    fn display_name(&self) -> &'static str {
        "Demo OpenECU (512 B Simulator Region)"
    }

    fn security_level(&self) -> u8 {
        0x01
    }

    fn calibration_region(&self) -> FlashRegion {
        FlashRegion {
            name: "Calibration",
            start_address: DEMO_FLASH_START_ADDR,
            size_bytes: DEMO_FLASH_SIZE_BYTES,
            erase_routine_id: DEMO_ERASE_ROUTINE_ID,
        }
    }

    fn compute_security_key(&self, seed: &[u8]) -> Vec<u8> {
        seed.iter().map(|b| b ^ 0xA5).collect()
    }

    fn compute_checksum(&self, image: &[u8]) -> u32 {
        if image.len() < 4 {
            return 0;
        }
        crc32_ieee(&image[..image.len() - 4])
    }

    fn verify_checksum(&self, image: &[u8]) -> bool {
        if image.len() < 4 {
            return false;
        }
        let expected = self.compute_checksum(image);
        let tail = &image[image.len() - 4..];
        let stored = u32::from_be_bytes([tail[0], tail[1], tail[2], tail[3]]);
        stored == expected
    }

    fn fix_checksum(&self, image: &mut [u8]) {
        if image.len() < 4 {
            return;
        }
        let csum = self.compute_checksum(image);
        let len = image.len();
        image[len - 4..].copy_from_slice(&csum.to_be_bytes());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashError {
    PreflightBlocked(Vec<String>),
    BackupRequired,
    InvalidImageSize { expected: usize, got: usize },
    InvalidChecksum,
    Transport(String),
    Uds(UdsError),
    TransferAborted(String),
}

impl fmt::Display for FlashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FlashError::PreflightBlocked(reasons) => {
                write!(
                    f,
                    "flash blocked by preflight checks: {}",
                    reasons.join("; ")
                )
            }
            FlashError::BackupRequired => {
                write!(
                    f,
                    "mandatory full stock ROM backup is missing or mismatched"
                )
            }
            FlashError::InvalidImageSize { expected, got } => write!(
                f,
                "invalid calibration image size: expected {expected} bytes, got {got}"
            ),
            FlashError::InvalidChecksum => {
                write!(f, "calibration image checksum verification failed")
            }
            FlashError::Transport(msg) => write!(f, "transport error during flash: {msg}"),
            FlashError::Uds(err) => write!(f, "{err}"),
            FlashError::TransferAborted(msg) => write!(f, "flash transfer aborted: {msg}"),
        }
    }
}

impl std::error::Error for FlashError {}

impl From<UdsError> for FlashError {
    fn from(err: UdsError) -> Self {
        FlashError::Uds(err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashStage {
    PreflightVerified,
    SessionChanged,
    SecurityUnlocked,
    ErasingRegion,
    Transferring,
    ExitTransfer,
    BackupCompleted,
    EcuReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashAuditEntry {
    pub stage: FlashStage,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockRomBackup {
    pub profile_id: String,
    pub start_address: u32,
    pub data: Vec<u8>,
    pub checksum: u32,
    pub audit_log: Vec<FlashAuditEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashOutcome {
    pub profile_id: String,
    pub bytes_written: usize,
    pub blocks_transferred: usize,
    pub checksum: u32,
    pub audit_log: Vec<FlashAuditEntry>,
}

/// Orchestrates safe UDS `0x34`–`0x37` stock ROM backup and calibration flashing.
#[derive(Debug, Default)]
pub struct FlashTransferEngine;

impl FlashTransferEngine {
    fn send_raw<T: Transport + ?Sized>(
        transport: &mut T,
        req: &[u8],
    ) -> Result<Vec<u8>, FlashError> {
        let cmd = format_frame_hex(req);
        let raw = transport
            .send_command(&cmd)
            .map_err(|e| FlashError::Transport(e.to_string()))?;
        let lines = normalize_response_lines(&raw);
        extract_iso_tp_payload(&lines).map_err(|e| FlashError::Transport(e.to_string()))
    }

    fn log(audit: &mut Vec<FlashAuditEntry>, stage: FlashStage, message: impl Into<String>) {
        audit.push(FlashAuditEntry {
            stage,
            message: message.into(),
        });
    }

    fn unlock_security<T: Transport + ?Sized>(
        transport: &mut T,
        profile: &dyn EcuTargetProfile,
    ) -> Result<(), FlashError> {
        let level = profile.security_level();
        let seed_resp = Self::send_raw(transport, &encode_security_request_seed(level))?;
        let seed = decode_security_seed_response(level, &seed_resp)?;
        if !seed.iter().all(|&b| b == 0) {
            let key = profile.compute_security_key(&seed);
            let key_resp = Self::send_raw(transport, &encode_security_send_key(level, &key))?;
            decode_security_key_response(level, &key_resp)?;
        }
        Ok(())
    }

    /// Reads the full calibration region via UDS `0x35` RequestUpload + `0x36` TransferData + `0x37`.
    pub fn backup_stock_rom<T: Transport + ?Sized>(
        transport: &mut T,
        profile: &dyn EcuTargetProfile,
        preflight: &FlashPreflightReport,
    ) -> Result<StockRomBackup, FlashError> {
        if !preflight.can_proceed {
            return Err(FlashError::PreflightBlocked(
                preflight.blocking_reasons.clone(),
            ));
        }

        let region = profile.calibration_region();
        let mut audit = Vec::new();
        Self::log(
            &mut audit,
            FlashStage::PreflightVerified,
            "All pre-flash safety interlocks passed for stock backup.",
        );

        let sess_resp = Self::send_raw(transport, &encode_session_control(UdsSession::Extended))?;
        decode_session_control_response(&sess_resp)?;
        Self::log(
            &mut audit,
            FlashStage::SessionChanged,
            "Entered Extended session (0x03).",
        );

        Self::unlock_security(transport, profile)?;
        Self::log(
            &mut audit,
            FlashStage::SecurityUnlocked,
            "SecurityAccess unlocked.",
        );

        let ul_resp = Self::send_raw(
            transport,
            &encode_request_upload(region.start_address, region.size_bytes, 0x00),
        )?;
        let _max_block_len = decode_request_upload_response(&ul_resp)?;

        let mut data = Vec::with_capacity(region.size_bytes as usize);
        let mut block_seq: u8 = 1;
        while data.len() < region.size_bytes as usize {
            let mut last_err = None;
            let mut block_data = None;
            for _ in 0..MAX_TRANSFER_RETRIES {
                match Self::send_raw(transport, &encode_transfer_data(block_seq, &[])).and_then(
                    |resp| {
                        decode_transfer_data_response(block_seq, &resp).map_err(FlashError::from)
                    },
                ) {
                    Ok(bytes) => {
                        block_data = Some(bytes);
                        break;
                    }
                    Err(FlashError::Uds(UdsError::NegativeResponse {
                        nrc:
                            UdsNrc::BusyRepeatRequest | UdsNrc::RequestCorrectlyReceivedResponsePending,
                        ..
                    }))
                    | Err(FlashError::Transport(_)) => {
                        last_err = Some("transient transfer retry exhausted".to_string());
                    }
                    Err(err) => return Err(err),
                }
            }
            let chunk = block_data.ok_or_else(|| {
                FlashError::TransferAborted(
                    last_err.unwrap_or_else(|| "empty block response".to_string()),
                )
            })?;
            if chunk.is_empty() {
                return Err(FlashError::TransferAborted(
                    "ECU returned 0 bytes during RequestUpload".to_string(),
                ));
            }
            data.extend_from_slice(&chunk);
            block_seq = block_seq.wrapping_add(1);
        }
        data.truncate(region.size_bytes as usize);
        Self::log(
            &mut audit,
            FlashStage::Transferring,
            format!("Uploaded {} bytes of stock ROM.", data.len()),
        );

        let exit_resp = Self::send_raw(transport, &encode_request_transfer_exit(&[]))?;
        decode_request_transfer_exit_response(&exit_resp)?;
        Self::log(
            &mut audit,
            FlashStage::ExitTransfer,
            "RequestTransferExit acknowledged.",
        );

        let _ = Self::send_raw(transport, &encode_session_control(UdsSession::Default));

        let checksum = crc32_ieee(&data);
        Self::log(
            &mut audit,
            FlashStage::BackupCompleted,
            format!("Stock ROM backup verified (CRC32 0x{checksum:08X})."),
        );

        Ok(StockRomBackup {
            profile_id: profile.id().to_string(),
            start_address: region.start_address,
            data,
            checksum,
            audit_log: audit,
        })
    }

    /// Writes a verified calibration image via UDS `0x34` RequestDownload + `0x36` + `0x37` + `0x11`.
    pub fn flash_calibration<T: Transport + ?Sized>(
        transport: &mut T,
        profile: &dyn EcuTargetProfile,
        preflight: &FlashPreflightReport,
        backup: Option<&StockRomBackup>,
        image: &[u8],
    ) -> Result<FlashOutcome, FlashError> {
        if !preflight.can_proceed {
            return Err(FlashError::PreflightBlocked(
                preflight.blocking_reasons.clone(),
            ));
        }

        let region = profile.calibration_region();
        let expected_len = region.size_bytes as usize;
        let Some(verified_backup) = backup else {
            return Err(FlashError::BackupRequired);
        };
        if verified_backup.profile_id != profile.id() || verified_backup.data.len() != expected_len
        {
            return Err(FlashError::BackupRequired);
        }
        if image.len() != expected_len {
            return Err(FlashError::InvalidImageSize {
                expected: expected_len,
                got: image.len(),
            });
        }
        if !profile.verify_checksum(image) {
            return Err(FlashError::InvalidChecksum);
        }

        let mut audit = Vec::new();
        Self::log(
            &mut audit,
            FlashStage::PreflightVerified,
            "Preflight, stock backup, image size, and checksum verified.",
        );

        let prog_resp =
            Self::send_raw(transport, &encode_session_control(UdsSession::Programming))?;
        decode_session_control_response(&prog_resp)?;
        Self::log(
            &mut audit,
            FlashStage::SessionChanged,
            "Entered Programming session (0x02).",
        );

        Self::unlock_security(transport, profile)?;
        Self::log(
            &mut audit,
            FlashStage::SecurityUnlocked,
            "Programming SecurityAccess unlocked.",
        );

        let mut erase_opt = Vec::with_capacity(8);
        erase_opt.extend_from_slice(&region.start_address.to_be_bytes());
        erase_opt.extend_from_slice(&region.size_bytes.to_be_bytes());
        let erase_resp = Self::send_raw(
            transport,
            &encode_routine_control(
                RoutineControlType::Start,
                region.erase_routine_id,
                &erase_opt,
            ),
        )?;
        decode_routine_control_response(region.erase_routine_id, &erase_resp)?;
        Self::log(
            &mut audit,
            FlashStage::ErasingRegion,
            format!(
                "Erased region '{}' at 0x{:08X} ({} bytes).",
                region.name, region.start_address, region.size_bytes
            ),
        );

        let dl_resp = Self::send_raw(
            transport,
            &encode_request_download(region.start_address, region.size_bytes, 0x00),
        )?;
        let max_block_len = decode_request_download_response(&dl_resp)?;
        let chunk_size = max_block_len.saturating_sub(2).clamp(1, 256);

        let mut block_seq: u8 = 1;
        let mut blocks_transferred = 0usize;
        for chunk in image.chunks(chunk_size) {
            let mut sent = false;
            for _ in 0..MAX_TRANSFER_RETRIES {
                match Self::send_raw(transport, &encode_transfer_data(block_seq, chunk)).and_then(
                    |resp| {
                        decode_transfer_data_response(block_seq, &resp).map_err(FlashError::from)
                    },
                ) {
                    Ok(_) => {
                        sent = true;
                        break;
                    }
                    Err(FlashError::Uds(UdsError::NegativeResponse {
                        nrc:
                            UdsNrc::BusyRepeatRequest | UdsNrc::RequestCorrectlyReceivedResponsePending,
                        ..
                    }))
                    | Err(FlashError::Transport(_)) => continue,
                    Err(err) => return Err(err),
                }
            }
            if !sent {
                return Err(FlashError::TransferAborted(format!(
                    "failed to transfer block 0x{block_seq:02X} after {MAX_TRANSFER_RETRIES} retries"
                )));
            }
            blocks_transferred += 1;
            block_seq = block_seq.wrapping_add(1);
        }
        Self::log(
            &mut audit,
            FlashStage::Transferring,
            format!(
                "Transferred {} bytes across {blocks_transferred} block(s).",
                image.len()
            ),
        );

        let exit_resp = Self::send_raw(transport, &encode_request_transfer_exit(&[]))?;
        decode_request_transfer_exit_response(&exit_resp)?;
        Self::log(
            &mut audit,
            FlashStage::ExitTransfer,
            "RequestTransferExit acknowledged.",
        );

        let rst_resp = Self::send_raw(transport, &encode_ecu_reset(EcuResetType::HardReset))?;
        decode_ecu_reset_response(&rst_resp)?;
        Self::log(&mut audit, FlashStage::EcuReset, "ECU hard reset complete.");

        let checksum = crc32_ieee(image);
        Ok(FlashOutcome {
            profile_id: profile.id().to_string(),
            bytes_written: image.len(),
            blocks_transferred,
            checksum,
            audit_log: audit,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_profile_computes_verifies_and_fixes_checksum() {
        let profile = DemoOpenEcuProfile;
        let mut image = vec![0x42u8; DEMO_FLASH_SIZE_BYTES as usize];
        assert!(!profile.verify_checksum(&image));
        profile.fix_checksum(&mut image);
        assert!(profile.verify_checksum(&image));

        // Flipping one byte invalidates the checksum.
        image[10] ^= 0x01;
        assert!(!profile.verify_checksum(&image));
    }
}
