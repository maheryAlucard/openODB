use std::fmt;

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
    Volts,
    GramsPerSec,
    Degrees,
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
            Unit::Volts => "V",
            Unit::GramsPerSec => "g/s",
            Unit::Degrees => "°",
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
    UnexpectedMode { expected: u8, got: u8 },
    UnsupportedPid(u8),
    TruncatedPayload { pid: u8, expected: usize, got: usize },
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

/// Expected data byte count for supported Mode 01 PIDs.
pub fn mode01_data_len(pid: u8) -> Option<usize> {
    match pid {
        0x04 | 0x05 | 0x06 | 0x07 | 0x0B | 0x0D | 0x0E | 0x0F | 0x11 | 0x2F | 0x33 => Some(1),
        0x0C | 0x10 | 0x42 => Some(2),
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

    let decoded = match pid {
        0x04 => (PidValue::Number(a * 100.0 / 255.0), Unit::Percent),
        0x05 => (PidValue::Number(a - 40.0), Unit::Celsius),
        0x06 | 0x07 => (PidValue::Number((a - 128.0) * 100.0 / 128.0), Unit::Percent),
        0x0B => (PidValue::Number(a), Unit::Kpa),
        0x0C => (PidValue::Number(((a * 256.0) + b) / 4.0), Unit::Rpm),
        0x0D => (PidValue::Number(a), Unit::Kmh),
        0x0E => (PidValue::Number(a / 2.0 - 64.0), Unit::Degrees),
        0x0F => (PidValue::Number(a - 40.0), Unit::Celsius),
        0x10 => (PidValue::Number(((a * 256.0) + b) / 100.0), Unit::GramsPerSec),
        0x11 => (PidValue::Number(a * 100.0 / 255.0), Unit::Percent),
        0x2F => (PidValue::Number(a * 100.0 / 255.0), Unit::Percent),
        0x33 => (PidValue::Number(a), Unit::Kpa),
        0x42 => (PidValue::Number(((a * 256.0) + b) / 1000.0), Unit::Volts),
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
}
