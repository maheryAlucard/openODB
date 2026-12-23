//! Built-in Virtual ECU ELM327 simulator for offline development and automated tests.

use obd_engine::{Transport, TransportError};
use obd_protocol::parse_hex_bytes;

#[derive(Debug, Clone)]
pub struct VirtualEcuTransport {
    tick: u64,
    vin: String,
    active_dtcs: Vec<[u8; 2]>,
    pending_dtcs: Vec<[u8; 2]>,
    permanent_dtcs: Vec<[u8; 2]>,
    coolant_base_c: f64,
    voltage_v: f64,
}

impl Default for VirtualEcuTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualEcuTransport {
    /// Creates a simulated ECU with realistic cruising telemetry and sample DTCs (`P0301`, `P0420`).
    pub fn new() -> Self {
        Self {
            tick: 0,
            vin: "1HGCM82633A004352".to_string(),
            active_dtcs: vec![[0x03, 0x01], [0x04, 0x20]],
            pending_dtcs: vec![[0x01, 0x71]],
            permanent_dtcs: vec![[0x03, 0x01]],
            coolant_base_c: 92.0,
            voltage_v: 14.1,
        }
    }

    pub fn with_dtcs(mut self, active: Vec<[u8; 2]>, pending: Vec<[u8; 2]>, permanent: Vec<[u8; 2]>) -> Self {
        self.active_dtcs = active;
        self.pending_dtcs = pending;
        self.permanent_dtcs = permanent;
        self
    }

    fn encode_mode01_pid(&self, pid: u8) -> Option<String> {
        let phase = (self.tick as f64) * 0.25;
        let wave = phase.sin();
        match pid {
            0x04 => {
                // Engine load %
                let v = (38.0 + 18.0 * wave).clamp(0.0, 100.0);
                let a = (v * 255.0 / 100.0).round() as u8;
                Some(format!("04{a:02X}"))
            }
            0x05 => {
                // Coolant temp °C
                let v = (self.coolant_base_c + 4.0 * wave).clamp(-40.0, 215.0);
                let a = (v + 40.0).round() as u8;
                Some(format!("05{a:02X}"))
            }
            0x06 => {
                // Short-term fuel trim %
                let v = (2.5 * wave).clamp(-100.0, 99.2);
                let a = ((v * 128.0 / 100.0) + 128.0).round() as u8;
                Some(format!("06{a:02X}"))
            }
            0x07 => {
                // Long-term fuel trim %
                let v = (3.5 + 1.0 * wave).clamp(-100.0, 99.2);
                let a = ((v * 128.0 / 100.0) + 128.0).round() as u8;
                Some(format!("07{a:02X}"))
            }
            0x0B => {
                // MAP kPa
                let a = (48.0 + 16.0 * wave).round().clamp(0.0, 255.0) as u8;
                Some(format!("0B{a:02X}"))
            }
            0x0C => {
                // RPM
                let rpm = (1850.0 + 650.0 * wave).clamp(700.0, 6200.0);
                let raw = (rpm * 4.0).round() as u16;
                Some(format!("0C{raw:04X}"))
            }
            0x0D => {
                // Speed km/h
                let spd = (68.0 + 22.0 * wave).round().clamp(0.0, 220.0) as u8;
                Some(format!("0D{spd:02X}"))
            }
            0x0E => {
                // Timing advance °
                let deg = (16.0 + 5.0 * wave).clamp(-64.0, 63.5);
                let a = ((deg + 64.0) * 2.0).round() as u8;
                Some(format!("0E{a:02X}"))
            }
            0x0F => {
                // Intake air temp °C
                let c = (31.0 + 3.0 * wave).clamp(-40.0, 215.0);
                let a = (c + 40.0).round() as u8;
                Some(format!("0F{a:02X}"))
            }
            0x10 => {
                // MAF g/s
                let maf = (18.4 + 6.5 * wave).clamp(0.0, 655.0);
                let raw = (maf * 100.0).round() as u16;
                Some(format!("10{raw:04X}"))
            }
            0x11 => {
                // Throttle %
                let thr = (24.0 + 14.0 * wave).clamp(0.0, 100.0);
                let a = (thr * 255.0 / 100.0).round() as u8;
                Some(format!("11{a:02X}"))
            }
            0x2F => {
                // Fuel level %
                let fuel = 62.0_f64;
                let a = (fuel * 255.0 / 100.0).round() as u8;
                Some(format!("2F{a:02X}"))
            }
            0x33 => Some("3365".to_string()), // 101 kPa
            0x42 => {
                // Control module voltage V
                let v = (self.voltage_v + 0.15 * wave).clamp(0.0, 65.535);
                let raw = (v * 1000.0).round() as u16;
                Some(format!("42{raw:04X}"))
            }
            _ => None,
        }
    }

