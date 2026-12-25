//! Bidirectional ISO-TP (ISO 15765-2) framing: TX segmentation, Flow Control,
//! and stateful RX reassembly for multi-frame CAN/UDS exchanges.

use std::fmt;

/// Maximum 12-bit ISO-TP message length in standard addressing.
pub const MAX_ISO_TP_PAYLOAD_LEN: usize = 4095;
/// Maximum payload bytes carried in a single frame (SF).
const MAX_SINGLE_FRAME_DATA: usize = 7;
/// Data bytes carried in a first frame (FF) after the 2-byte PCI header.
const FIRST_FRAME_DATA: usize = 6;
/// Maximum data bytes carried in a consecutive frame (CF) after the 1-byte PCI header.
const CONSECUTIVE_FRAME_DATA: usize = 7;
/// Standard classic CAN frame width.
const CAN_FRAME_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsoTpError {
    EmptyPayload,
    PayloadTooLarge { len: usize, max: usize },
    InvalidFrame(String),
    UnexpectedFrameType(u8),
    InvalidFlowStatus(u8),
    SequenceMismatch { expected: u8, got: u8 },
    FlowOverflow,
    IncompletePayload { expected: usize, got: usize },
}

impl fmt::Display for IsoTpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IsoTpError::EmptyPayload => write!(f, "ISO-TP payload must not be empty"),
            IsoTpError::PayloadTooLarge { len, max } => {
                write!(f, "ISO-TP payload too large: {len} bytes (max {max})")
            }
            IsoTpError::InvalidFrame(msg) => write!(f, "invalid ISO-TP frame: {msg}"),
            IsoTpError::UnexpectedFrameType(ft) => {
                write!(f, "unexpected ISO-TP frame type nibble: 0x{ft:X}")
            }
            IsoTpError::InvalidFlowStatus(fs) => {
                write!(f, "invalid ISO-TP flow status: 0x{fs:X}")
            }
            IsoTpError::SequenceMismatch { expected, got } => write!(
                f,
                "ISO-TP sequence mismatch: expected 0x{expected:X}, got 0x{got:X}"
            ),
            IsoTpError::FlowOverflow => write!(f, "receiver signaled ISO-TP buffer overflow"),
            IsoTpError::IncompletePayload { expected, got } => {
                write!(
                    f,
                    "incomplete ISO-TP payload: expected {expected} bytes, got {got}"
                )
            }
        }
    }
}

impl std::error::Error for IsoTpError {}

/// ISO-TP Flow Control (FC) status values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FlowStatus {
    ContinueToSend = 0,
    Wait = 1,
    Overflow = 2,
}

impl TryFrom<u8> for FlowStatus {
    type Error = IsoTpError;

    fn try_from(raw: u8) -> Result<Self, Self::Error> {
        match raw {
            0 => Ok(FlowStatus::ContinueToSend),
            1 => Ok(FlowStatus::Wait),
            2 => Ok(FlowStatus::Overflow),
            other => Err(IsoTpError::InvalidFlowStatus(other)),
        }
    }
}

/// ISO-TP Flow Control (0x3N) parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowControl {
    pub status: FlowStatus,
    pub block_size: u8,
    pub st_min_raw: u8,
}

impl FlowControl {
    /// Creates a `ContinueToSend` flow-control frame.
    pub fn cts(block_size: u8, st_min_raw: u8) -> Self {
        Self {
            status: FlowStatus::ContinueToSend,
            block_size,
            st_min_raw,
        }
    }

    /// Converts the raw `STmin` byte into microseconds per ISO 15765-2.
    pub fn st_min_us(&self) -> u32 {
        match self.st_min_raw {
            0x00..=0x7F => (self.st_min_raw as u32) * 1_000,
            0xF1..=0xF9 => ((self.st_min_raw - 0xF0) as u32) * 100,
            _ => 127_000,
        }
    }

