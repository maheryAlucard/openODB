//! Pre-flash safety interlock checks enforced before any ECU erase or write operation.

pub const MIN_FLASH_VOLTAGE_V: f64 = 12.5;
pub const MAX_FLASH_RPM: f64 = 10.0;
pub const MAX_FLASH_SPEED_KMH: f64 = 0.5;
pub const MAX_FLASH_LATENCY_MS: u32 = 80;

#[derive(Debug, Clone, PartialEq)]
pub struct FlashPreflightInput {
    pub adapter_qualified: bool,
    pub adapter_reason: String,
    pub battery_voltage_v: f64,
    pub engine_rpm: f64,
    pub vehicle_speed_kmh: f64,
    pub link_latency_ms: u32,
    pub link_error_count: u32,
    pub user_acknowledged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightCheckItem {
    pub id: &'static str,
    pub label: &'static str,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlashPreflightReport {
    pub can_proceed: bool,
    pub checks: Vec<PreflightCheckItem>,
    pub blocking_reasons: Vec<String>,
}

/// Evaluates all six mandatory pre-flash safety interlocks.
pub fn evaluate_flash_preflight(input: &FlashPreflightInput) -> FlashPreflightReport {
    let mut checks = Vec::with_capacity(6);

    checks.push(PreflightCheckItem {
        id: "adapter",
        label: "Adapter Hardware Qualification",
        passed: input.adapter_qualified,
        detail: input.adapter_reason.clone(),
    });

    let voltage_ok =
        input.battery_voltage_v.is_finite() && input.battery_voltage_v >= MIN_FLASH_VOLTAGE_V;
    checks.push(PreflightCheckItem {
        id: "voltage",
        label: "Battery Voltage",
        passed: voltage_ok,
        detail: if !input.battery_voltage_v.is_finite() {
            "No live battery voltage reading received yet. Wait for live telemetry.".to_string()
        } else if voltage_ok {
            format!("{:.1} V (minimum {MIN_FLASH_VOLTAGE_V:.1} V)", input.battery_voltage_v)
        } else {
            format!(
                "Battery voltage too low ({:.1} V < {MIN_FLASH_VOLTAGE_V:.1} V). Connect a regulated maintainer.",
                input.battery_voltage_v
            )
        },
    });

    let engine_off = input.engine_rpm.is_finite() && input.engine_rpm <= MAX_FLASH_RPM;
    checks.push(PreflightCheckItem {
        id: "engine_off",
        label: "Engine Stopped (KOEO)",
        passed: engine_off,
        detail: if !input.engine_rpm.is_finite() {
            "No live engine RPM reading received yet. Wait for live telemetry.".to_string()
        } else if engine_off {
            format!("{:.0} RPM (Key ON, Engine OFF)", input.engine_rpm)
        } else {
            format!(
                "Engine must be OFF before flashing (current: {:.0} RPM).",
                input.engine_rpm
            )
        },
    });

    let stationary =
        input.vehicle_speed_kmh.is_finite() && input.vehicle_speed_kmh <= MAX_FLASH_SPEED_KMH;
    checks.push(PreflightCheckItem {
        id: "stationary",
        label: "Vehicle Stationary",
        passed: stationary,
        detail: if !input.vehicle_speed_kmh.is_finite() {
            "No live vehicle speed reading received yet. Wait for live telemetry.".to_string()
        } else if stationary {
            format!("{:.1} km/h (parked)", input.vehicle_speed_kmh)
        } else {
            format!(
                "Vehicle must be stationary (current: {:.1} km/h).",
                input.vehicle_speed_kmh
            )
        },
    });

    let link_ok = input.link_latency_ms <= MAX_FLASH_LATENCY_MS && input.link_error_count == 0;
    checks.push(PreflightCheckItem {
        id: "link_stability",
        label: "Link Stability & Latency",
        passed: link_ok,
        detail: if link_ok {
            format!("{} ms latency, 0 link errors", input.link_latency_ms)
        } else {
            format!(
                "Link unstable ({} ms latency, max {MAX_FLASH_LATENCY_MS} ms; {} error(s)).",
                input.link_latency_ms, input.link_error_count
            )
        },
    });

    checks.push(PreflightCheckItem {
        id: "user_ack",
        label: "User Risk Acknowledgment",
        passed: input.user_acknowledged,
        detail: if input.user_acknowledged {
            "Confirmed by user.".to_string()
        } else {
            "Explicit user confirmation required before erasing or writing ECU memory.".to_string()
        },
    });

    let blocking_reasons: Vec<String> = checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| format!("{}: {}", c.label, c.detail))
        .collect();

    FlashPreflightReport {
        can_proceed: blocking_reasons.is_empty(),
        checks,
        blocking_reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passing_input() -> FlashPreflightInput {
        FlashPreflightInput {
            adapter_qualified: true,
            adapter_reason: "Qualified wired adapter".to_string(),
            battery_voltage_v: 13.2,
            engine_rpm: 0.0,
            vehicle_speed_kmh: 0.0,
            link_latency_ms: 12,
            link_error_count: 0,
            user_acknowledged: true,
        }
    }

    #[test]
    fn passes_when_all_six_interlocks_are_satisfied() {
        let report = evaluate_flash_preflight(&passing_input());
        assert!(report.can_proceed);
        assert_eq!(report.checks.len(), 6);
        assert!(report.blocking_reasons.is_empty());
    }

    #[test]
    fn blocks_each_individual_interlock_violation() {
        let mut inp = passing_input();
        inp.adapter_qualified = false;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.battery_voltage_v = 12.1;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.engine_rpm = 750.0;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.vehicle_speed_kmh = 5.0;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.link_latency_ms = 150;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.link_error_count = 1;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);

        let mut inp = passing_input();
        inp.user_acknowledged = false;
        assert!(!evaluate_flash_preflight(&inp).can_proceed);
    }

    #[test]
    fn blocks_nan_missing_telemetry() {
        let mut inp = passing_input();
        inp.battery_voltage_v = f64::NAN;
        let report = evaluate_flash_preflight(&inp);
        assert!(!report.can_proceed);
        assert!(report
            .blocking_reasons
            .iter()
            .any(|r| r.contains("No live battery voltage")));

        let mut inp = passing_input();
        inp.engine_rpm = f64::NAN;
        let report = evaluate_flash_preflight(&inp);
        assert!(!report.can_proceed);
        assert!(report
            .blocking_reasons
            .iter()
            .any(|r| r.contains("No live engine RPM")));

        let mut inp = passing_input();
        inp.vehicle_speed_kmh = f64::NAN;
        let report = evaluate_flash_preflight(&inp);
        assert!(!report.can_proceed);
        assert!(report
            .blocking_reasons
            .iter()
            .any(|r| r.contains("No live vehicle speed")));
    }
}