    fn format_dtc_response(resp_mode: u8, dtcs: &[[u8; 2]]) -> String {
        let mut out = format!("{resp_mode:02X}{:02X}", dtcs.len() as u8);
        for [b1, b2] in dtcs {
            out.push_str(&format!("{b1:02X}{b2:02X}"));
        }
        format!("{out}\r>")
    }
}

impl Transport for VirtualEcuTransport {
    fn send_command(&mut self, cmd: &str) -> Result<String, TransportError> {
        let cleaned = cmd.trim().to_ascii_uppercase().replace(' ', "");
        self.tick = self.tick.wrapping_add(1);

        match cleaned.as_str() {
            "ATZ" => Ok("ELM327 v2.3 (OpenOBD Virtual ECU)\r>".to_string()),
            "ATE0" | "ATL0" | "ATS0" | "ATH0" | "ATSP0" | "ATAT0" => Ok("OK\r>".to_string()),
            "ATRV" => Ok(format!("{:.1}V\r>", self.voltage_v)),
            "ATDPN" => Ok("A6\r>".to_string()),
            "03" => Ok(Self::format_dtc_response(0x43, &self.active_dtcs)),
            "07" => Ok(Self::format_dtc_response(0x47, &self.pending_dtcs)),
            "0A" => Ok(Self::format_dtc_response(0x4A, &self.permanent_dtcs)),
            "04" => {
                self.active_dtcs.clear();
                self.pending_dtcs.clear();
                Ok("44\r>".to_string())
            }
            "0902" => {
                let mut hex = String::from("490201");
                for b in self.vin.as_bytes() {
                    hex.push_str(&format!("{b:02X}"));
                }
                Ok(format!("{hex}\r>"))
            }
            c if c.starts_with("01") && c.len() >= 4 => {
                let bytes = parse_hex_bytes(&c[2..])
                    .map_err(|e| TransportError::Io(e.to_string()))?;
                let mut resp = String::from("41");
                let mut any = false;
                for pid in bytes {
                    if let Some(chunk) = self.encode_mode01_pid(pid) {
                        resp.push_str(&chunk);
                        any = true;
                    }
                }
                if any {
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
    use obd_protocol::{decode_dtcs, decode_mode01_stream, decode_vin, normalize_response_lines};

    #[test]
    fn simulator_handles_init_polling_vin_and_dtc_clear() {
        let mut ecu = VirtualEcuTransport::new();
        assert!(ecu.send_command("ATZ").unwrap().contains("ELM327"));
        assert!(ecu.send_command("ATE0").unwrap().contains("OK"));

        let live_raw = ecu.send_command("010C0D0542").unwrap();
        let line = &normalize_response_lines(&live_raw)[0];
        let payload = parse_hex_bytes(line).unwrap();
        let items = decode_mode01_stream(&payload).unwrap();
        assert_eq!(items.len(), 4);

        let vin_raw = ecu.send_command("0902").unwrap();
        let vin_payload = parse_hex_bytes(&normalize_response_lines(&vin_raw)[0]).unwrap();
        assert_eq!(decode_vin(&vin_payload).unwrap(), "1HGCM82633A004352");

        let dtc_raw = ecu.send_command("03").unwrap();
        let dtc_payload = parse_hex_bytes(&normalize_response_lines(&dtc_raw)[0]).unwrap();
        let dtcs = decode_dtcs(0x03, &dtc_payload);
        assert_eq!(dtcs.len(), 2);
        assert_eq!(dtcs[0].code, "P0301");

        assert!(ecu.send_command("04").unwrap().contains("44"));
        let dtc_after = ecu.send_command("03").unwrap();
        let payload_after = parse_hex_bytes(&normalize_response_lines(&dtc_after)[0]).unwrap();
        assert!(decode_dtcs(0x03, &payload_after).is_empty());
    }
}
