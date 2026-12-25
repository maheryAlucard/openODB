//! CSV session replay transport feeding recorded drives back through the live engine.

use std::collections::HashMap;

use obd_protocol::parse_hex_bytes;

use crate::transport::{Transport, TransportError};

#[derive(Debug, Clone)]
struct ReplayRow {
    values_by_pid: HashMap<u8, f64>,
}

/// Replays an OpenOBD CSV session (`timestamp_ms,RPM,VSS,ECT,VOLT,STFT1,MAF,...`)
/// as a virtual ELM327 transport.
#[derive(Debug, Clone)]
pub struct ReplayTransport {
    rows: Vec<ReplayRow>,
    cursor: usize,
    vin: String,
    loop_playback: bool,
}

impl ReplayTransport {
    pub fn from_csv(csv: &str) -> Result<Self, String> {
        let mut lines = csv.lines().map(str::trim).filter(|l| !l.is_empty());
        let header = lines
            .next()
            .ok_or_else(|| "CSV replay data is empty".to_string())?;
        let columns: Vec<(usize, u8)> = header
            .split(',')
            .enumerate()
            .filter_map(|(idx, col)| short_name_to_pid(col.trim()).map(|pid| (idx, pid)))
            .collect();
        if columns.is_empty() {
            return Err("CSV header contains no recognized OBD PID columns".to_string());
        }

        let mut rows = Vec::new();
        for line in lines {
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            let mut values_by_pid = HashMap::new();
            for &(col_idx, pid) in &columns {
                if let Some(raw) = parts.get(col_idx) {
                    if let Ok(val) = raw.parse::<f64>() {
                        values_by_pid.insert(pid, val);
                    }
                }
            }
            if !values_by_pid.is_empty() {
                rows.push(ReplayRow { values_by_pid });
            }
        }
        if rows.is_empty() {
            return Err("CSV replay contains no numeric telemetry rows".to_string());
        }

        Ok(Self {
            rows,
            cursor: 0,
            vin: "REPLAY00000000001".to_string(),
            loop_playback: true,
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn reset(&mut self) {
        self.cursor = 0;
    }

    pub fn with_looping(mut self, loop_playback: bool) -> Self {
        self.loop_playback = loop_playback;
        self
    }

    fn advance(&mut self) {
        if self.cursor + 1 < self.rows.len() {
            self.cursor += 1;
        } else if self.loop_playback {
            self.cursor = 0;
        }
    }

    fn encode_pid(pid: u8, value: f64) -> Option<String> {
        match pid {
            0x04 | 0x11 | 0x2C | 0x2F => {
                let a = (value * 255.0 / 100.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("{pid:02X}{a:02X}"))
            }
            0x05 | 0x0F | 0x46 | 0x5C => {
                let a = (value + 40.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("{pid:02X}{a:02X}"))
            }
            0x06..=0x09 => {
                let a = ((value * 128.0 / 100.0) + 128.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("{pid:02X}{a:02X}"))
            }
            0x0B | 0x0D | 0x33 => {
                let a = value.round().clamp(0.0, 255.0) as u8;
                Some(format!("{pid:02X}{a:02X}"))
            }
            0x0C => {
                let raw = (value * 4.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("0C{raw:04X}"))
            }
            0x0E => {
                let a = ((value + 64.0) * 2.0).round().clamp(0.0, 255.0) as u8;
                Some(format!("0E{a:02X}"))
            }
            0x10 => {
                let raw = (value * 100.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("10{raw:04X}"))
            }
            0x42 => {
                let raw = (value * 1000.0).round().clamp(0.0, 65535.0) as u16;
                Some(format!("42{raw:04X}"))
            }
            _ => None,
        }
    }
}

fn short_name_to_pid(name: &str) -> Option<u8> {
    match name.to_ascii_uppercase().as_str() {
        "LOAD" => Some(0x04),
        "ECT" => Some(0x05),
        "STFT1" => Some(0x06),
        "LTFT1" => Some(0x07),
        "STFT2" => Some(0x08),
        "LTFT2" => Some(0x09),
        "MAP" => Some(0x0B),
        "RPM" => Some(0x0C),
        "VSS" => Some(0x0D),
        "TIMING" => Some(0x0E),
        "IAT" => Some(0x0F),
        "MAF" => Some(0x10),
        "TPS" => Some(0x11),
        "EGR" => Some(0x2C),
        "FUEL" => Some(0x2F),
        "BARO" => Some(0x33),
        "VOLT" => Some(0x42),
        "AMBIENT" => Some(0x46),
        "OIL_TEMP" => Some(0x5C),
        _ => None,
    }
}

impl Transport for ReplayTransport {
    fn send_command(&mut self, cmd: &str) -> Result<String, TransportError> {
        let cleaned = cmd.trim().to_ascii_uppercase().replace(' ', "");
        match cleaned.as_str() {
            "ATZ" => Ok("ELM327 v2.3 (OpenOBD Replay)\r>".to_string()),
            "ATE0" | "ATL0" | "ATS0" | "ATH0" | "ATSP0" | "ATAT0" => Ok("OK\r>".to_string()),
            "ATDPN" => Ok("A6\r>".to_string()),
            "03" => Ok("4300\r>".to_string()),
            "07" => Ok("4700\r>".to_string()),
            "0A" => Ok("4A00\r>".to_string()),
            "0902" => {
                let mut hex = String::from("490201");
                for b in self.vin.as_bytes() {
                    hex.push_str(&format!("{b:02X}"));
                }
                Ok(format!("{hex}\r>"))
            }
            c if c.starts_with("01") && c.len() >= 4 => {
                let pids =
                    parse_hex_bytes(&c[2..]).map_err(|e| TransportError::Io(e.to_string()))?;
                let row = &self.rows[self.cursor];
                let mut resp = String::from("41");
                let mut any = false;
                for pid in pids {
                    if let Some(&val) = row.values_by_pid.get(&pid) {
                        if let Some(chunk) = Self::encode_pid(pid, val) {
                            resp.push_str(&chunk);
                            any = true;
                        }
                    }
                }
                if any {
                    self.advance();
                    Ok(format!("{resp}\r>"))
                } else {
                    Ok("NO DATA\r>".to_string())
                }
            }
            _ => Ok("?\r>".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use obd_protocol::{decode_mode01_stream, normalize_response_lines, PidValue};

    #[test]
    fn replays_csv_rows_through_protocol_decoder() {
        let csv = "\
timestamp_ms,RPM,VSS,ECT,VOLT
100,1500,50,90,14.2
200,2000,80,92,14.1
";
        let mut replay = ReplayTransport::from_csv(csv).unwrap();
        assert_eq!(replay.len(), 2);
        assert!(replay.send_command("ATZ").unwrap().contains("Replay"));

        let raw1 = replay.send_command("010C0D0542").unwrap();
        let line1 = &normalize_response_lines(&raw1)[0];
        let items1 = decode_mode01_stream(&parse_hex_bytes(line1).unwrap()).unwrap();
        assert_eq!(items1.len(), 4);
        assert_eq!(items1[0].1, PidValue::Number(1500.0));
        assert_eq!(items1[1].1, PidValue::Number(50.0));
        assert_eq!(items1[2].1, PidValue::Number(90.0));
        assert_eq!(items1[3].1, PidValue::Number(14.2));

        let raw2 = replay.send_command("010C").unwrap();
        let line2 = &normalize_response_lines(&raw2)[0];
        let items2 = decode_mode01_stream(&parse_hex_bytes(line2).unwrap()).unwrap();
        assert_eq!(items2[0].1, PidValue::Number(2000.0));

        // Loops back to row 0
        assert_eq!(replay.cursor(), 0);
    }
}
