//! JSON-defined manufacturer-specific UDS Mode `0x22` Data Identifier (DID) packs.

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize};

use crate::oem_dtcs::{oem_from_vin, OemGroup};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OemPidFormula {
    pub scale: f64,
    pub offset: f64,
    #[serde(default)]
    pub signed: bool,
    pub byte_len: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OemPidSpec {
    #[serde(deserialize_with = "deserialize_did")]
    pub did: u16,
    pub short_name: String,
    pub plain_name: String,
    pub unit: String,
    pub ecu_header: String,
    pub formula: OemPidFormula,
    #[serde(default)]
    pub min_normal: Option<f64>,
    #[serde(default)]
    pub max_normal: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OemPidPack {
    pub oem: OemGroup,
    pub display_name: String,
    pub pids: Vec<OemPidSpec>,
}

fn deserialize_did<'de, D>(deserializer: D) -> Result<u16, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum DidValue {
        Num(u64),
        Text(String),
    }

    match DidValue::deserialize(deserializer)? {
        DidValue::Num(n) => u16::try_from(n)
            .map_err(|_| serde::de::Error::custom(format!("DID out of u16 range: {n}"))),
        DidValue::Text(s) => {
            let trimmed = s.trim();
            if let Some(hex) = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
            {
                u16::from_str_radix(hex, 16)
                    .map_err(|e| serde::de::Error::custom(format!("invalid hex DID '{s}': {e}")))
            } else {
                trimmed
                    .parse::<u16>()
                    .map_err(|e| serde::de::Error::custom(format!("invalid DID '{s}': {e}")))
            }
        }
    }
}

/// Parses a JSON-encoded OEM Mode `0x22` PID pack and validates its formula byte lengths.
pub fn parse_oem_pid_pack_json(json: &str) -> Result<OemPidPack, String> {
    let pack: OemPidPack = serde_json::from_str(json)
        .map_err(|e| format!("failed to parse OEM PID pack JSON: {e}"))?;
    for pid in &pack.pids {
        if !matches!(pid.formula.byte_len, 1 | 2 | 4) {
            return Err(format!(
                "unsupported byte_len {} for DID 0x{:04X} ({})",
                pid.formula.byte_len, pid.did, pid.short_name
            ));
        }
    }
    Ok(pack)
}

/// Returns all built-in manufacturer Mode `0x22` PID packs (VAG, BMW, Toyota, GM).
pub fn builtin_oem_pid_packs() -> &'static [OemPidPack] {
    static PACKS: OnceLock<Vec<OemPidPack>> = OnceLock::new();
    PACKS.get_or_init(|| {
        const RAW_PACKS: &[&str] = &[
            include_str!("../data/oem_pids/vag.json"),
            include_str!("../data/oem_pids/bmw.json"),
            include_str!("../data/oem_pids/toyota.json"),
            include_str!("../data/oem_pids/gm.json"),
        ];
        RAW_PACKS
            .iter()
            .map(|raw| {
                parse_oem_pid_pack_json(raw).expect("built-in OEM PID pack JSON must be valid")
            })
            .collect()
    })
}

/// Finds the built-in OEM PID pack for a specific manufacturer group.
pub fn oem_pid_pack_for_group(oem: OemGroup) -> Option<&'static OemPidPack> {
    builtin_oem_pid_packs().iter().find(|p| p.oem == oem)
}

/// Auto-selects an OEM Mode `0x22` PID pack from a vehicle's VIN WMI prefix.
pub fn oem_pid_pack_for_vin(vin: &str) -> Option<&'static OemPidPack> {
    let oem = oem_from_vin(vin)?;
    oem_pid_pack_for_group(oem)
}

