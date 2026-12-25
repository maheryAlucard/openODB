//! Manufacturer-specific DTC overlay packs selected automatically by VIN WMI prefix.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OemGroup {
    VwAudiGroup,
    BmwMini,
    ToyotaLexus,
    HondaAcura,
    FordLincoln,
    GmChevrolet,
    MercedesBenz,
    Subaru,
    NissanInfiniti,
    HyundaiKia,
}

impl OemGroup {
    pub fn display_name(self) -> &'static str {
        match self {
            OemGroup::VwAudiGroup => "VW / Audi / Skoda / Seat",
            OemGroup::BmwMini => "BMW / MINI",
            OemGroup::ToyotaLexus => "Toyota / Lexus",
            OemGroup::HondaAcura => "Honda / Acura",
            OemGroup::FordLincoln => "Ford / Lincoln",
            OemGroup::GmChevrolet => "GM / Chevrolet / Cadillac",
            OemGroup::MercedesBenz => "Mercedes-Benz",
            OemGroup::Subaru => "Subaru",
            OemGroup::NissanInfiniti => "Nissan / Infiniti",
            OemGroup::HyundaiKia => "Hyundai / Kia",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OemDtcOverlay {
    pub oem: OemGroup,
    pub code: &'static str,
    pub title: &'static str,
    pub explanation: &'static str,
    pub likely_causes: &'static [&'static str],
    pub related_pids: &'static [u8],
}

/// Resolves an OEM group from the first 3 characters (WMI) of a 17-character VIN.
pub fn oem_from_vin(vin: &str) -> Option<OemGroup> {
    let cleaned = vin.trim().to_ascii_uppercase();
    if cleaned.len() < 3 {
        return None;
    }
    let wmi = &cleaned[..3];
    match wmi {
        "WVW" | "WV1" | "WV2" | "WAU" | "WUA" | "TRU" | "TMB" | "VSS" | "3VW" | "1VW" => {
            Some(OemGroup::VwAudiGroup)
        }
        "WBA" | "WBS" | "WBY" | "WMW" | "4US" | "5UX" | "WBX" => Some(OemGroup::BmwMini),
        "JTD" | "JTE" | "JTK" | "JTH" | "JTM" | "JTN" | "4T1" | "4T3" | "5TD" | "5TF" | "2T1" => {
            Some(OemGroup::ToyotaLexus)
        }
        "JHM" | "JH4" | "1HG" | "2HG" | "5FN" | "5J6" | "19U" | "19X" => Some(OemGroup::HondaAcura),
        "1FA" | "1FB" | "1FC" | "1FD" | "1FM" | "1FT" | "2FM" | "3FA" | "WF0" | "1LN" => {
            Some(OemGroup::FordLincoln)
        }
        "1G1" | "1G2" | "1G6" | "1GC" | "1GT" | "2G1" | "3G1" | "KL1" => {
            Some(OemGroup::GmChevrolet)
        }
        "WDB" | "WDD" | "WDC" | "W1K" | "W1N" | "4JG" | "55S" => Some(OemGroup::MercedesBenz),
        "JF1" | "JF2" | "4S3" | "4S4" => Some(OemGroup::Subaru),
        "JN1" | "JN8" | "1N4" | "1N6" | "3N1" | "5N1" => Some(OemGroup::NissanInfiniti),
        "KMH" | "KNA" | "KND" | "5NP" | "5XY" | "3KP" => Some(OemGroup::HyundaiKia),
        _ => None,
    }
}

const OEM_DTCS: &[OemDtcOverlay] = &[
    // VW / Audi Group (VAG)
    OemDtcOverlay {
        oem: OemGroup::VwAudiGroup,
        code: "P1128",
        title: "Fuel Trim Bank 1 (Mult): System Too Lean",
        explanation: "VAG multiplicative fuel trim hit its upper enrichment limit under load.",
        likely_causes: &["Boost/vacuum leak", "Faulty MAF sensor", "Low fuel pressure"],
        related_pids: &[0x06, 0x07, 0x10, 0x0B],
    },
    OemDtcOverlay {
        oem: OemGroup::VwAudiGroup,
        code: "P1297",
        title: "Pressure Drop Between Turbo and Throttle Valve",
        explanation: "Measured boost dropped unexpectedly between compressor outlet and throttle body.",
        likely_causes: &["Torn diverter valve", "Loose intercooler hose", "PCV check valve leak"],
        related_pids: &[0x0B, 0x10, 0x11],
    },
    OemDtcOverlay {
        oem: OemGroup::VwAudiGroup,
        code: "P1602",
        title: "Power Supply Terminal 30: Voltage Too Low",
        explanation: "ECU detected a brief battery disconnect or deep voltage sag.",
        likely_causes: &["Weak 12V battery", "Battery disconnected", "Corroded ground strap"],
        related_pids: &[0x42],
    },
    // BMW / MINI
    OemDtcOverlay {
        oem: OemGroup::BmwMini,
        code: "P1083",
        title: "Fuel Control Mixture Lean (Bank 1)",
        explanation: "DME reached maximum positive fuel correction on Bank 1.",
        likely_causes: &["Intake boot tear", "DISA/PCV leak", "Aging MAF or fuel pump"],
        related_pids: &[0x06, 0x07, 0x10],
    },
    OemDtcOverlay {
        oem: OemGroup::BmwMini,
        code: "P1160",
        title: "Fuel Trim Adaptation Add. Bank 2 Low",
        explanation: "Additive idle fuel trim on Bank 2 is excessively negative (rich).",
        likely_causes: &["Leaking injector", "Stuck EVAP purge valve", "Biased O2 sensor"],
        related_pids: &[0x08, 0x09],
    },
    OemDtcOverlay {
        oem: OemGroup::BmwMini,
        code: "P1554",
        title: "VANOS Intake Camshaft Actuator Fault",
        explanation: "BMW intake VANOS solenoid failed to reach commanded cam angle.",
        likely_causes: &["Clogged VANOS solenoid", "Low oil level/pressure", "Worn seals"],
        related_pids: &[0x0C, 0x0E, 0x5C],
    },
    // Toyota / Lexus
    OemDtcOverlay {
        oem: OemGroup::ToyotaLexus,
        code: "P1135",
        title: "Air/Fuel Ratio Sensor Heater Circuit (B1S1)",
        explanation: "Wideband A/F sensor heater resistance is out of Toyota spec.",
        likely_causes: &["Failed A/F sensor heater", "Open relay/fuse", "Corroded connector"],
        related_pids: &[0x06, 0x44],
    },
    OemDtcOverlay {
        oem: OemGroup::ToyotaLexus,
        code: "P1349",
        title: "VVT System Malfunction (Bank 1)",
        explanation: "Actual camshaft timing deviates from target VVT-i angle.",
        likely_causes: &["Dirty OCV oil screen", "Failed oil control valve", "Stretched chain"],
        related_pids: &[0x0C, 0x0E],
    },
    OemDtcOverlay {
        oem: OemGroup::ToyotaLexus,
        code: "P3190",
        title: "Poor Engine Power (Hybrid/ICE Start)",
        explanation: "Hybrid ECU detected insufficient combustion torque during engine startup.",
        likely_causes: &["Dirty throttle body", "Low fuel level", "Weak fuel pump", "MAF contamination"],
        related_pids: &[0x0C, 0x10, 0x11, 0x2F],
    },
    // Honda / Acura
    OemDtcOverlay {
        oem: OemGroup::HondaAcura,
        code: "P1259",
        title: "VTEC System Malfunction",
        explanation: "Honda VTEC solenoid/oil pressure switch failed to confirm spool engagement.",
        likely_causes: &["Low engine oil level", "Clogged VTEC spool screen", "Faulty pressure switch"],
        related_pids: &[0x0C, 0x0E, 0x5C],
    },
    OemDtcOverlay {
        oem: OemGroup::HondaAcura,
        code: "P1456",
        title: "EVAP Emission Control System Leak (Fuel Tank)",
        explanation: "Vapor leak detected specifically on the fuel tank side of Honda's EVAP system.",
        likely_causes: &["Loose gas cap", "Cracked filler neck gasket", "Leaking two-way valve"],
        related_pids: &[0x2F, 0x2E],
    },
    OemDtcOverlay {
        oem: OemGroup::HondaAcura,
        code: "P1399",
        title: "Random Cylinder Misfire (Honda Pending)",
        explanation: "Honda-specific precursor code indicating intermittent misfires before P0300 sets.",
        likely_causes: &["Valve lash out of spec", "Worn spark plugs", "Clogged EGR passages"],
        related_pids: &[0x0C, 0x06, 0x07],
    },
    // Ford / Lincoln
    OemDtcOverlay {
        oem: OemGroup::FordLincoln,
        code: "P1000",
        title: "OBD Systems Readiness Test Not Complete",
        explanation: "Drive cycle monitors have not finished running since the last DTC clear or battery reset.",
        likely_causes: &["Recently cleared codes", "Disconnected battery", "Short trips only"],
        related_pids: &[0x31, 0x42],
    },
    OemDtcOverlay {
        oem: OemGroup::FordLincoln,
        code: "P1409",
        title: "EGR Vacuum Regulator Solenoid Circuit",
        explanation: "Electrical fault in Ford's EGR vacuum solenoid control loop.",
        likely_causes: &["Failed EVR solenoid", "Broken vacuum line", "Wiring fault"],
        related_pids: &[0x2C, 0x06],
    },
    OemDtcOverlay {
        oem: OemGroup::FordLincoln,
        code: "P1260",
        title: "Theft Detected — Vehicle Immobilized (PATS)",
        explanation: "Ford Passive Anti-Theft System disabled fuel/start enable.",
        likely_causes: &["Unprogrammed key", "Low key fob battery", "Weak 12V battery"],
        related_pids: &[0x42],
    },
    // GM / Chevrolet
    OemDtcOverlay {
        oem: OemGroup::GmChevrolet,
        code: "P1101",
        title: "Intake Air Flow System Performance",
        explanation: "GM airflow rationality check found mismatch between MAF, MAP, and throttle.",
        likely_causes: &["Dirty throttle plate", "Unmetered intake leak", "Dirty MAF sensor"],
        related_pids: &[0x10, 0x0B, 0x11],
    },
    OemDtcOverlay {
        oem: OemGroup::GmChevrolet,
        code: "P1133",
        title: "HO2S Insufficient Switching (B1S1)",
        explanation: "Upstream O2 sensor is switching slowly across stoichiometric voltage.",
        likely_causes: &["Aging O2 sensor", "Exhaust leak", "Fuel trim imbalance"],
        related_pids: &[0x14, 0x06, 0x07],
    },
    OemDtcOverlay {
        oem: OemGroup::GmChevrolet,
        code: "P1516",
        title: "Throttle Actuator Control Module Position Error",
        explanation: "Commanded electronic throttle position differs from actual TPS feedback.",
        likely_causes: &["Carbon buildup in throttle body", "Failing throttle actuator", "Harness fault"],
        related_pids: &[0x11, 0x47, 0x49],
    },
    // Mercedes-Benz
    OemDtcOverlay {
        oem: OemGroup::MercedesBenz,
        code: "P1570",
        title: "Drive Authorization / Immobilizer Interlock",
        explanation: "ECM did not receive valid start enable from the EIS/FBS module.",
        likely_causes: &["Key recognition fault", "Low battery voltage", "CAN communication drop"],
        related_pids: &[0x42],
    },
    OemDtcOverlay {
        oem: OemGroup::MercedesBenz,
        code: "P1228",
        title: "Engine Coolant Temperature / Thermostat Plausibility",
        explanation: "Warm-up slope does not match Mercedes thermal model.",
        likely_causes: &["Stuck open thermostat", "Faulty ECT sensor"],
        related_pids: &[0x05, 0x0F],
    },
    OemDtcOverlay {
        oem: OemGroup::MercedesBenz,
        code: "P1605",
        title: "CAN Communication Fault With ABS/ESP",
        explanation: "Engine computer lost wheel-speed or torque-request frames from ESP.",
        likely_causes: &["Low voltage", "Wheel speed sensor fault", "CAN connector corrosion"],
        related_pids: &[0x0D, 0x42],
    },
    // Subaru
    OemDtcOverlay {
        oem: OemGroup::Subaru,
        code: "P1153",
        title: "Front O2 Sensor Circuit Low Input (Bank 1)",
        explanation: "Subaru front wideband/O2 sensor voltage stayed below threshold.",
        likely_causes: &["Failed front A/F sensor", "Wiring open/short", "Exhaust leak"],
        related_pids: &[0x06, 0x44],
    },
    OemDtcOverlay {
        oem: OemGroup::Subaru,
        code: "P1443",
        title: "EVAP Purge Control Solenoid Valve Low/High",
        explanation: "Purge solenoid electrical fault detected in Subaru EVAP diagnostics.",
        likely_causes: &["Faulty purge valve", "Pinched vacuum line", "Connector corrosion"],
        related_pids: &[0x2E, 0x2F],
    },
    OemDtcOverlay {
        oem: OemGroup::Subaru,
        code: "P1518",
        title: "Starter Switch Circuit Low Input",
        explanation: "ECM did not see expected starter-signal voltage during cranking.",
        likely_causes: &["Weak battery", "Neutral safety switch", "Starter relay fault"],
        related_pids: &[0x42],
    },
    // Nissan / Infiniti
    OemDtcOverlay {
        oem: OemGroup::NissanInfiniti,
        code: "P1148",
        title: "Closed Loop Control Function (Bank 1)",
        explanation: "Nissan ECM could not enter closed-loop fuel control using the front A/F sensor.",
        likely_causes: &["Failed upstream A/F sensor", "Heater circuit fault", "Vacuum leak"],
        related_pids: &[0x06, 0x07, 0x44],
    },
    OemDtcOverlay {
        oem: OemGroup::NissanInfiniti,
        code: "P1273",
        title: "Air/Fuel Ratio Sensor 1 Lean Shift (Bank 1)",
        explanation: "Exhaust mixture shifted leaner than target under cruise/load.",
        likely_causes: &["Dirty MAF", "Exhaust manifold crack", "Low fuel pressure"],
        related_pids: &[0x06, 0x07, 0x10],
    },
    OemDtcOverlay {
        oem: OemGroup::NissanInfiniti,
        code: "P1778",
        title: "CVT Step Motor Circuit Fault",
        explanation: "Nissan CVT transmission step motor failed to track target ratio.",
        likely_causes: &["Faulty step motor", "Degraded CVT fluid", "Low line pressure"],
        related_pids: &[0x0C, 0x0D],
    },
    // Hyundai / Kia
    OemDtcOverlay {
        oem: OemGroup::HyundaiKia,
        code: "P1159",
        title: "Variable Intake System Motor Fault",
        explanation: "VIS manifold flap actuator did not reach expected position.",
        likely_causes: &["Seized intake flap", "Damaged VIS motor", "Wiring fault"],
        related_pids: &[0x0B, 0x10],
    },
    OemDtcOverlay {
        oem: OemGroup::HyundaiKia,
        code: "P1326",
        title: "Knock Sensor Detection System (KSDS)",
        explanation: "Hyundai/Kia knock detection algorithm flagged abnormal bearing/engine noise.",
        likely_causes: &["Engine bearing wear", "Faulty knock sensor", "KSDS update needed"],
        related_pids: &[0x0C, 0x0E, 0x5C],
    },
    OemDtcOverlay {
        oem: OemGroup::HyundaiKia,
        code: "P1690",
        title: "Immobilizer Smartra No Response",
        explanation: "No authentication response from Hyundai/Kia immobilizer antenna module.",
        likely_causes: &["Key transponder issue", "Faulty Smartra ring", "Low battery"],
        related_pids: &[0x42],
    },
];

/// Looks up a manufacturer-specific DTC overlay matching both the vehicle's VIN WMI and DTC code.
pub fn find_oem_dtc(vin: &str, code: &str) -> Option<&'static OemDtcOverlay> {
    let oem = oem_from_vin(vin)?;
    let upper = code.trim().to_ascii_uppercase();
    OEM_DTCS
        .iter()
        .find(|o| o.oem == oem && o.code.eq_ignore_ascii_case(&upper))
}

/// Lists all available OEM DTC overlays for the vehicle identified by `vin`.
pub fn oem_dtcs_for_vin(vin: &str) -> Vec<&'static OemDtcOverlay> {
    let Some(oem) = oem_from_vin(vin) else {
        return Vec::new();
    };
    OEM_DTCS.iter().filter(|o| o.oem == oem).collect()
}
