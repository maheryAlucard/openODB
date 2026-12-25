use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    InvalidHex(String),
    OddHexLength,
    EmptyResponse,
    UnsupportedMultiFrame,
    SequenceMismatch { expected: u8, got: u8 },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::InvalidHex(s) => write!(f, "invalid hex sequence: {s}"),
            FrameError::OddHexLength => write!(f, "hex payload has odd number of nibbles"),
            FrameError::EmptyResponse => write!(f, "empty OBD response"),
            FrameError::UnsupportedMultiFrame => {
                write!(f, "unsupported or incomplete ISO-TP multi-frame sequence")
            }
            FrameError::SequenceMismatch { expected, got } => write!(
                f,
                "ISO-TP consecutive frame sequence mismatch: expected {expected:X}, got {got:X}"
            ),
        }
    }
}

impl std::error::Error for FrameError {}

/// Parses ASCII hex bytes (ignoring spaces and tabs) into a byte vector.
pub fn parse_hex_bytes(input: &str) -> Result<Vec<u8>, FrameError> {
    let cleaned: String = input.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if !cleaned.len().is_multiple_of(2) {
        return Err(FrameError::OddHexLength);
    }

    let mut out = Vec::with_capacity(cleaned.len() / 2);
    let bytes = cleaned.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0]).ok_or_else(|| FrameError::InvalidHex(cleaned.clone()))?;
        let lo = hex_nibble(pair[1]).ok_or_else(|| FrameError::InvalidHex(cleaned.clone()))?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Cleans a raw ELM327 response into normalized uppercase hex lines.
///
/// Strips prompts (`>`), empty lines, status chatter (`SEARCHING...`, `BUS INIT`),
/// and optional 11-bit CAN headers (e.g. `7E8`).
pub fn normalize_response_lines(raw: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_line in raw.replace('\r', "\n").split('\n') {
        let trimmed = raw_line.replace('>', "").trim().to_ascii_uppercase();
        if trimmed.is_empty()
            || trimmed.starts_with("SEARCHING")
            || trimmed.starts_with("BUS INIT")
            || trimmed == "STOPPED"
            || trimmed == "OK"
        {
            continue;
        }
        let compact: String = trimmed
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();
        let stripped = strip_can_header(&compact);
        if !stripped.is_empty() {
            lines.push(stripped.to_string());
        }
    }
    lines
}

/// Removes optional response headers (11-bit CAN, 29-bit CAN, ISO 9141-2, or KWP2000)
/// and trailing ISO/KWP checksum byte when present.
fn strip_can_header(compact: &str) -> &str {
    // 11-bit CAN response header (7E8..7EF)
    if compact.len() > 5
        && compact.starts_with("7E")
        && matches!(compact.as_bytes().get(2), Some(b'8'..=b'F'))
        && (compact.len() - 3).is_multiple_of(2)
    {
        return &compact[3..];
    }
    // 29-bit CAN response header (18DAF1xx)
    if compact.len() > 10 && compact.starts_with("18DAF1") && (compact.len() - 8).is_multiple_of(2)
    {
        return &compact[8..];
    }
    // ISO 9141-2 (486B<ecu><payload><csum>) and KWP2000 (8<len>F1<ecu><payload><csum>)
    if compact.len() >= 12 && compact.len().is_multiple_of(2) {
        let is_iso9141 = compact.starts_with("486B");
        let is_kwp2000 = compact.starts_with('8') && &compact[2..4] == "F1";
        if is_iso9141 || is_kwp2000 {
            let body = &compact[6..compact.len() - 2];
            if is_valid_obd_response_prefix(body) {
                return body;
            }
        }
    }
    compact
}

fn is_valid_obd_response_prefix(hex: &str) -> bool {
    matches!(
        hex.get(..2),
        Some("41" | "42" | "43" | "44" | "46" | "47" | "49" | "4A")
    )
}