/// Decodes raw big-endian UDS `0x22` DID bytes using the pack's linear formula.
pub fn decode_oem_pid_value(formula: &OemPidFormula, raw_bytes: &[u8]) -> Option<f64> {
    let raw: f64 = match (formula.byte_len, formula.signed) {
        (1, false) => *raw_bytes.first()? as f64,
        (1, true) => (*raw_bytes.first()? as i8) as f64,
        (2, false) => {
            if raw_bytes.len() < 2 {
                return None;
            }
            u16::from_be_bytes([raw_bytes[0], raw_bytes[1]]) as f64
        }
        (2, true) => {
            if raw_bytes.len() < 2 {
                return None;
            }
            i16::from_be_bytes([raw_bytes[0], raw_bytes[1]]) as f64
        }
        (4, false) => {
            if raw_bytes.len() < 4 {
                return None;
            }
            u32::from_be_bytes([raw_bytes[0], raw_bytes[1], raw_bytes[2], raw_bytes[3]]) as f64
        }
        (4, true) => {
            if raw_bytes.len() < 4 {
                return None;
            }
            i32::from_be_bytes([raw_bytes[0], raw_bytes[1], raw_bytes[2], raw_bytes[3]]) as f64
        }
        _ => return None,
    };
    Some(raw * formula.scale + formula.offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn parses_all_builtin_oem_pid_packs_with_unique_dids() {
        let packs = builtin_oem_pid_packs();
        assert_eq!(packs.len(), 4);

        let mut seen_oems = HashSet::new();
        for pack in packs {
            assert!(
                seen_oems.insert(pack.oem),
                "duplicate OEM pack {:?}",
                pack.oem
            );
            assert!(
                pack.pids.len() >= 5,
                "expected at least 5 PIDs in {:?}, got {}",
                pack.oem,
                pack.pids.len()
            );
            let mut seen_dids = HashSet::new();
            for pid in &pack.pids {
                assert!(
                    seen_dids.insert(pid.did),
                    "duplicate DID 0x{:04X} in {:?}",
                    pid.did,
                    pack.oem
                );
            }
        }
    }

    #[test]
    fn selects_pack_from_vin_wmi() {
        assert_eq!(
            oem_pid_pack_for_vin("WVWZZZ1KZ6W123456").unwrap().oem,
            OemGroup::VwAudiGroup
        );
        assert_eq!(
            oem_pid_pack_for_vin("WBA3A5C50DF123456").unwrap().oem,
            OemGroup::BmwMini
        );
        assert_eq!(
            oem_pid_pack_for_vin("JTDKN3DU0A0123456").unwrap().oem,
            OemGroup::ToyotaLexus
        );
        assert_eq!(
            oem_pid_pack_for_vin("1G1YY26E965123456").unwrap().oem,
            OemGroup::GmChevrolet
        );
        assert!(oem_pid_pack_for_vin("1HGCM82633A004352").is_none());
    }

    #[test]
    fn decodes_unsigned_and_signed_big_endian_formulas() {
        let u1_temp = OemPidFormula {
            scale: 1.0,
            offset: -50.0,
            signed: false,
            byte_len: 1,
        };
        assert_eq!(decode_oem_pid_value(&u1_temp, &[145]), Some(95.0));

        let i2_knock = OemPidFormula {
            scale: 0.1,
            offset: 0.0,
            signed: true,
            byte_len: 2,
        };
        let raw_neg = (-25i16).to_be_bytes();
        let decoded = decode_oem_pid_value(&i2_knock, &raw_neg).unwrap();
        assert!((decoded - (-2.5)).abs() < 1e-6);

        let u2_soot = OemPidFormula {
            scale: 0.01,
            offset: 0.0,
            signed: false,
            byte_len: 2,
        };
        assert_eq!(decode_oem_pid_value(&u2_soot, &[0x05, 0xDC]), Some(15.0));
        assert_eq!(decode_oem_pid_value(&u2_soot, &[0x05]), None);

        let u4 = OemPidFormula {
            scale: 0.001,
            offset: 0.0,
            signed: false,
            byte_len: 4,
        };
        assert_eq!(
            decode_oem_pid_value(&u4, &[0x00, 0x00, 0x03, 0xE8]),
            Some(1.0)
        );
    }

    #[test]
    fn accepts_integer_did_and_rejects_invalid_json_or_byte_len() {
        let ok = parse_oem_pid_pack_json(
            r#"{
              "oem": "VwAudiGroup",
              "display_name": "Test",
              "pids": [{
                "did": 8193,
                "short_name": "T",
                "plain_name": "Test",
                "unit": "C",
                "ecu_header": "7E0",
                "formula": { "scale": 1.0, "offset": 0.0, "signed": false, "byte_len": 1 }
              }]
            }"#,
        )
        .unwrap();
        assert_eq!(ok.pids[0].did, 0x2001);

        assert!(parse_oem_pid_pack_json("{not json").is_err());
        assert!(parse_oem_pid_pack_json(
            r#"{
              "oem": "VwAudiGroup",
              "display_name": "Bad",
              "pids": [{
                "did": "0x2001",
                "short_name": "T",
                "plain_name": "Test",
                "unit": "C",
                "ecu_header": "7E0",
                "formula": { "scale": 1.0, "offset": 0.0, "signed": false, "byte_len": 3 }
              }]
            }"#
        )
        .is_err());
    }
}