    pub fn encode(&self, pad_byte: Option<u8>) -> Vec<u8> {
        let mut frame = vec![0x30 | (self.status as u8), self.block_size, self.st_min_raw];
        apply_padding(&mut frame, pad_byte);
        frame
    }

    pub fn decode(frame: &[u8]) -> Result<Self, IsoTpError> {
        if frame.len() < 3 {
            return Err(IsoTpError::InvalidFrame(
                "flow control frame shorter than 3 bytes".to_string(),
            ));
        }
        let pci = frame[0] >> 4;
        if pci != 0x03 {
            return Err(IsoTpError::UnexpectedFrameType(pci));
        }
        let status = FlowStatus::try_from(frame[0] & 0x0F)?;
        Ok(Self {
            status,
            block_size: frame[1],
            st_min_raw: frame[2],
        })
    }
}

/// Decoded ISO-TP (ISO 15765-2) CAN frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IsoTpFrame {
    Single(Vec<u8>),
    First { total_len: u16, data: Vec<u8> },
    Consecutive { seq: u8, data: Vec<u8> },
    FlowControl(FlowControl),
}

impl IsoTpFrame {
    pub fn encode(&self, pad_byte: Option<u8>) -> Vec<u8> {
        let mut out = match self {
            IsoTpFrame::Single(data) => {
                let mut v = Vec::with_capacity(1 + data.len());
                v.push(data.len() as u8 & 0x0F);
                v.extend_from_slice(data);
                v
            }
            IsoTpFrame::First { total_len, data } => {
                let len = *total_len;
                let mut v = Vec::with_capacity(2 + data.len());
                v.push(0x10 | (((len >> 8) as u8) & 0x0F));
                v.push((len & 0xFF) as u8);
                v.extend_from_slice(data);
                v
            }
            IsoTpFrame::Consecutive { seq, data } => {
                let mut v = Vec::with_capacity(1 + data.len());
                v.push(0x20 | (seq & 0x0F));
                v.extend_from_slice(data);
                v
            }
            IsoTpFrame::FlowControl(fc) => {
                return fc.encode(pad_byte);
            }
        };
        apply_padding(&mut out, pad_byte);
        out
    }

    pub fn decode(frame: &[u8]) -> Result<Self, IsoTpError> {
        if frame.is_empty() {
            return Err(IsoTpError::InvalidFrame("empty frame".to_string()));
        }
        let pci = frame[0] >> 4;
        let low = frame[0] & 0x0F;
        match pci {
            0x00 => {
                let len = low as usize;
                if len == 0 || len > MAX_SINGLE_FRAME_DATA || frame.len() < 1 + len {
                    return Err(IsoTpError::InvalidFrame(format!(
                        "invalid single frame length {len} for {} bytes",
                        frame.len()
                    )));
                }
                Ok(IsoTpFrame::Single(frame[1..1 + len].to_vec()))
            }
            0x01 => {
                if frame.len() < 2 {
                    return Err(IsoTpError::InvalidFrame(
                        "first frame shorter than 2 bytes".to_string(),
                    ));
                }
                let total_len = ((low as u16) << 8) | (frame[1] as u16);
                if (total_len as usize) <= MAX_SINGLE_FRAME_DATA {
                    return Err(IsoTpError::InvalidFrame(format!(
                        "first frame total length {total_len} must exceed {MAX_SINGLE_FRAME_DATA}"
                    )));
                }
                Ok(IsoTpFrame::First {
                    total_len,
                    data: frame[2..].to_vec(),
                })
            }
            0x02 => Ok(IsoTpFrame::Consecutive {
                seq: low,
                data: frame[1..].to_vec(),
            }),
            0x03 => Ok(IsoTpFrame::FlowControl(FlowControl::decode(frame)?)),
            other => Err(IsoTpError::UnexpectedFrameType(other)),
        }
    }
}

