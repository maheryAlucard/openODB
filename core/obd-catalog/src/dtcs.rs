#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtcSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone)]
pub struct DtcSpec {
    pub code: &'static str,
    pub title: &'static str,
    pub plain_explanation: &'static str,
    pub likely_causes: &'static [&'static str],
    pub severity: DtcSeverity,
    pub related_pids: &'static [u8],
}

const DTCS: &[DtcSpec] = &[
    DtcSpec {
        code: "P0300",
        title: "Random/Multiple Cylinder Misfire",
        plain_explanation: "The engine is misfiring across more than one cylinder, often causing shaking or rough idle.",
        likely_causes: &["Worn spark plugs or ignition coils", "Vacuum leak", "Low fuel pressure", "Sensor fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x06, 0x07, 0x10],
    },
    DtcSpec {
        code: "P0301",
        title: "Cylinder 1 Misfire Detected",
        plain_explanation: "Cylinder 1 is not combusting fuel consistently, causing rough idle and reduced power.",
        likely_causes: &["Faulty ignition coil on cylinder 1", "Fouled spark plug", "Clogged injector", "Low compression"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x04, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0302",
        title: "Cylinder 2 Misfire Detected",
        plain_explanation: "Cylinder 2 is misfiring intermittently or continuously.",
        likely_causes: &["Faulty ignition coil on cylinder 2", "Worn spark plug", "Fuel injector issue"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x04, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0303",
        title: "Cylinder 3 Misfire Detected",
        plain_explanation: "Cylinder 3 is misfiring intermittently or continuously.",
        likely_causes: &["Faulty ignition coil on cylinder 3", "Worn spark plug", "Fuel injector issue"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x04, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0304",
        title: "Cylinder 4 Misfire Detected",
        plain_explanation: "Cylinder 4 is misfiring intermittently or continuously.",
        likely_causes: &["Faulty ignition coil on cylinder 4", "Worn spark plug", "Fuel injector issue"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x04, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0171",
        title: "System Too Lean (Bank 1)",
        plain_explanation: "Too much air or too little fuel is reaching Bank 1 cylinders.",
        likely_causes: &["Intake vacuum leak", "Dirty MAF sensor", "Weak fuel pump", "Clogged injector"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x06, 0x07, 0x10, 0x0B],
    },
    DtcSpec {
        code: "P0174",
        title: "System Too Lean (Bank 2)",
        plain_explanation: "Too much air or too little fuel is reaching Bank 2 cylinders.",
        likely_causes: &["Intake vacuum leak", "Dirty MAF sensor", "Exhaust leak before O2 sensor"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x06, 0x07, 0x10, 0x0B],
    },
    DtcSpec {
        code: "P0420",
        title: "Catalyst System Efficiency Below Threshold",
        plain_explanation: "The catalytic converter is not filtering exhaust gases as effectively as expected.",
        likely_causes: &["Aging catalytic converter", "Exhaust leak", "Failing downstream O2 sensor", "Unresolved misfire"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x06, 0x07, 0x05, 0x04],
    },
    DtcSpec {
        code: "P0128",
        title: "Coolant Thermostat Below Regulating Temp",
        plain_explanation: "The engine is taking too long to warm up, usually hurting cabin heat and fuel economy.",
        likely_causes: &["Thermostat stuck open", "Low coolant level", "Inaccurate coolant temp sensor"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x05, 0x0F],
    },
    DtcSpec {
        code: "P0217",
        title: "Engine Coolant Over Temperature",
        plain_explanation: "The engine has overheated above safe operating temperature. Stop driving safely to avoid damage.",
        likely_causes: &["Low coolant or leak", "Failed radiator fan", "Stuck closed thermostat", "Water pump failure"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x05, 0x0C, 0x0D],
    },
    DtcSpec {
        code: "P0562",
        title: "System Voltage Low",
        plain_explanation: "Electrical voltage dropped below normal levels, which can cause hard starts or glitches.",
        likely_causes: &["Weak 12V battery", "Failing alternator", "Corroded battery terminals or ground strap"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x42, 0x0C],
    },
    DtcSpec {
        code: "P0101",
        title: "Mass Air Flow Sensor Range/Performance",
        plain_explanation: "The MAF sensor reading does not match expected engine airflow.",
        likely_causes: &["Dirty MAF element", "Torn intake boot", "Air filter blockage", "Wiring fault"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x10, 0x0B, 0x11, 0x0C],
    },
    DtcSpec {
        code: "P0118",
        title: "Engine Coolant Temp Circuit High",
        plain_explanation: "The coolant temperature sensor signal is abnormally high (often reads extremely cold).",
        likely_causes: &["Open circuit or unplugged ECT connector", "Failed coolant temp sensor", "Damaged harness"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x05, 0x0F],
    },
    DtcSpec {
        code: "P0442",
        title: "EVAP System Small Leak",
        plain_explanation: "A small vapor leak was detected in the fuel evaporation control system.",
        likely_causes: &["Loose or worn gas cap", "Cracked EVAP hose", "Leaking purge valve"],
        severity: DtcSeverity::Info,
        related_pids: &[0x2F, 0x06, 0x07],
    },
    DtcSpec {
        code: "U0100",
        title: "Lost Communication With ECM/PCM",
        plain_explanation: "Another module on the CAN bus stopped receiving data from the main engine computer.",
        likely_causes: &["Low battery voltage", "CAN bus wiring fault", "Loose connector", "Faulty module"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42],
    },
];

pub fn all_dtcs() -> &'static [DtcSpec] {
    DTCS
}

pub fn find_dtc(code: &str) -> Option<&'static DtcSpec> {
    DTCS.iter().find(|d| d.code.eq_ignore_ascii_case(code))
}
