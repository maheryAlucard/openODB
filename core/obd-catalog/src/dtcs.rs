use crate::dtc_generic::{lookup_sae_j2012_generic, GENERIC_DTCS};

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
        related_pids: &[0x06, 0x07, 0x3C, 0x15],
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
        related_pids: &[0x2F, 0x2E, 0x32],
    },
    DtcSpec {
        code: "U0100",
        title: "Lost Communication With ECM/PCM",
        plain_explanation: "Another module on the CAN bus stopped receiving data from the main engine computer.",
        likely_causes: &["Low battery voltage", "CAN bus wiring fault", "Loose connector", "Faulty module"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42],
    },
    DtcSpec {
        code: "P0113",
        title: "Intake Air Temp Sensor Circuit High",
        plain_explanation: "The ECU reads an abnormally cold intake air temperature due to an open circuit or unplugged sensor.",
        likely_causes: &["Unplugged IAT connector", "Failed IAT sensor", "Damaged harness wire"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0F, 0x10],
    },
    DtcSpec {
        code: "P0131",
        title: "O2 Sensor Circuit Low Voltage (B1S1)",
        plain_explanation: "The upstream oxygen sensor is stuck reporting a lean exhaust mixture.",
        likely_causes: &["Exhaust or vacuum leak", "Failing O2 sensor", "Low fuel pressure", "Wiring short to ground"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x14, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0135",
        title: "O2 Sensor Heater Circuit Malfunction (B1S1)",
        plain_explanation: "The heater inside the upstream oxygen sensor is not warming up quickly enough.",
        likely_causes: &["Burned-out O2 sensor heater", "Blown fuse", "Corroded connector"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x14, 0x05, 0x42],
    },
    DtcSpec {
        code: "P0172",
        title: "System Too Rich (Bank 1)",
        plain_explanation: "Too much fuel or too little air is entering Bank 1 cylinders, often causing black smoke or fuel smell.",
        likely_causes: &["Leaking fuel injector", "Dirty air filter", "Faulty MAF sensor", "High fuel pressure"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x06, 0x07, 0x10, 0x23],
    },
    DtcSpec {
        code: "P0335",
        title: "Crankshaft Position Sensor Circuit",
        plain_explanation: "The ECU lost the main engine speed/position signal, often causing stalling or a no-start.",
        likely_causes: &["Failing crank position sensor", "Damaged reluctor wheel", "Open wiring or connector"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x42],
    },
    DtcSpec {
        code: "P0340",
        title: "Camshaft Position Sensor Circuit",
        plain_explanation: "The ECU cannot reliably read camshaft timing position, hurting starting and smoothness.",
        likely_causes: &["Failing camshaft position sensor", "Timing belt/chain stretch", "Loose wiring"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x0E],
    },
    DtcSpec {
        code: "P0401",
        title: "EGR Flow Insufficient Detected",
        plain_explanation: "Exhaust gas recirculation flow is lower than expected, raising combustion temperatures.",
        likely_causes: &["Carbon-clogged EGR passage or valve", "Faulty EGR solenoid", "Vacuum hose leak"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x2C, 0x2D, 0x05],
    },
    DtcSpec {
        code: "P0455",
        title: "EVAP System Large Leak Detected",
        plain_explanation: "A large vapor leak was detected in the fuel tank evaporative system.",
        likely_causes: &["Missing or loose gas cap", "Disconnected EVAP hose", "Stuck-open purge or vent valve"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x2F, 0x2E, 0x32],
    },
    DtcSpec {
        code: "P0505",
        title: "Idle Air Control System Malfunction",
        plain_explanation: "The ECU cannot keep engine idle RPM steady, causing surging or stalling at stops.",
        likely_causes: &["Dirty throttle body", "Failing idle air control valve", "Vacuum leak"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0C, 0x11, 0x0B],
    },
    DtcSpec {
        code: "P0700",
        title: "Transmission Control System Malfunction",
        plain_explanation: "The transmission computer has requested the Check Engine Light due to a shifting or solenoid fault.",
        likely_causes: &["Low or degraded transmission fluid", "Shift solenoid fault", "Speed sensor or wiring issue"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0D, 0x0C, 0x42],
    },
    DtcSpec {
        code: "P0299",
        title: "Turbocharger Underboost Condition",
        plain_explanation: "The turbocharger is producing less boost pressure than the ECU expects, causing sluggish acceleration.",
        likely_causes: &["Charge-pipe or intercooler boost leak", "Stuck wastegate actuator", "Worn turbocharger", "Faulty boost solenoid"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0B, 0x70, 0x10],
    },
    DtcSpec {
        code: "P0234",
        title: "Turbocharger Overboost Condition",
        plain_explanation: "Boost pressure exceeded safe limits, risking engine knock or limp-mode protection.",
        likely_causes: &["Stuck wastegate or VNT vanes", "Damaged boost control hose", "Faulty boost solenoid or MAP sensor"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0B, 0x70, 0x0E],
    },
    DtcSpec {
        code: "P2002",
        title: "DPF Efficiency Below Threshold (Bank 1)",
        plain_explanation: "The diesel particulate filter is not trapping soot properly or has abnormal differential pressure.",
        likely_causes: &["Clogged or failed DPF core", "Differential pressure sensor fault", "Frequent short trips preventing regen"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x7A, 0x7C, 0x78],
    },
    DtcSpec {
        code: "P2463",
        title: "DPF Restriction — Soot Accumulation",
        plain_explanation: "Excessive soot has built up inside the diesel particulate filter; regeneration is needed.",
        likely_causes: &["Interrupted regen cycles", "Failed glow plug or EGT sensor", "Faulty DPF pressure sensor"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x7A, 0x7C, 0x78],
    },
    DtcSpec {
        code: "P0430",
        title: "Catalyst System Efficiency Below Threshold (Bank 2)",
        plain_explanation: "The Bank 2 catalytic converter is no longer reducing exhaust emissions efficiently.",
        likely_causes: &["Aging catalytic converter", "Exhaust leak before downstream O2 sensor", "Failing B2S2 O2 sensor"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x08, 0x09, 0x3D, 0x19],
    },
    DtcSpec {
        code: "P0087",
        title: "Fuel Rail/System Pressure Too Low",
        plain_explanation: "Fuel rail pressure dropped below target, often causing hesitation, hard starts, or stalling.",
        likely_causes: &["Clogged fuel filter", "Weak high-pressure or lift fuel pump", "Leaking pressure relief valve"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x23, 0x59, 0x06],
    },
    DtcSpec {
        code: "P0088",
        title: "Fuel Rail/System Pressure Too High",
        plain_explanation: "Fuel rail pressure climbed above target, risking rough running or injector damage.",
        likely_causes: &["Stuck fuel pressure regulator", "Faulty rail pressure sensor", "Restricted return line"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x23, 0x59, 0x06],
    },
    DtcSpec {
        code: "P0016",
        title: "Crankshaft–Camshaft Position Correlation (B1S1)",
        plain_explanation: "Crankshaft and camshaft timing signals are out of sync.",
        likely_causes: &["Stretched timing chain or slipped belt", "Low oil / stuck VVT solenoid", "Faulty cam/crank sensor"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x0E, 0x5C],
    },
    DtcSpec {
        code: "P0011",
        title: "Camshaft Timing Over-Advanced (Bank 1)",
        plain_explanation: "Variable valve timing on Bank 1 is stuck advanced beyond target.",
        likely_causes: &["Low or dirty engine oil", "Clogged or stuck VVT oil control solenoid", "Worn cam phaser"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0C, 0x5C, 0x0E],
    },
    DtcSpec {
        code: "P0456",
        title: "EVAP System Very Small Leak Detected",
        plain_explanation: "A tiny fuel vapor leak was detected—most often a slightly loose or aging gas cap seal.",
        likely_causes: &["Loose or cracked gas cap gasket", "Pinched or brittle EVAP hose", "Seeping purge valve"],
        severity: DtcSeverity::Info,
        related_pids: &[0x2E, 0x32, 0x2F],
    },
    DtcSpec {
        code: "P0507",
        title: "Idle Air Control RPM Higher Than Expected",
        plain_explanation: "Engine idle speed is stuck above normal target RPM.",
        likely_causes: &["Intake vacuum leak", "Dirty/sticking throttle body", "Unlearned idle after battery disconnect"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0C, 0x11, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0325",
        title: "Knock Sensor 1 Circuit (Bank 1)",
        plain_explanation: "The ECU lost the signal that listens for engine detonation/pinging, so it may pull timing.",
        likely_causes: &["Failed knock sensor", "Damaged sensor wiring or connector", "Loose mounting bolt"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0E, 0x0C, 0x04],
    },
    DtcSpec {
        code: "P0106",
        title: "MAP Sensor Range/Performance",
        plain_explanation: "Manifold pressure reading does not match throttle position and engine load.",
        likely_causes: &["Vacuum leak", "Faulty MAP sensor", "Carbon-clogged sensor port", "Corroded connector"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0B, 0x33, 0x11],
    },
    DtcSpec {
        code: "P0122",
        title: "Throttle Position Sensor A Circuit Low",
        plain_explanation: "The primary throttle position sensor voltage dropped below expected range.",
        likely_causes: &["Failing TPS sensor", "Short to ground or broken wire", "Water intrusion in connector"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x11, 0x45, 0x49],
    },
    DtcSpec {
        code: "P0133",
        title: "O2 Sensor Slow Response (B1S1)",
        plain_explanation: "The upstream Bank 1 oxygen sensor is switching between rich and lean too slowly.",
        likely_causes: &["Aging or contaminated O2 sensor", "Exhaust leak", "Corroded sensor wiring"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x14, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0141",
        title: "O2 Sensor Heater Circuit (B1S2)",
        plain_explanation: "The heater circuit inside the downstream Bank 1 oxygen sensor has failed.",
        likely_causes: &["Burned-out heater element", "Blown O2 heater fuse", "Open/corroded wiring"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x15, 0x42],
    },
    DtcSpec {
        code: "P0175",
        title: "System Too Rich (Bank 2)",
        plain_explanation: "Too much fuel or too little air is reaching Bank 2 cylinders.",
        likely_causes: &["Leaking injector", "High fuel pressure", "Dirty MAF sensor", "Exhaust leak before O2"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x08, 0x09, 0x10],
    },
    DtcSpec {
        code: "P0191",
        title: "Fuel Rail Pressure Sensor Range/Performance",
        plain_explanation: "The fuel rail pressure reading is erratic or implausible for current engine demand.",
        likely_causes: &["Faulty rail pressure sensor", "Weak fuel pump", "Clogged fuel filter"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x23, 0x22, 0x06],
    },
    DtcSpec {
        code: "P0201",
        title: "Cylinder 1 Injector Circuit/Open",
        plain_explanation: "The ECU detected an electrical open or fault on Cylinder 1's fuel injector.",
        likely_causes: &["Unplugged or corroded injector connector", "Failed injector coil", "Broken harness wire"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x06, 0x07],
    },
    DtcSpec {
        code: "P0218",
        title: "Transmission Fluid Over Temperature",
        plain_explanation: "Transmission fluid has overheated. Reduce load and let it cool safely to prevent damage.",
        likely_causes: &["Low or degraded transmission fluid", "Blocked transmission cooler", "Heavy towing in heat"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x05, 0x0D, 0x0C],
    },
    DtcSpec {
        code: "P0351",
        title: "Ignition Coil A Primary/Secondary Circuit",
        plain_explanation: "An electrical fault was detected in ignition coil A (usually Cylinder 1).",
        likely_causes: &["Failing ignition coil", "Loose/damaged coil connector", "Bad ECU driver"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x04, 0x06],
    },
    DtcSpec {
        code: "P0411",
        title: "Secondary Air Injection Incorrect Flow",
        plain_explanation: "Fresh air is not reaching the exhaust properly during cold-start warmup.",
        likely_causes: &["Failed air pump", "Stuck check valve", "Cracked vacuum hose"],
        severity: DtcSeverity::Info,
        related_pids: &[0x12, 0x05],
    },
    DtcSpec {
        code: "P0480",
        title: "Cooling Fan 1 Control Circuit",
        plain_explanation: "The primary radiator cooling fan circuit is not responding correctly, risking overheating in traffic.",
        likely_causes: &["Blown fan relay or fuse", "Failed fan motor", "Open wiring"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x05, 0x42],
    },
    DtcSpec {
        code: "P0500",
        title: "Vehicle Speed Sensor A Malfunction",
        plain_explanation: "The ECU is missing or receiving erratic vehicle speed data, affecting shifting and speedometer.",
        likely_causes: &["Failed VSS or ABS wheel speed sensor", "Damaged wiring", "Tone ring issue"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0D, 0x0C],
    },
    DtcSpec {
        code: "P0524",
        title: "Engine Oil Pressure Too Low",
        plain_explanation: "Engine oil pressure fell dangerously low. Stop the engine promptly to avoid severe damage.",
        likely_causes: &["Low engine oil level", "Failed oil pressure sensor", "Worn oil pump or bearings"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x5C, 0x0C],
    },
    DtcSpec {
        code: "P0563",
        title: "System Voltage High",
        plain_explanation: "Charging voltage rose above safe limits, risking battery or electronics damage.",
        likely_causes: &["Failed alternator voltage regulator", "Loose sense wire", "Defective battery"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42, 0x0C],
    },
    DtcSpec {
        code: "P0606",
        title: "ECM/PCM Processor Fault",
        plain_explanation: "The main engine computer detected an internal processor or watchdog error.",
        likely_causes: &["Low or unstable battery voltage", "Corroded ground strap", "Internal ECU fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42],
    },
    DtcSpec {
        code: "P0715",
        title: "Input/Turbine Speed Sensor Circuit",
        plain_explanation: "The transmission computer lost the input shaft speed signal, causing harsh or erratic shifts.",
        likely_causes: &["Failed input speed sensor", "Damaged wiring", "Low/contaminated fluid"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0C, 0x0D],
    },
    DtcSpec {
        code: "P0730",
        title: "Incorrect Gear Ratio",
        plain_explanation: "Actual transmission gear ratio does not match commanded gear, indicating slipping.",
        likely_causes: &["Low transmission fluid", "Worn clutch packs", "Shift solenoid fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x0C, 0x0D],
    },
    DtcSpec {
        code: "P0741",
        title: "Torque Converter Clutch Stuck Off",
        plain_explanation: "The torque converter is not locking up at highway speeds, hurting fuel economy and raising heat.",
        likely_causes: &["Low/dirty fluid", "Failed TCC solenoid", "Worn torque converter clutch"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x0C, 0x0D, 0x04],
    },
    DtcSpec {
        code: "P0A80",
        title: "Replace Hybrid Battery Pack",
        plain_explanation: "One or more hybrid battery cell blocks are weak or imbalanced beyond normal limits.",
        likely_causes: &["Aging hybrid battery cells", "Corroded bus bars", "Blocked battery cooling fan"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x5B, 0x42],
    },
    DtcSpec {
        code: "P2135",
        title: "Throttle/Pedal Position Sensor A/B Correlation",
        plain_explanation: "Redundant throttle position sensors disagree, commonly triggering limp mode.",
        likely_causes: &["Failing throttle body sensor", "Corroded connector", "Wiring fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x11, 0x47, 0x45],
    },
    DtcSpec {
        code: "P2181",
        title: "Cooling System Performance",
        plain_explanation: "Engine coolant is not warming up or regulating temperature as expected.",
        likely_causes: &["Thermostat stuck open", "Faulty ECT sensor", "Air pocket or low coolant"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x05, 0x46],
    },
    DtcSpec {
        code: "P2279",
        title: "Intake Air System Leak",
        plain_explanation: "Unmetered air is entering the engine after the MAF sensor or throttle body.",
        likely_causes: &["Split PCV hose", "Cracked intake boot", "Leaking brake booster line or gasket"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x06, 0x07, 0x10, 0x0B],
    },
    DtcSpec {
        code: "U0101",
        title: "Lost Communication With TCM",
        plain_explanation: "Other modules cannot reach the transmission control module on the CAN bus.",
        likely_causes: &["Low battery voltage", "Blown TCM fuse", "CAN wiring fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42, 0x0D],
    },
    DtcSpec {
        code: "U0121",
        title: "Lost Communication With ABS Module",
        plain_explanation: "The vehicle network stopped receiving messages from the ABS/stability control module.",
        likely_causes: &["Low battery voltage", "Blown ABS fuse", "CAN bus or connector fault"],
        severity: DtcSeverity::Critical,
        related_pids: &[0x42, 0x0D],
    },
    DtcSpec {
        code: "U0140",
        title: "Lost Communication With Body Control Module",
        plain_explanation: "Communication with the Body Control Module (lights, locks, wipers, power) was lost.",
        likely_causes: &["Weak 12V battery", "CAN bus wiring fault", "Loose BCM connector"],
        severity: DtcSeverity::Warning,
        related_pids: &[0x42],
    },
];

pub fn all_dtcs() -> &'static [DtcSpec] {
    DTCS
}

pub fn all_generic_dtcs() -> &'static [(&'static str, &'static str)] {
    GENERIC_DTCS
}

pub fn find_dtc(code: &str) -> Option<&'static DtcSpec> {
    DTCS.iter().find(|d| d.code.eq_ignore_ascii_case(code))
}

pub fn find_generic_dtc_title(code: &str) -> Option<&'static str> {
    GENERIC_DTCS
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code))
        .map(|(_, title)| *title)
}

