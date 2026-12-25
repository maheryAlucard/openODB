use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DtcCategory {
    Powertrain,
    Chassis,
    Body,
    Network,
}

impl DtcCategory {
    pub fn prefix(self) -> char {
        match self {
            DtcCategory::Powertrain => 'P',
            DtcCategory::Chassis => 'C',
            DtcCategory::Body => 'B',
            DtcCategory::Network => 'U',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DtcStatus {
    Active,
    Pending,
    Permanent,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Dtc {
    pub category: DtcCategory,
    pub status: DtcStatus,
    pub raw: [u8; 2],
    pub code: String,
}

impl fmt::Display for Dtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.code)
    }
}

/// Decodes a single 2-byte SAE J2012 DTC pair into its canonical code string (e.g. `P0301`).
/// Returns `None` for empty padding (`0x00, 0x00`).
pub fn decode_dtc_pair(b1: u8, b2: u8, status: DtcStatus) -> Option<Dtc> {
    if b1 == 0 && b2 == 0 {
        return None;
    }
    let category = match (b1 >> 6) & 0x03 {
        0 => DtcCategory::Powertrain,
        1 => DtcCategory::Chassis,
        2 => DtcCategory::Body,
        _ => DtcCategory::Network,
    };
    let d1 = (b1 >> 4) & 0x03;
    let d2 = b1 & 0x0F;
    let d3 = (b2 >> 4) & 0x0F;
    let d4 = b2 & 0x0F;
    let code = format!("{}{d1:X}{d2:X}{d3:X}{d4:X}", category.prefix());
    Some(Dtc {
        category,
        status,
        raw: [b1, b2],
        code,
    })
}

/// Decodes DTCs from an OBD-II Mode `0x03` (active), `0x07` (pending), or `0x0A` (permanent)
/// response payload (accepts either raw byte pairs or responses prefixed with `0x43`/`0x47`/`0x4A`
/// and optional CAN DTC count byte).
pub fn decode_dtcs(mode: u8, payload: &[u8]) -> Vec<Dtc> {
    let status = match mode {
        0x07 => DtcStatus::Pending,
        0x0A => DtcStatus::Permanent,
        _ => DtcStatus::Active,
    };

    let expected_resp = mode.wrapping_add(0x40);
    let data = if payload.first().copied() == Some(expected_resp) {
        let after_mode = &payload[1..];
        // CAN Mode 03/07/0A responses include a leading DTC count byte (making length odd).
        if after_mode.len() % 2 == 1 {
            &after_mode[1..]
        } else {
            after_mode
        }
    } else {
        payload
    };

    data.as_chunks::<2>()
        .0
        .iter()
        .filter_map(|pair| decode_dtc_pair(pair[0], pair[1], status))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_dtc_families() {
        let p = decode_dtc_pair(0x03, 0x01, DtcStatus::Active).unwrap();
        assert_eq!(p.code, "P0301");
        assert_eq!(p.category, DtcCategory::Powertrain);

        let c = decode_dtc_pair(0x41, 0x23, DtcStatus::Pending).unwrap();
        assert_eq!(c.code, "C0123");
        assert_eq!(c.category, DtcCategory::Chassis);

        let b = decode_dtc_pair(0x82, 0x10, DtcStatus::Active).unwrap();
        assert_eq!(b.code, "B0210");
        assert_eq!(b.category, DtcCategory::Body);

        let u = decode_dtc_pair(0xC1, 0x00, DtcStatus::Permanent).unwrap();
        assert_eq!(u.code, "U0100");
        assert_eq!(u.category, DtcCategory::Network);

        assert!(decode_dtc_pair(0x00, 0x00, DtcStatus::Active).is_none());
    }

    #[test]
    fn decodes_mode03_with_count_and_padding() {
        let payload = [0x43, 0x02, 0x03, 0x01, 0x04, 0x20, 0x00, 0x00];
        let dtcs = decode_dtcs(0x03, &payload);
        assert_eq!(dtcs.len(), 2);
        assert_eq!(dtcs[0].code, "P0301");
        assert_eq!(dtcs[1].code, "P0420");
    }
}
