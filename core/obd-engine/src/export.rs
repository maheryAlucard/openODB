//! Datazap / MegaLogViewer-compatible wide-table CSV exporter for synchronized tuner logs.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::ring_buffer::Sample;

const DEFAULT_BARO_KPA: f64 = 101.325;
const GAS_STOICH_AFR: f64 = 14.7;

/// Maps common tuning PIDs to Datazap/MegaLogViewer-friendly column headers.
pub fn tuner_csv_header_for_pid(pid: u8) -> String {
    match pid {
        0x0C => "RPM (rpm)".to_string(),
        0x0D => "Speed (km/h)".to_string(),
        0x0B => "MAP (kPa)".to_string(),
        0x11 => "Throttle (%)".to_string(),
        0x0E => "Timing Adv (deg)".to_string(),
        0x44 => "Lambda (ratio)".to_string(),
        0x04 => "Engine Load (%)".to_string(),
        0x06 => "STFT B1 (%)".to_string(),
        0x07 => "LTFT B1 (%)".to_string(),
        0x08 => "STFT B2 (%)".to_string(),
        0x09 => "LTFT B2 (%)".to_string(),
        0x10 => "MAF (g/s)".to_string(),
        0x23 => "Fuel Rail (kPa)".to_string(),
        0x05 => "Coolant (C)".to_string(),
        0x0F => "IAT (C)".to_string(),
        0x33 => "Baro (kPa)".to_string(),
        0x42 => "Voltage (V)".to_string(),
        other => format!("PID 0x{other:02X}"),
    }
}

/// Exports asynchronous per-PID sample histories into a synchronized wide CSV table.
///
/// Each row represents a unique timestamp relative to the first sample (`Time (s)`).
/// Values are carried forward (sample-and-hold) across slower-polled PIDs; cells remain
/// blank only before a PID has produced its first reading.
pub fn export_tuner_csv(series: &[(u8, &[Sample])], include_derived: bool) -> String {
    let mut timestamps = BTreeSet::new();
    for &(_, samples) in series {
        for s in samples {
            timestamps.insert(s.timestamp_ms);
        }
    }
    let Some(&t0) = timestamps.first() else {
        return String::new();
    };

    let map_idx = series.iter().position(|&(pid, _)| pid == 0x0B);
    let baro_idx = series.iter().position(|&(pid, _)| pid == 0x33);
    let lambda_idx = series.iter().position(|&(pid, _)| pid == 0x44);
    let emit_boost = include_derived && map_idx.is_some();
    let emit_afr = include_derived && lambda_idx.is_some();

    let mut out = String::new();
    out.push_str("Time (s)");
    for &(pid, _) in series {
        out.push(',');
        out.push_str(&tuner_csv_header_for_pid(pid));
    }
    if emit_boost {
        out.push_str(",Boost (kPa)");
    }
    if emit_afr {
        out.push_str(",AFR (gas)");
    }
    out.push('\n');

    let mut cursors = vec![0usize; series.len()];
    let mut current: Vec<Option<f64>> = vec![None; series.len()];

    for ts in timestamps {
        let elapsed_s = ts.saturating_sub(t0) as f64 / 1000.0;
        let _ = write!(out, "{elapsed_s:.3}");

        for (i, &(_, samples)) in series.iter().enumerate() {
            while cursors[i] < samples.len() && samples[cursors[i]].timestamp_ms <= ts {
                current[i] = Some(samples[cursors[i]].value);
                cursors[i] += 1;
            }
            out.push(',');
            if let Some(val) = current[i] {
                let _ = write!(out, "{val:.3}");
            }
        }

        if emit_boost {
            out.push(',');
            if let Some(map_val) = map_idx.and_then(|i| current[i]) {
                let baro_val = baro_idx
                    .and_then(|i| current[i])
                    .unwrap_or(DEFAULT_BARO_KPA);
                let _ = write!(out, "{:.3}", map_val - baro_val);
            }
        }

        if emit_afr {
            out.push(',');
            if let Some(lambda_val) = lambda_idx.and_then(|i| current[i]) {
                let _ = write!(out, "{:.3}", lambda_val * GAS_STOICH_AFR);
            }
        }

        out.push('\n');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_series_produces_empty_csv() {
        assert_eq!(export_tuner_csv(&[], true), "");
        let empty: &[Sample] = &[];
        assert_eq!(export_tuner_csv(&[(0x0C, empty)], true), "");
    }

    #[test]
    fn maps_standard_and_fallback_headers() {
        assert_eq!(tuner_csv_header_for_pid(0x0C), "RPM (rpm)");
        assert_eq!(tuner_csv_header_for_pid(0x0B), "MAP (kPa)");
        assert_eq!(tuner_csv_header_for_pid(0x44), "Lambda (ratio)");
        assert_eq!(tuner_csv_header_for_pid(0x77), "PID 0x77");
    }

    #[test]
    fn aligns_async_rates_with_carry_forward_and_derived_columns() {
        let rpm = [
            Sample {
                timestamp_ms: 1000,
                value: 2500.0,
            },
            Sample {
                timestamp_ms: 1500,
                value: 3500.0,
            },
            Sample {
                timestamp_ms: 2000,
                value: 4500.0,
            },
        ];
        let map = [
            Sample {
                timestamp_ms: 1000,
                value: 150.0,
            },
            Sample {
                timestamp_ms: 2000,
                value: 200.0,
            },
        ];
        let lambda = [
            Sample {
                timestamp_ms: 1500,
                value: 0.85,
            },
            Sample {
                timestamp_ms: 2000,
                value: 0.82,
            },
        ];

        let csv = export_tuner_csv(&[(0x0C, &rpm), (0x0B, &map), (0x44, &lambda)], true);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            "Time (s),RPM (rpm),MAP (kPa),Lambda (ratio),Boost (kPa),AFR (gas)"
        );
        // At t=0.000s lambda has not arrived yet -> blank lambda and blank AFR; boost uses 101.325 default baro.
        assert_eq!(lines[1], "0.000,2500.000,150.000,,48.675,");
        // At t=0.500s MAP carries forward 150.000; lambda arrives at 0.850 -> AFR 12.495.
        assert_eq!(lines[2], "0.500,3500.000,150.000,0.850,48.675,12.495");
        // At t=1.000s all PIDs updated -> boost 98.675, AFR 12.054.
        assert_eq!(lines[3], "1.000,4500.000,200.000,0.820,98.675,12.054");
    }

    #[test]
    fn uses_live_baro_pid_when_present_and_omits_derived_when_disabled() {
        let map = [Sample {
            timestamp_ms: 0,
            value: 200.0,
        }];
        let baro = [Sample {
            timestamp_ms: 0,
            value: 98.0,
        }];

        let with_derived = export_tuner_csv(&[(0x0B, &map), (0x33, &baro)], true);
        let lines: Vec<&str> = with_derived.lines().collect();
        assert_eq!(lines[0], "Time (s),MAP (kPa),Baro (kPa),Boost (kPa)");
        assert_eq!(lines[1], "0.000,200.000,98.000,102.000");

        let raw = export_tuner_csv(&[(0x0B, &map), (0x33, &baro)], false);
        assert_eq!(raw.lines().next().unwrap(), "Time (s),MAP (kPa),Baro (kPa)");
    }
}
