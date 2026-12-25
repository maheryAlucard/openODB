use std::fmt;

use crate::dtc::{decode_dtc_pair, DtcStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorStatus {
    pub name: &'static str,
    pub supported: bool,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessStatus {
    pub mil_on: bool,
    pub dtc_count: u8,
    pub compression_ignition: bool,
    pub monitors: Vec<MonitorStatus>,
}

impl ReadinessStatus {
    pub fn supported_count(&self) -> usize {
        self.monitors.iter().filter(|m| m.supported).count()
    }

    pub fn ready_count(&self) -> usize {
        self.monitors
            .iter()
            .filter(|m| m.supported && m.complete)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pid {
    pub mode: u8,
    pub code: u8,
}

impl Pid {
    pub const fn mode01(code: u8) -> Self {
        Self { mode: 0x01, code }
    }

    pub fn to_hex(self) -> String {
        format!("{:02X}{:02X}", self.mode, self.code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Rpm,
    Kmh,
    Mph,
    Celsius,
    Fahrenheit,
    Percent,
    Kpa,
    Psi,
    Pa,
    Volts,
    Milliamps,
    GramsPerSec,
    LitersPerHour,
    TorqueNm,
    Ratio,
    Seconds,
    Minutes,
    Km,
    Degrees,
    Count,
    Raw,
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Unit::Rpm => "RPM",
            Unit::Kmh => "km/h",
            Unit::Mph => "mph",
            Unit::Celsius => "°C",
            Unit::Fahrenheit => "°F",
            Unit::Percent => "%",
            Unit::Kpa => "kPa",
            Unit::Psi => "psi",
            Unit::Pa => "Pa",
            Unit::Volts => "V",
            Unit::Milliamps => "mA",
            Unit::GramsPerSec => "g/s",
            Unit::LitersPerHour => "L/h",
            Unit::TorqueNm => "Nm",
            Unit::Ratio => "λ",
            Unit::Seconds => "s",
            Unit::Minutes => "min",
            Unit::Km => "km",
            Unit::Degrees => "°",
            Unit::Count => "",
            Unit::Raw => "",
        };
        write!(f, "{s}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PidValue {
    Number(f64),
    Text(String),
    Bitmask(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PidError {
    UnexpectedMode {
        expected: u8,
        got: u8,
    },
    UnsupportedPid(u8),
    TruncatedPayload {
        pid: u8,
        expected: usize,
        got: usize,
    },
}

impl fmt::Display for PidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PidError::UnexpectedMode { expected, got } => {
                write!(f, "expected mode 0x{expected:02X}, got 0x{got:02X}")
            }
            PidError::UnsupportedPid(pid) => write!(f, "unsupported PID 0x{pid:02X}"),
            PidError::TruncatedPayload { pid, expected, got } => {
                write!(f, "PID 0x{pid:02X} expected {expected} byte(s), got {got}")
            }
        }
    }
}

impl std::error::Error for PidError {}

/// Expected data byte count for supported Mode 01 PIDs (SAE J1979).
pub fn mode01_data_len(pid: u8) -> Option<usize> {
    match pid {
        // 1-byte PIDs
        0x04..=0x0B
        | 0x0D..=0x0F
        | 0x11..=0x13
        | 0x1C..=0x1E
        | 0x2C..=0x30
        | 0x33
        | 0x45..=0x4C
        | 0x51..=0x52
        | 0x5A..=0x5C
        | 0x5F
        | 0x61..=0x62
        | 0x8D..=0x8E => Some(1),
        // 2-byte PIDs
        0x03
        | 0x0C
        | 0x10
        | 0x14..=0x1B
        | 0x1F
        | 0x21..=0x23
        | 0x31..=0x32
        | 0x3C..=0x3F
        | 0x42..=0x44
        | 0x4D..=0x4E
        | 0x53..=0x59
        | 0x5D..=0x5E
        | 0x63 => Some(2),
        // 3-byte PIDs
        0x67 | 0x6F => Some(3),
        // 4-byte PIDs
        0x24..=0x2B | 0x34..=0x3B | 0x50 | 0xA6 => Some(4),
        // 7-byte PIDs
        0x68 | 0x7A..=0x7B => Some(7),
        // 9-byte PIDs
        0x78..=0x79 | 0x7C => Some(9),
        // 10-byte PIDs
        0x70 => Some(10),
        _ => None,
    }
}

/// Decodes a single Mode 01 PID from its data bytes (without the `41 <pid>` prefix).
pub fn decode_mode01_pid(pid: u8, data: &[u8]) -> Result<(PidValue, Unit), PidError> {
    let expected = mode01_data_len(pid).ok_or(PidError::UnsupportedPid(pid))?;
    if data.len() < expected {
        return Err(PidError::TruncatedPayload {
            pid,
            expected,
            got: data.len(),
        });
    }
    let a = data[0] as f64;
    let b = data.get(1).copied().unwrap_or(0) as f64;
    let c = data.get(2).copied().unwrap_or(0) as f64;
    let d = data.get(3).copied().unwrap_or(0) as f64;
    let ab = a * 256.0 + b;
    let bc = b * 256.0 + c;
    let cd = c * 256.0 + d;

    let decoded = match pid {
        // Bitmask / status / enum PIDs
        0x03 => (
            PidValue::Bitmask(u16::from_be_bytes([data[0], data[1]]) as u32),
            Unit::Raw,
        ),
        0x12 | 0x13 | 0x1C | 0x1D | 0x1E | 0x51 | 0x5F => {
            (PidValue::Bitmask(data[0] as u32), Unit::Raw)
        }
        // Core engine, load, temp, trims, air, fuel
        0x04 | 0x11 | 0x2C | 0x2E | 0x2F | 0x45 | 0x47..=0x4C | 0x52 | 0x5A | 0x5B | 0x8D => {
            (PidValue::Number(a * 100.0 / 255.0), Unit::Percent)
        }
        0x05 | 0x0F | 0x46 | 0x5C => (PidValue::Number(a - 40.0), Unit::Celsius),
        0x06..=0x09 | 0x2D | 0x55..=0x58 => {
            (PidValue::Number((a - 128.0) * 100.0 / 128.0), Unit::Percent)
        }
        0x0A => (PidValue::Number(a * 3.0), Unit::Kpa),
        0x0B | 0x33 => (PidValue::Number(a), Unit::Kpa),
        0x0C => (PidValue::Number(ab / 4.0), Unit::Rpm),
        0x0D => (PidValue::Number(a), Unit::Kmh),
        0x0E => (PidValue::Number(a / 2.0 - 64.0), Unit::Degrees),
        0x10 => (PidValue::Number(ab / 100.0), Unit::GramsPerSec),
        // Narrowband O2 sensor voltage (B1S1..B2S4)
        0x14..=0x1B => (PidValue::Number(a / 200.0), Unit::Volts),
        // Timers, counters, distances
        0x1F => (PidValue::Number(ab), Unit::Seconds),
        0x21 | 0x31 => (PidValue::Number(ab), Unit::Km),
        0x30 => (PidValue::Number(a), Unit::Count),
        0x4D | 0x4E => (PidValue::Number(ab), Unit::Minutes),
        // Fuel rail pressure
        0x22 => (PidValue::Number(ab * 0.079), Unit::Kpa),
        0x23 | 0x59 => (PidValue::Number(ab * 10.0), Unit::Kpa),
        // Wideband O2 equivalence ratio (λ)
        0x24..=0x2B => (PidValue::Number(ab * 2.0 / 65536.0), Unit::Ratio),
        // Evap vapor pressure
        0x32 => (
            PidValue::Number(i16::from_be_bytes([data[0], data[1]]) as f64 / 4.0),
            Unit::Pa,
        ),
        0x53 => (PidValue::Number(ab / 200.0), Unit::Kpa),
        0x54 => (
            PidValue::Number(i16::from_be_bytes([data[0], data[1]]) as f64),
            Unit::Pa,
        ),
        // Wideband O2 sensor current (mA)
        0x34..=0x3B => (PidValue::Number(cd / 256.0 - 128.0), Unit::Milliamps),
        // Catalyst temperatures (B1S1, B2S1, B1S2, B2S2)
        0x3C..=0x3F => (PidValue::Number(ab / 10.0 - 40.0), Unit::Celsius),
        // Voltage, absolute load, commanded lambda
        0x42 => (PidValue::Number(ab / 1000.0), Unit::Volts),
        0x43 => (PidValue::Number(ab * 100.0 / 255.0), Unit::Percent),
        0x44 => (PidValue::Number(ab * 2.0 / 65536.0), Unit::Ratio),
        // Max MAF airflow
        0x50 => (PidValue::Number(a * 10.0), Unit::GramsPerSec),
        // Fuel injection timing & engine fuel rate
        0x5D => (PidValue::Number(ab / 128.0 - 210.0), Unit::Degrees),
        0x5E => (PidValue::Number(ab / 20.0), Unit::LitersPerHour),
        // Engine torque
        0x61 | 0x62 | 0x8E => (PidValue::Number(a - 125.0), Unit::Percent),
        0x63 => (PidValue::Number(ab), Unit::TorqueNm),
        // Extended coolant / intake air / turbo / EGT / DPF / odometer
        0x67 | 0x68 => (PidValue::Number(b - 40.0), Unit::Celsius),
        0x6F => (PidValue::Number(b), Unit::Kpa),
        0x70 => (PidValue::Number(bc * 0.03125), Unit::Kpa),
        0x78 | 0x79 | 0x7C => (PidValue::Number(bc / 10.0 - 40.0), Unit::Celsius),
        0x7A | 0x7B => (PidValue::Number(bc / 100.0), Unit::Kpa),
        0xA6 => (
            PidValue::Number(
                u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as f64 / 10.0,
            ),
            Unit::Km,
        ),
        _ => return Err(PidError::UnsupportedPid(pid)),
    };
    Ok(decoded)
}

/// Decodes a single or batched Mode 01 response payload starting with `0x41`.
///
/// Example input: `[0x41, 0x0C, 0x1A, 0xF8, 0x0D, 0x50]` -> RPM and Vehicle Speed.
pub fn decode_mode01_stream(payload: &[u8]) -> Result<Vec<(u8, PidValue, Unit)>, PidError> {
    if payload.is_empty() {
        return Err(PidError::UnexpectedMode {
            expected: 0x41,
            got: 0x00,
        });
    }
    if payload[0] != 0x41 {
        return Err(PidError::UnexpectedMode {
            expected: 0x41,
            got: payload[0],
        });
    }

    let mut results = Vec::new();
    let mut idx = 1;
    while idx < payload.len() {
        let pid = payload[idx];
        idx += 1;
        let len = mode01_data_len(pid).ok_or(PidError::UnsupportedPid(pid))?;
        if idx + len > payload.len() {
            return Err(PidError::TruncatedPayload {
                pid,
                expected: len,
                got: payload.len() - idx,
            });
        }
        let (val, unit) = decode_mode01_pid(pid, &payload[idx..idx + len])?;
        results.push((pid, val, unit));
        idx += len;
    }
    Ok(results)
}

/// Decodes a 4-byte supported-PID bitmask response for base PIDs `0x00`, `0x20`, `0x40`,
/// `0x60`, `0x80`, `0xA0`, or `0xC0`.
///
/// MSB of `data[0]` corresponds to `base_pid + 1`, and LSB of `data[3]` corresponds to
/// `base_pid + 32`.
pub fn decode_supported_pids(base_pid: u8, data: &[u8]) -> Result<Vec<u8>, PidError> {
    if data.len() < 4 {
        return Err(PidError::TruncatedPayload {
            pid: base_pid,
            expected: 4,
            got: data.len(),
        });
    }
    let mut supported = Vec::new();
    for (byte_idx, &byte) in data[..4].iter().enumerate() {
        for bit in 0..8 {
            if (byte & (1 << (7 - bit))) != 0 {
                let offset = (byte_idx * 8 + bit + 1) as u8;
                supported.push(base_pid.saturating_add(offset));
            }
        }
    }
    Ok(supported)
}

/// Decodes Mode `01` PID `01` (Monitor status since DTCs cleared) from its 4 data bytes.
pub fn decode_readiness_status(data: &[u8]) -> Result<ReadinessStatus, PidError> {
    if data.len() < 4 {
        return Err(PidError::TruncatedPayload {
            pid: 0x01,
            expected: 4,
            got: data.len(),
        });
    }
    let a = data[0];
    let b = data[1];
    let c = data[2];
    let d = data[3];

    let mil_on = (a & 0x80) != 0;
    let dtc_count = a & 0x7F;
    let compression_ignition = (b & 0x08) != 0;

    let mut monitors = vec![
        MonitorStatus {
            name: "Misfire",
            supported: (b & 0x01) != 0,
            complete: (b & 0x10) == 0,
        },
        MonitorStatus {
            name: "Fuel System",
            supported: (b & 0x02) != 0,
            complete: (b & 0x20) == 0,
        },
        MonitorStatus {
            name: "Components",
            supported: (b & 0x04) != 0,
            complete: (b & 0x40) == 0,
        },
    ];

    let non_cont: [(&'static str, u8); 8] = if compression_ignition {
        [
            ("NMHC Catalyst", 0),
            ("NOx/SCR Monitor", 1),
            ("Boost Pressure", 3),
            ("Exhaust Gas Sensor", 5),
            ("PM Filter", 6),
            ("EGR/VVT System", 7),
            ("Reserved 2", 2),
            ("Reserved 4", 4),
        ]
    } else {
        [
            ("Catalyst", 0),
            ("Heated Catalyst", 1),
            ("Evaporative System", 2),
            ("Secondary Air", 3),
            ("A/C Refrigerant", 4),
            ("Oxygen Sensor", 5),
            ("O2 Sensor Heater", 6),
            ("EGR/VVT System", 7),
        ]
    };

    for (name, bit) in non_cont {
        if name.starts_with("Reserved") {
            continue;
        }
        let mask = 1u8 << bit;
        monitors.push(MonitorStatus {
            name,
            supported: (c & mask) != 0,
            complete: (d & mask) == 0,
        });
    }

    Ok(ReadinessStatus {
        mil_on,
        dtc_count,
        compression_ignition,
        monitors,
    })
}

/// Decodes a single Mode `02` freeze-frame PID from its data bytes (without `42 <pid> <frame>`).
///
/// PID `0x02` decodes the triggering 2-byte DTC code; all other supported PIDs reuse Mode `01`
/// scaling formulas.
pub fn decode_mode02_pid(pid: u8, data: &[u8]) -> Result<(PidValue, Unit), PidError> {
    if pid == 0x02 {
        if data.len() < 2 {
            return Err(PidError::TruncatedPayload {
                pid,
                expected: 2,
                got: data.len(),
            });
        }
        let code = decode_dtc_pair(data[0], data[1], DtcStatus::Active)
            .map(|d| d.code)
            .unwrap_or_else(|| "NONE".to_string());
        return Ok((PidValue::Text(code), Unit::Raw));
    }
    decode_mode01_pid(pid, data)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode06Result {
    pub mid: u8,
    pub tid: u8,
    pub uas_id: u8,
    pub value: u16,
    pub min: u16,
    pub max: u16,
    pub passed: bool,
}

/// Decodes CAN ISO 15031-5 Mode `06` (`0x46`) on-board monitoring test records.
///
/// Each record after the leading `0x46` response byte is 9 bytes:
/// `[mid, tid, uas_id, val_hi, val_lo, min_hi, min_lo, max_hi, max_lo]`.
pub fn decode_mode06_results(payload: &[u8]) -> Result<Vec<Mode06Result>, PidError> {
    if payload.is_empty() || payload[0] != 0x46 {
        return Err(PidError::UnexpectedMode {
            expected: 0x46,
            got: payload.first().copied().unwrap_or(0x00),
        });
    }
    let records = &payload[1..];
    if records.len() < 9 {
        return Err(PidError::TruncatedPayload {
            pid: 0x06,
            expected: 9,
            got: records.len(),
        });
    }

    let mut out = Vec::with_capacity(records.len() / 9);
    for chunk in records.as_chunks::<9>().0 {
        let value = u16::from_be_bytes([chunk[3], chunk[4]]);
        let min = u16::from_be_bytes([chunk[5], chunk[6]]);
        let max = u16::from_be_bytes([chunk[7], chunk[8]]);
        out.push(Mode06Result {
            mid: chunk[0],
            tid: chunk[1],
            uas_id: chunk[2],
            value,
            min,
            max,
            passed: value >= min && value <= max,
        });
    }
    Ok(out)
}

/// Decodes a Mode 09 PID 02 response payload (`49 02 01 <17 ASCII bytes>`) into a VIN string.
pub fn decode_vin(payload: &[u8]) -> Result<String, PidError> {
    if payload.len() < 2 || payload[0] != 0x49 {
        return Err(PidError::UnexpectedMode {
            expected: 0x49,
            got: payload.first().copied().unwrap_or(0x00),
        });
    }
    if payload[1] != 0x02 {
        return Err(PidError::UnsupportedPid(payload[1]));
    }
    let start = if payload.len() >= 20 && payload[2] == 0x01 {
        3
    } else {
        2
    };
    let vin_bytes = &payload[start..];
    let vin: String = vin_bytes
        .iter()
        .copied()
        .filter(|b| b.is_ascii_alphanumeric())
        .map(|b| b as char)
        .collect();
    if vin.len() < 17 {
        return Err(PidError::TruncatedPayload {
            pid: 0x02,
            expected: 17,
            got: vin.len(),
        });
    }
    Ok(vin[..17].to_string())
}

/// Decodes a Mode `09` PID `04` calibration ID response (`49 04 [count] <ASCII>`).
pub fn decode_calibration_id(payload: &[u8]) -> Result<String, PidError> {
    decode_mode09_ascii(payload, 0x04)
}

/// Decodes a Mode `09` PID `06` calibration verification number response (`49 06 [count] <4-byte CVNs>`).
pub fn decode_cvn(payload: &[u8]) -> Result<Vec<String>, PidError> {
    if payload.len() < 2 || payload[0] != 0x49 {
        return Err(PidError::UnexpectedMode {
            expected: 0x49,
            got: payload.first().copied().unwrap_or(0x00),
        });
    }
    if payload[1] != 0x06 {
        return Err(PidError::UnsupportedPid(payload[1]));
    }
    let data = if payload.len() >= 7 && (payload.len() - 3).is_multiple_of(4) {
        &payload[3..]
    } else {
        &payload[2..]
    };
    if data.len() < 4 {
        return Err(PidError::TruncatedPayload {
            pid: 0x06,
            expected: 4,
            got: data.len(),
        });
    }
    Ok(data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| format!("{:02X}{:02X}{:02X}{:02X}", c[0], c[1], c[2], c[3]))
        .collect())
}

/// Decodes a Mode `09` PID `0A` ECU name response (`49 0A [count] <ASCII>`).
pub fn decode_ecu_name(payload: &[u8]) -> Result<String, PidError> {
    decode_mode09_ascii(payload, 0x0A)
}

fn decode_mode09_ascii(payload: &[u8], expected_pid: u8) -> Result<String, PidError> {
    if payload.len() < 2 || payload[0] != 0x49 {
        return Err(PidError::UnexpectedMode {
            expected: 0x49,
            got: payload.first().copied().unwrap_or(0x00),
        });
    }
    if payload[1] != expected_pid {
        return Err(PidError::UnsupportedPid(payload[1]));
    }
    let start = if payload.len() > 3 && payload[2] <= 0x0F {
        3
    } else {
        2
    };
    let text: String = payload[start..]
        .iter()
        .copied()
        .filter(|b| b.is_ascii_graphic() || *b == b' ')
        .map(|b| b as char)
        .collect();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(PidError::TruncatedPayload {
            pid: expected_pid,
            expected: 1,
            got: 0,
        });
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_core_mode01_pids() {
        let (val, unit) = decode_mode01_pid(0x0C, &[0x1A, 0xF8]).unwrap();
        assert_eq!(unit, Unit::Rpm);
        assert_eq!(val, PidValue::Number(1726.0));

        let (val, unit) = decode_mode01_pid(0x05, &[0x82]).unwrap();
        assert_eq!(unit, Unit::Celsius);
        assert_eq!(val, PidValue::Number(90.0));

        let (val, unit) = decode_mode01_pid(0x0D, &[0x64]).unwrap();
        assert_eq!(unit, Unit::Kmh);
        assert_eq!(val, PidValue::Number(100.0));

        let (val, unit) = decode_mode01_pid(0x42, &[0x35, 0xE8]).unwrap();
        assert_eq!(unit, Unit::Volts);
        assert_eq!(val, PidValue::Number(13.8));

        let (val, unit) = decode_mode01_pid(0x06, &[0x80]).unwrap();
        assert_eq!(unit, Unit::Percent);
        assert_eq!(val, PidValue::Number(0.0));
    }

    #[test]
    fn decodes_batched_mode01_stream() {
        let payload = [0x41, 0x0C, 0x0F, 0xA0, 0x0D, 0x3C, 0x05, 0x82];
        let items = decode_mode01_stream(&payload).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0], (0x0C, PidValue::Number(1000.0), Unit::Rpm));
        assert_eq!(items[1], (0x0D, PidValue::Number(60.0), Unit::Kmh));
        assert_eq!(items[2], (0x05, PidValue::Number(90.0), Unit::Celsius));
    }

    #[test]
    fn decodes_vin_payload() {
        let mut payload = vec![0x49, 0x02, 0x01];
        payload.extend_from_slice(b"1HGCM82633A004352");
        assert_eq!(decode_vin(&payload).unwrap(), "1HGCM82633A004352");
    }

    #[test]
    fn decodes_supported_pid_bitmask() {
        // Supports 0x01, 0x04, 0x05, 0x0C, 0x20
        let data = [0x98, 0x10, 0x00, 0x01];
        let pids = decode_supported_pids(0x00, &data).unwrap();
        assert_eq!(pids, vec![0x01, 0x04, 0x05, 0x0C, 0x20]);

        let next = decode_supported_pids(0x20, &[0x00, 0x02, 0x00, 0x00]).unwrap();
        assert_eq!(next, vec![0x2F]);
    }

    #[test]
    fn decodes_readiness_status_spark_ignition() {
        // MIL ON, 2 DTCs; Misfire/Fuel/Components supported, Fuel incomplete;
        // Catalyst + O2 Sensor supported, Catalyst incomplete
        let data = [0x82, 0x27, 0x21, 0x01];
        let status = decode_readiness_status(&data).unwrap();
        assert!(status.mil_on);
        assert_eq!(status.dtc_count, 2);
        assert!(!status.compression_ignition);
        assert_eq!(status.supported_count(), 5);
        assert_eq!(status.ready_count(), 3);
    }

    #[test]
    fn decodes_mode02_freeze_frame_dtc_and_sensor() {
        let (dtc, unit) = decode_mode02_pid(0x02, &[0x03, 0x01]).unwrap();
        assert_eq!(dtc, PidValue::Text("P0301".to_string()));
        assert_eq!(unit, Unit::Raw);

        let (temp, unit) = decode_mode02_pid(0x05, &[0x82]).unwrap();
        assert_eq!(temp, PidValue::Number(90.0));
        assert_eq!(unit, Unit::Celsius);
    }

    #[test]
    fn decodes_mode06_passing_and_failing_records() {
        let payload = [
            0x46, // Mode 06 response
            // Passing record: mid=0x01, tid=0x01, uas=0x0A, val=500, min=100, max=900
            0x01, 0x01, 0x0A, 0x01, 0xF4, 0x00, 0x64, 0x03, 0x84,
            // Failing record: mid=0xA2, tid=0x0C, uas=0x24, val=1200, min=0, max=500
            0xA2, 0x0C, 0x24, 0x04, 0xB0, 0x00, 0x00, 0x01, 0xF4,
        ];
        let results = decode_mode06_results(&payload).unwrap();
        assert_eq!(results.len(), 2);
        assert!(results[0].passed);
        assert_eq!(results[0].value, 500);
        assert!(!results[1].passed);
        assert_eq!(results[1].mid, 0xA2);
        assert_eq!(results[1].value, 1200);
    }

    #[test]
    fn decodes_extended_mode01_pid_categories() {
        // Fuel rail gauge pressure (PID 0x23): 350 * 10 = 3500 kPa
        let (val, unit) = decode_mode01_pid(0x23, &[0x01, 0x5E]).unwrap();
        assert_eq!(unit, Unit::Kpa);
        assert_eq!(val, PidValue::Number(3500.0));

        // Catalyst temp B1S1 (PID 0x3C): (4400 / 10) - 40 = 400 °C
        let (val, unit) = decode_mode01_pid(0x3C, &[0x11, 0x30]).unwrap();
        assert_eq!(unit, Unit::Celsius);
        assert_eq!(val, PidValue::Number(400.0));

        // Engine oil temp (PID 0x5C): 135 - 40 = 95 °C
        let (val, unit) = decode_mode01_pid(0x5C, &[0x87]).unwrap();
        assert_eq!(unit, Unit::Celsius);
        assert_eq!(val, PidValue::Number(95.0));

        // Hybrid/EV SoC (PID 0x5B): 204 * 100 / 255 = 80.0%
        let (val, unit) = decode_mode01_pid(0x5B, &[0xCC]).unwrap();
        assert_eq!(unit, Unit::Percent);
        assert_eq!(val, PidValue::Number(80.0));

        // Narrowband O2 sensor voltage (PID 0x14): 90 / 200 = 0.45 V
        let (val, unit) = decode_mode01_pid(0x14, &[0x5A, 0x80]).unwrap();
        assert_eq!(unit, Unit::Volts);
        assert_eq!(val, PidValue::Number(0.45));

        // Wideband O2 equivalence ratio (PID 0x24): 32768 * 2 / 65536 = 1.0 λ
        let (val, unit) = decode_mode01_pid(0x24, &[0x80, 0x00, 0x00, 0x00]).unwrap();
        assert_eq!(unit, Unit::Ratio);
        assert_eq!(val, PidValue::Number(1.0));

        // Wideband O2 current (PID 0x34): 32768 / 256 - 128 = 0.0 mA
        let (val, unit) = decode_mode01_pid(0x34, &[0x80, 0x00, 0x80, 0x00]).unwrap();
        assert_eq!(unit, Unit::Milliamps);
        assert_eq!(val, PidValue::Number(0.0));

        // Torque (PID 0x62): 175 - 125 = 50%
        let (val, unit) = decode_mode01_pid(0x62, &[0xAF]).unwrap();
        assert_eq!(unit, Unit::Percent);
        assert_eq!(val, PidValue::Number(50.0));

        // Commanded EGR (PID 0x2C): 51 * 100 / 255 = 20%
        let (val, unit) = decode_mode01_pid(0x2C, &[0x33]).unwrap();
        assert_eq!(unit, Unit::Percent);
        assert_eq!(val, PidValue::Number(20.0));

        // Evap vapor pressure (PID 0x32): -40 / 4 = -10 Pa
        let (val, unit) = decode_mode01_pid(0x32, &[0xFF, 0xD8]).unwrap();
        assert_eq!(unit, Unit::Pa);
        assert_eq!(val, PidValue::Number(-10.0));

        // Runtime (PID 0x1F) & distance with MIL (PID 0x21)
        assert_eq!(
            decode_mode01_pid(0x1F, &[0x01, 0x2C]).unwrap(),
            (PidValue::Number(300.0), Unit::Seconds)
        );
        assert_eq!(
            decode_mode01_pid(0x21, &[0x00, 0x64]).unwrap(),
            (PidValue::Number(100.0), Unit::Km)
        );

        // Odometer (PID 0xA6): 1234567 / 10 = 123456.7 km
        let (val, unit) = decode_mode01_pid(0xA6, &1_234_567u32.to_be_bytes()).unwrap();
        assert_eq!(unit, Unit::Km);
        assert_eq!(val, PidValue::Number(123_456.7));
    }

    #[test]
    fn decodes_mode09_cal_id_cvn_and_ecu_name() {
        let mut cal = vec![0x49, 0x04, 0x01];
        cal.extend_from_slice(b"CALID12345\0\0\0\0\0\0");
        assert_eq!(decode_calibration_id(&cal).unwrap(), "CALID12345");

        let cvn = [
            0x49, 0x06, 0x02, 0x17, 0x91, 0xBC, 0x12, 0xDE, 0xAD, 0xBE, 0xEF,
        ];
        assert_eq!(decode_cvn(&cvn).unwrap(), vec!["1791BC12", "DEADBEEF"]);

        let mut ecu = vec![0x49, 0x0A, 0x01];
        ecu.extend_from_slice(b"ECM -EngineControl\0\0");
        assert_eq!(decode_ecu_name(&ecu).unwrap(), "ECM -EngineControl");
    }
}
