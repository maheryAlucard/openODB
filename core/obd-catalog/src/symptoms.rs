#[derive(Debug, Clone)]
pub struct SymptomSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub keywords: &'static [&'static str],
    pub plain_summary: &'static str,
    pub related_pids: &'static [u8],
    pub related_dtcs: &'static [&'static str],
}

#[derive(Debug, Clone)]
pub struct GuidedCheckSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub steps: &'static [&'static str],
    pub pids_to_monitor: &'static [u8],
    pub dtc_modes_to_scan: &'static [u8],
}

const SYMPTOMS: &[SymptomSpec] = &[
    SymptomSpec {
        id: "overheating",
        title: "Overheating / High Temperature",
        keywords: &["overheat", "overheating", "hot", "steam", "coolant", "fan", "temperature"],
        plain_summary: "Watch live coolant temperature closely and check for P0217 or thermostat faults.",
        related_pids: &[0x05, 0x0C, 0x0D],
        related_dtcs: &["P0217", "P0128", "P0118"],
    },
    SymptomSpec {
        id: "misfire",
        title: "Misfire / Rough Idle",
        keywords: &["misfire", "shaking", "vibration", "rough idle", "stutter", "sputter"],
        plain_summary: "Monitor RPM stability, engine load, and fuel trims while scanning P030x misfire codes.",
        related_pids: &[0x0C, 0x04, 0x06, 0x07],
        related_dtcs: &["P0300", "P0301", "P0302", "P0303", "P0304"],
    },
    SymptomSpec {
        id: "weak_battery",
        title: "Weak Battery / Won't Start",
        keywords: &["battery", "dead", "wont start", "crank", "alternator", "voltage", "charging"],
        plain_summary: "Compare resting voltage (12.4–12.7V) against engine-running charging voltage (13.6–14.6V).",
        related_pids: &[0x42, 0x0C],
        related_dtcs: &["P0562", "U0100"],
    },
    SymptomSpec {
        id: "poor_economy",
        title: "Poor Fuel Economy",
        keywords: &["mpg", "fuel", "gas", "mileage", "consumption", "economy"],
        plain_summary: "Check long-term fuel trims, coolant warmup temp, and MAF readings for inefficiency.",
        related_pids: &[0x06, 0x07, 0x05, 0x10],
        related_dtcs: &["P0171", "P0174", "P0128", "P0420"],
    },
    SymptomSpec {
        id: "loss_of_power",
        title: "Loss of Power / Sluggish",
        keywords: &["power", "slow", "sluggish", "acceleration", "limp", "hesitation"],
        plain_summary: "Review throttle response, MAF airflow, manifold pressure, and active fault codes.",
        related_pids: &[0x11, 0x10, 0x0B, 0x0C, 0x04],
        related_dtcs: &["P0101", "P0300", "P0420"],
    },
    SymptomSpec {
        id: "check_engine_light",
        title: "Check Engine Light On",
        keywords: &["cel", "check engine", "warning light", "mil", "fault", "code"],
        plain_summary: "Run a quick active, pending, and permanent DTC scan with plain-language explanations.",
        related_pids: &[0x05, 0x42, 0x06, 0x07],
        related_dtcs: &["P0300", "P0171", "P0420", "P0442"],
    },
    SymptomSpec {
        id: "emissions_readiness",
        title: "Emissions Inspection Readiness",
        keywords: &["emissions", "smog", "inspection", "mot", "readiness", "test"],
        plain_summary: "Verify no active fault codes exist and review catalyst, EVAP, and fuel trim stability.",
        related_pids: &[0x05, 0x06, 0x07, 0x2F],
        related_dtcs: &["P0420", "P0442", "P0171", "P0128"],
    },
];

const GUIDED_CHECKS: &[GuidedCheckSpec] = &[
    GuidedCheckSpec {
        id: "quick_health_check",
        title: "Quick Health Check",
        summary: "One-tap scan for fault codes, battery voltage, coolant temperature, and idle RPM.",
        steps: &[
            "Turn ignition ON (engine idling if safe).",
            "Scan active and pending fault codes.",
            "Confirm voltage is between 13.5V and 14.8V while running.",
            "Confirm coolant temperature stabilizes between 85°C and 102°C.",
        ],
        pids_to_monitor: &[0x42, 0x05, 0x0C],
        dtc_modes_to_scan: &[0x03, 0x07],
    },
    GuidedCheckSpec {
        id: "battery_charging_check",
        title: "Battery & Charging Check",
        summary: "Verify 12V battery health and alternator output in under a minute.",
        steps: &[
            "Key ON, engine OFF: verify voltage is at least 12.2V.",
            "Start the engine and let it idle.",
            "Verify charging voltage climbs to 13.6V–14.6V.",
            "Scan for low-voltage or communication codes (P0562, U0100).",
        ],
        pids_to_monitor: &[0x42, 0x0C],
        dtc_modes_to_scan: &[0x03, 0x07],
    },
    GuidedCheckSpec {
        id: "overheating_check",
        title: "Cooling & Overheating Check",
        summary: "Watch live coolant temperature trends and inspect cooling-related fault codes.",
        steps: &[
            "Stop safely if coolant temp exceeds 110°C.",
            "Watch whether temperature stabilizes around 90–100°C.",
            "Scan for P0217, P0128, or P0118 fault codes.",
        ],
        pids_to_monitor: &[0x05, 0x0C, 0x0F],
        dtc_modes_to_scan: &[0x03, 0x07],
    },
    GuidedCheckSpec {
        id: "pre_purchase_scan",
        title: "Used Car Pre-Purchase Scan",
        summary: "Check active, pending, and permanent DTCs that may reveal recently cleared faults.",
        steps: &[
            "Scan Mode 03 (Active), Mode 07 (Pending), and Mode 0A (Permanent) codes.",
            "Inspect long-term fuel trim for hidden lean/rich issues.",
            "Verify battery voltage and warmup coolant temperature.",
        ],
        pids_to_monitor: &[0x06, 0x07, 0x05, 0x42],
        dtc_modes_to_scan: &[0x03, 0x07, 0x0A],
    },
];

pub fn all_symptoms() -> &'static [SymptomSpec] {
    SYMPTOMS
}

pub fn all_guided_checks() -> &'static [GuidedCheckSpec] {
    GUIDED_CHECKS
}