/// Extracts an OBD payload from single-line or basic ELM327/ISO-TP multi-frame lines.
///
/// Handles:
/// - Raw response bytes (e.g. `410C1AF8`)
/// - ELM327 multiline frames with length header (`014` followed by `0: 49 02 01 ...`, `1: ...`)
/// - ISO-TP first/consecutive frames (`10 14 49 02 ...`, `21 ...`, `22 ...`)
pub fn extract_iso_tp_payload(lines: &[String]) -> Result<Vec<u8>, FrameError> {
    if lines.is_empty() {
        return Err(FrameError::EmptyResponse);
    }

    // ELM327 indexed multi-line format: "0:490201..." / "1:..."
    if lines.iter().any(|l| l.contains(':')) {
        let mut combined = Vec::new();
        for line in lines {
            if let Some((_, rest)) = line.split_once(':') {
                combined.extend(parse_hex_bytes(rest)?);
            }
        }
        return if combined.is_empty() {
            Err(FrameError::UnsupportedMultiFrame)
        } else {
            Ok(combined)
        };
    }

    if lines.len() == 1 {
        let bytes = parse_hex_bytes(&lines[0])?;
        if bytes.is_empty() {
            return Err(FrameError::EmptyResponse);
        }
        return Ok(bytes);
    }

    // Raw ISO-TP multi-frame (FF = 0x1N, CF = 0x2N with strictly incrementing seq mod 16)
    let first = parse_hex_bytes(&lines[0])?;
    if first.len() >= 2 && (first[0] & 0xF0) == 0x10 {
        let expected_len = (((first[0] & 0x0F) as usize) << 8) | (first[1] as usize);
        let mut payload = first[2..].to_vec();
        let mut expected_seq: u8 = 1;
        for line in &lines[1..] {
            let cf = parse_hex_bytes(line)?;
            if cf.is_empty() || (cf[0] & 0xF0) != 0x20 {
                return Err(FrameError::UnsupportedMultiFrame);
            }
            let got_seq = cf[0] & 0x0F;
            if got_seq != expected_seq {
                return Err(FrameError::SequenceMismatch {
                    expected: expected_seq,
                    got: got_seq,
                });
            }
            expected_seq = (expected_seq + 1) & 0x0F;
            payload.extend_from_slice(&cf[1..]);
        }
        payload.truncate(expected_len);
        return Ok(payload);
    }

    // Fallback: concatenate single-ECU frames when lines are already plain hex bytes.
    let mut combined = Vec::new();
    for line in lines {
        combined.extend(parse_hex_bytes(line)?);
    }
    Ok(combined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_with_spaces() {
        assert_eq!(
            parse_hex_bytes("41 0C 1A F8").unwrap(),
            vec![0x41, 0x0C, 0x1A, 0xF8]
        );
    }

    #[test]
    fn normalizes_elm_chatter_and_can_header() {
        let raw = "SEARCHING...\r\n7E8 41 0C 1A F8\r\n>";
        let lines = normalize_response_lines(raw);
        assert_eq!(lines, vec!["410C1AF8"]);
    }

    #[test]
    fn extracts_elm_indexed_multiframe() {
        let lines = vec![
            "014".to_string(),
            "0:490201314847".to_string(),
            "1:434D3832363333".to_string(),
            "2:41303034333532".to_string(),
        ];
        let payload = extract_iso_tp_payload(&lines).unwrap();
        assert_eq!(&payload[..3], &[0x49, 0x02, 0x01]);
        assert_eq!(payload.len(), 20);
    }

    #[test]
    fn extracts_raw_iso_tp_multiframe() {
        let lines = vec![
            "1014490201314847".to_string(),
            "21434D3832363333".to_string(),
            "2241303034333532".to_string(),
        ];
        let payload = extract_iso_tp_payload(&lines).unwrap();
        assert_eq!(&payload[..3], &[0x49, 0x02, 0x01]);
        assert_eq!(payload.len(), 20);
    }

    #[test]
    fn rejects_out_of_order_iso_tp_sequence() {
        let lines = vec![
            "1014490201314847".to_string(),
            "22434D3832363333".to_string(),
        ];
        assert_eq!(
            extract_iso_tp_payload(&lines),
            Err(FrameError::SequenceMismatch {
                expected: 1,
                got: 2
            })
        );
    }

    #[test]
    fn strips_iso9141_kwp2000_and_29bit_can_headers() {
        // ISO 9141-2: 48 6B 10 41 0C 1A F8 <checksum>
        let iso = normalize_response_lines("48 6B 10 41 0C 1A F8 6A\r>");
        assert_eq!(iso, vec!["410C1AF8"]);

        // KWP2000: 84 F1 10 41 0D 3C <checksum>
        let kwp = normalize_response_lines("84 F1 10 41 0D 3C 99\r>");
        assert_eq!(kwp, vec!["410D3C"]);

        // 29-bit CAN: 18DAF110 41 05 82
        let can29 = normalize_response_lines("18DAF110 41 05 82\r>");
        assert_eq!(can29, vec!["410582"]);
    }

    #[test]
    fn vehicle_protocol_matrix_covers_can11_can29_iso9141_and_kwp2000() {
        // CAN 11-bit 500k (standard post-2008): header 7E8
        let can11 = normalize_response_lines("SEARCHING...\r\n7E8 41 0C 1A F8\r\n>");
        assert_eq!(can11, vec!["410C1AF8"]);
        assert_eq!(
            extract_iso_tp_payload(&can11).unwrap(),
            vec![0x41, 0x0C, 0x1A, 0xF8]
        );

        // CAN 29-bit 500k: header 18DAF110
        let can29 = normalize_response_lines("18DAF110 41 0D 50\r>");
        assert_eq!(can29, vec!["410D50"]);
        assert_eq!(
            extract_iso_tp_payload(&can29).unwrap(),
            vec![0x41, 0x0D, 0x50]
        );

        // ISO 9141-2: header 48 6B 10 + trailing checksum byte
        let iso9141 = normalize_response_lines("BUS INIT: ...OK\r\n48 6B 10 41 05 82 55\r>");
        assert_eq!(iso9141, vec!["410582"]);
        assert_eq!(
            extract_iso_tp_payload(&iso9141).unwrap(),
            vec![0x41, 0x05, 0x82]
        );

        // KWP2000 (ISO 14230-4): header 84 F1 10 + trailing checksum byte
        let kwp2000 = normalize_response_lines("84 F1 10 41 0B 64 C1\r>");
        assert_eq!(kwp2000, vec!["410B64"]);
        assert_eq!(
            extract_iso_tp_payload(&kwp2000).unwrap(),
            vec![0x41, 0x0B, 0x64]
        );
    }
}