fn apply_padding(frame: &mut Vec<u8>, pad_byte: Option<u8>) {
    if let Some(pad) = pad_byte {
        if frame.len() < CAN_FRAME_LEN {
            frame.resize(CAN_FRAME_LEN, pad);
        }
    }
}

/// Segments a raw payload into ISO-TP SF or FF + CF CAN frames.
pub fn segment_iso_tp_payload(
    payload: &[u8],
    pad_byte: Option<u8>,
) -> Result<Vec<Vec<u8>>, IsoTpError> {
    if payload.is_empty() {
        return Err(IsoTpError::EmptyPayload);
    }
    if payload.len() > MAX_ISO_TP_PAYLOAD_LEN {
        return Err(IsoTpError::PayloadTooLarge {
            len: payload.len(),
            max: MAX_ISO_TP_PAYLOAD_LEN,
        });
    }

    if payload.len() <= MAX_SINGLE_FRAME_DATA {
        return Ok(vec![IsoTpFrame::Single(payload.to_vec()).encode(pad_byte)]);
    }

    let mut frames = Vec::new();
    let total_len = payload.len() as u16;
    frames.push(
        IsoTpFrame::First {
            total_len,
            data: payload[..FIRST_FRAME_DATA].to_vec(),
        }
        .encode(pad_byte),
    );

    let mut seq: u8 = 1;
    for chunk in payload[FIRST_FRAME_DATA..].chunks(CONSECUTIVE_FRAME_DATA) {
        frames.push(
            IsoTpFrame::Consecutive {
                seq,
                data: chunk.to_vec(),
            }
            .encode(pad_byte),
        );
        seq = (seq + 1) & 0x0F;
    }

    Ok(frames)
}

/// Formats raw frame bytes as uppercase hex with no separators.
pub fn format_frame_hex(frame: &[u8]) -> String {
    let mut out = String::with_capacity(frame.len() * 2);
    for b in frame {
        use std::fmt::Write;
        let _ = write!(out, "{b:02X}");
    }
    out
}

/// Stateful TX session honoring receiver Flow Control frames (`CTS`, `WAIT`, `OVFLW`, `block_size`).
#[derive(Debug, Clone)]
pub struct IsoTpTxSession {
    frames: Vec<Vec<u8>>,
    next_index: usize,
}

impl IsoTpTxSession {
    pub fn new(payload: &[u8], pad_byte: Option<u8>) -> Result<Self, IsoTpError> {
        Ok(Self {
            frames: segment_iso_tp_payload(payload, pad_byte)?,
            next_index: 0,
        })
    }

    /// Returns the initial frame (`SF` or `FF`) to transmit.
    pub fn initial_frame(&mut self) -> Option<Vec<u8>> {
        if self.next_index == 0 {
            let frame = self.frames.first().cloned()?;
            self.next_index = 1;
            Some(frame)
        } else {
            None
        }
    }

    /// Handles a receiver Flow Control frame and returns the next burst of consecutive frames.
    pub fn on_flow_control(&mut self, fc: FlowControl) -> Result<Vec<Vec<u8>>, IsoTpError> {
        match fc.status {
            FlowStatus::Overflow => Err(IsoTpError::FlowOverflow),
            FlowStatus::Wait => Ok(Vec::new()),
            FlowStatus::ContinueToSend => {
                if self.is_complete() {
                    return Ok(Vec::new());
                }
                let remaining = self.frames.len() - self.next_index;
                let count = if fc.block_size == 0 {
                    remaining
                } else {
                    remaining.min(fc.block_size as usize)
                };
                let end = self.next_index + count;
                let burst = self.frames[self.next_index..end].to_vec();
                self.next_index = end;
                Ok(burst)
            }
        }
    }

    pub fn is_complete(&self) -> bool {
        self.next_index >= self.frames.len()
    }

    pub fn remaining_frames(&self) -> usize {
        self.frames.len().saturating_sub(self.next_index)
    }
}

