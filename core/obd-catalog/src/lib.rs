//! Curated automotive knowledge catalog: PIDs, DTCs, symptoms, and guided checks.

pub mod dtc_generic;
pub mod dtcs;
pub mod pids;
pub mod symptoms;

pub use dtcs::{
    all_dtcs, all_generic_dtcs, describe_dtc_fallback, find_dtc, find_generic_dtc_title,
    DtcSeverity, DtcSpec,
};
pub use pids::{all_pids, find_pid, PidCategory, PidSpec};
pub use symptoms::{all_guided_checks, all_symptoms, GuidedCheckSpec, SymptomSpec};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_pids_are_unique_and_over_100() {
        let pids = all_pids();
        assert!(pids.len() >= 100, "expected 100+ PIDs, got {}", pids.len());
        let mut seen = HashSet::new();
        for p in pids {
            assert!(
                seen.insert(p.code),
                "duplicate PID code 0x{:02X} ({})",
                p.code,
                p.short_name
            );
        }
    }

    #[test]
    fn catalog_dtcs_have_no_duplicates_and_cover_generic_table() {
        let curated = all_dtcs();
        let generic = all_generic_dtcs();
        let mut seen_curated = HashSet::new();
        for d in curated {
            assert!(
                seen_curated.insert(d.code),
                "duplicate curated DTC {}",
                d.code
            );
        }
        let mut seen_generic = HashSet::new();
        for (code, title) in generic {
            assert!(!title.is_empty(), "empty generic DTC title for {code}");
            assert!(seen_generic.insert(*code), "duplicate generic DTC {code}");
            assert!(
                !seen_curated.contains(code),
                "DTC {code} duplicated between curated and generic tables"
            );
        }
        assert!(curated.len() + generic.len() >= 300);
    }

    #[test]
    fn symptoms_and_guided_checks_meet_targets() {
        assert!(all_symptoms().len() >= 30);
        assert!(all_guided_checks().len() >= 8);
    }

    #[test]
    fn dtc_fallback_classifies_sae_j2012_prefixes() {
        let (title, _) = describe_dtc_fallback("P1234");
        assert!(title.contains("Manufacturer-Specific"));
        assert!(title.contains("Fuel & Air Metering"));

        let (u_title, _) = describe_dtc_fallback("U0199");
        assert!(u_title.contains("Network"));
        assert!(u_title.contains("CAN"));
    }
}
