//! Curated automotive knowledge catalog: PIDs, DTCs, symptoms, and guided checks.

pub mod dtc_generic;
pub mod dtcs;
pub mod i18n;
pub mod oem_dtcs;
pub mod oem_pids;
pub mod pids;
pub mod symptoms;

pub use dtc_generic::{lookup_sae_j2012_generic, SAE_J2012_GENERIC_CAPACITY};
pub use dtcs::{
    all_dtcs, all_generic_dtcs, describe_dtc_fallback, find_dtc, find_generic_dtc_title,
    DtcSeverity, DtcSpec,
};
pub use i18n::{localize_dtc_summary, localize_pid_name, localize_status_label, Locale};
pub use oem_dtcs::{find_oem_dtc, oem_dtcs_for_vin, oem_from_vin, OemDtcOverlay, OemGroup};
pub use oem_pids::{
    builtin_oem_pid_packs, decode_oem_pid_value, oem_pid_pack_for_group, oem_pid_pack_for_vin,
    parse_oem_pid_pack_json, OemPidFormula, OemPidPack, OemPidSpec,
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
        assert!(u_title.contains("Control Module"));
    }

    #[test]
    fn sae_j2012_generic_lookup_covers_over_3000_codes() {
        const {
            assert!(SAE_J2012_GENERIC_CAPACITY >= 3_000);
        }
        assert!(lookup_sae_j2012_generic("P2138")
            .unwrap()
            .contains("Throttle/Pedal"));
        assert!(lookup_sae_j2012_generic("C0035").unwrap().contains("ABS"));
        assert!(lookup_sae_j2012_generic("U0155")
            .unwrap()
            .contains("Instrument Panel"));
        assert!(lookup_sae_j2012_generic("P1234").is_none());
    }

    #[test]
    fn vin_wmi_selects_oem_overlay_packs() {
        assert_eq!(
            oem_from_vin("1HGCM82633A004352"),
            Some(OemGroup::HondaAcura)
        );
        assert_eq!(
            oem_from_vin("WVWZZZ1KZ6W123456"),
            Some(OemGroup::VwAudiGroup)
        );
        assert_eq!(oem_from_vin("WBA3A5C50DF123456"), Some(OemGroup::BmwMini));

        let vtec = find_oem_dtc("1HGCM82633A004352", "P1259").unwrap();
        assert!(vtec.title.contains("VTEC"));
        assert!(oem_dtcs_for_vin("1HGCM82633A004352").len() >= 3);
        assert!(find_oem_dtc("WVWZZZ1KZ6W123456", "P1259").is_none());
    }

    #[test]
    fn localizes_pids_dtcs_and_status_across_four_languages() {
        assert_eq!(Locale::from_code("fr-FR"), Locale::Fr);
        assert_eq!(Locale::from_code("es_ES"), Locale::Es);
        assert_eq!(Locale::from_code("de"), Locale::De);
        assert_eq!(Locale::from_code("ja"), Locale::En);

        assert_eq!(
            localize_pid_name(Locale::Fr, 0x0C, "Engine RPM"),
            "Régime moteur"
        );
        assert_eq!(
            localize_pid_name(Locale::Es, 0x05, "Coolant"),
            "Temperatura del refrigerante"
        );
        assert_eq!(
            localize_pid_name(Locale::De, 0x0D, "Speed"),
            "Fahrzeuggeschwindigkeit"
        );

        let (fr_t, _) = localize_dtc_summary(Locale::Fr, "P0301", "Misfire", "Explain");
        assert!(fr_t.contains("cylindre 1"));
        assert_eq!(localize_status_label(Locale::De, "active"), "Aktiv");
    }
}