/// Stateful RX reassembler for incoming ISO-TP frames (`SF`, `FF`, `CF`).
#[derive(Debug, Default, Clone)]
pub struct IsoTpRxReassembler {
    expected_len: Option<usize>,
    expected_seq: u8,
    buffer: Vec<u8>,
    needs_fc: bool,
}

impl IsoTpRxReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a received CAN frame and returns the full payload once complete.
    pub fn feed_frame(&mut self, raw: &[u8]) -> Result<Option<Vec<u8>>, IsoTpError> {
        match IsoTpFrame::decode(raw)? {
            IsoTpFrame::Single(data) => {
                self.reset();
                Ok(Some(data))
            }
            IsoTpFrame::First { total_len, data } => {
                self.expected_len = Some(total_len as usize);
                self.expected_seq = 1;
                self.buffer = data;
                self.needs_fc = true;
                if self.buffer.len() >= total_len as usize {
                    self.buffer.truncate(total_len as usize);
                    let completed = std::mem::take(&mut self.buffer);
                    self.reset();
                    Ok(Some(completed))
                } else {
                    Ok(None)
                }
            }
            IsoTpFrame::Consecutive { seq, data } => {
                let Some(expected_len) = self.expected_len else {
                    return Err(IsoTpError::InvalidFrame(
                        "unexpected consecutive frame without prior first frame".to_string(),
                    ));
                };
                if seq != self.expected_seq {
                    let expected = self.expected_seq;
                    self.reset();
                    return Err(IsoTpError::SequenceMismatch { expected, got: seq });
                }
                self.needs_fc = false;
                self.expected_seq = (self.expected_seq + 1) & 0x0F;
                self.buffer.extend_from_slice(&data);
                if self.buffer.len() >= expected_len {
                    self.buffer.truncate(expected_len);
                    let completed = std::mem::take(&mut self.buffer);
                    self.reset();
                    Ok(Some(completed))
                } else {
                    Ok(None)
                }
            }
            IsoTpFrame::FlowControl(_) => Err(IsoTpError::UnexpectedFrameType(0x03)),
        }
    }

    /// True immediately after receiving a First Frame until the next Consecutive Frame arrives.
    pub fn needs_flow_control(&self) -> bool {
        self.needs_fc
    }

    pub fn reset(&mut self) {
        self.expected_len = None;
        self.expected_seq = 0;
        self.buffer.clear();
        self.needs_fc = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_frame_roundtrip_with_and_without_padding() {
        let payload = vec![0x22, 0xF1, 0x90];
        let unpadded = segment_iso_tp_payload(&payload, None).unwrap();
        assert_eq!(unpadded.len(), 1);
        assert_eq!(unpadded[0], vec![0x03, 0x22, 0xF1, 0x90]);
        assert_eq!(format_frame_hex(&unpadded[0]), "0322F190");

        let padded = segment_iso_tp_payload(&payload, Some(0xCC)).unwrap();
        assert_eq!(padded.len(), 1);
        assert_eq!(
            padded[0],
            vec![0x03, 0x22, 0xF1, 0x90, 0xCC, 0xCC, 0xCC, 0xCC]
        );

        let mut rx = IsoTpRxReassembler::new();
        assert_eq!(rx.feed_frame(&padded[0]).unwrap(), Some(payload));
        assert!(!rx.needs_flow_control());
    }

    #[test]
    fn multiframe_roundtrip_wraps_sequence_number_past_0f() {
        // 130 bytes -> FF (6 bytes) + 18 CFs (ceil(124/7) = 18), wrapping 0x0F -> 0x00 -> 0x01 -> 0x02.
        let payload: Vec<u8> = (0..130u8).collect();
        let frames = segment_iso_tp_payload(&payload, Some(0xAA)).unwrap();
        assert_eq!(frames.len(), 19);
        assert_eq!(frames[16][0], 0x20); // wrap after 0x2F

        let mut rx = IsoTpRxReassembler::new();
        assert_eq!(rx.feed_frame(&frames[0]).unwrap(), None);
        assert!(rx.needs_flow_control());

        let mut result = None;
        for f in &frames[1..] {
            result = rx.feed_frame(f).unwrap();
            assert!(!rx.needs_flow_control());
        }
        assert_eq!(result, Some(payload));
    }

    #[test]
    fn flow_control_encode_decode_and_st_min() {
        let fc_ms = FlowControl::cts(4, 0x14);
        assert_eq!(fc_ms.st_min_us(), 20_000);
        let encoded = fc_ms.encode(Some(0x00));
        assert_eq!(
            encoded,
            vec![0x30, 0x04, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(FlowControl::decode(&encoded).unwrap(), fc_ms);

        let fc_us = FlowControl::cts(0, 0xF5);
        assert_eq!(fc_us.st_min_us(), 500);

        let fc_reserved = FlowControl::cts(0, 0x80);
        assert_eq!(fc_reserved.st_min_us(), 127_000);
    }

    #[test]
    fn tx_session_respects_block_size_wait_and_overflow() {
        let payload: Vec<u8> = (0..40u8).collect(); // FF + 5 CFs = 6 frames total
        let mut tx = IsoTpTxSession::new(&payload, None).unwrap();
        assert_eq!(tx.remaining_frames(), 6);

        let ff = tx.initial_frame().unwrap();
        assert_eq!(ff[0] >> 4, 0x01);
        assert_eq!(tx.remaining_frames(), 5);

        // WAIT returns no frames without advancing.
        let wait_fc = FlowControl {
            status: FlowStatus::Wait,
            block_size: 0,
            st_min_raw: 0,
        };
        assert!(tx.on_flow_control(wait_fc).unwrap().is_empty());
        assert_eq!(tx.remaining_frames(), 5);

        // CTS with block_size=2 sends 2 CFs.
        let burst1 = tx.on_flow_control(FlowControl::cts(2, 0)).unwrap();
        assert_eq!(burst1.len(), 2);
        assert_eq!(tx.remaining_frames(), 3);

        // CTS with block_size=0 sends all remaining 3 CFs.
        let burst2 = tx.on_flow_control(FlowControl::cts(0, 0)).unwrap();
        assert_eq!(burst2.len(), 3);
        assert!(tx.is_complete());

        // Overflow signals error.
        let mut tx2 = IsoTpTxSession::new(&payload, None).unwrap();
        tx2.initial_frame();
        let ovflw = FlowControl {
            status: FlowStatus::Overflow,
            block_size: 0,
            st_min_raw: 0,
        };
        assert_eq!(tx2.on_flow_control(ovflw), Err(IsoTpError::FlowOverflow));
    }

    #[test]
    fn rejects_invalid_payloads_and_sequence_errors() {
        assert_eq!(
            segment_iso_tp_payload(&[], None),
            Err(IsoTpError::EmptyPayload)
        );
        let too_big = vec![0u8; MAX_ISO_TP_PAYLOAD_LEN + 1];
        assert_eq!(
            segment_iso_tp_payload(&too_big, None),
            Err(IsoTpError::PayloadTooLarge {
                len: MAX_ISO_TP_PAYLOAD_LEN + 1,
                max: MAX_ISO_TP_PAYLOAD_LEN
            })
        );
        assert_eq!(
            FlowControl::decode(&[0x35, 0x00, 0x00]),
            Err(IsoTpError::InvalidFlowStatus(5))
        );

        let frames = segment_iso_tp_payload(&[1u8; 20], None).unwrap();
        let mut rx = IsoTpRxReassembler::new();
        assert_eq!(rx.feed_frame(&frames[0]).unwrap(), None);
        assert_eq!(
            rx.feed_frame(&frames[2]),
            Err(IsoTpError::SequenceMismatch {
                expected: 1,
                got: 2
            })
        );
    }
}