/// Classifies any 5-character SAE J2012 code into a plain-language `(title, explanation)`
/// fallback when the exact code is not in the curated or generic offline tables.
pub fn describe_dtc_fallback(code: &str) -> (String, String) {
    let upper = code.trim().to_ascii_uppercase();
    if let Some(title) = lookup_sae_j2012_generic(&upper) {
        let explanation = format!(
            "Code {upper} is part of the standard SAE J2012 generic catalog: {title}. Inspect wiring, live sensor data, and OEM service pinpoints."
        );
        return (title, explanation);
    }

    let bytes = upper.as_bytes();
    if bytes.len() != 5 {
        return (
            "Unlisted Fault Code".to_string(),
            "This fault code is not in the offline catalog yet.".to_string(),
        );
    }

    let system = match bytes[0] {
        b'P' => "Powertrain",
        b'C' => "Chassis",
        b'B' => "Body",
        b'U' => "Network",
        _ => "Unknown System",
    };

    let scope = match bytes[1] {
        b'0' | b'2' | b'3' => "Generic (SAE)",
        b'1' => "Manufacturer-Specific",
        _ => "Extended",
    };

    let subsystem = if bytes[0] == b'U' {
        "CAN / Module Communication"
    } else if bytes[0] == b'P' {
        match bytes[2] {
            b'0' | b'1' | b'2' => "Fuel & Air Metering",
            b'3' => "Ignition / Misfire",
            b'4' => "Auxiliary Emissions Control",
            b'5' => "Vehicle Speed / Idle Control",
            b'6' => "Computer & Auxiliary Outputs",
            b'7' | b'8' | b'9' => "Transmission",
            b'A' => "Hybrid / EV Propulsion",
            _ => "Powertrain Subsystem",
        }
    } else {
        match bytes[0] {
            b'C' => "Braking / Steering / Suspension",
            b'B' => "Cabin / Restraints / Accessories",
            _ => "Vehicle Subsystem",
        }
    };

    let title = format!("{scope} {system} — {subsystem}");
    let explanation = format!(
        "Code {upper} belongs to the {system} ({scope}) family, specifically {subsystem}. Check service documentation for exact model-specific pinpoints."
    );
    (title, explanation)
}
