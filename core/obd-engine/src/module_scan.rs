//! Whole-vehicle CAN ECU module scanner using UDS `0x3E` TesterPresent and `0x19` ReadDTCInformation.

use obd_protocol::{
    decode_read_dtc_by_status_mask_response, decode_tester_present_response,
    encode_read_dtc_by_status_mask, encode_tester_present, extract_iso_tp_payload,
    format_frame_hex, normalize_response_lines,
};

use crate::transport::Transport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleTarget {
    pub tx_header: u16,
    pub rx_header: u16,
    pub short_name: &'static str,
    pub name: &'static str,
}

/// Standard 11-bit CAN module request/response pairs probed during a full-vehicle scan.
pub const COMMON_CAN_MODULES: &[ModuleTarget] = &[
    ModuleTarget {
        tx_header: 0x7E0,
        rx_header: 0x7E8,
        short_name: "ECM",
        name: "Engine Control Module",
    },
    ModuleTarget {
        tx_header: 0x7E1,
        rx_header: 0x7E9,
        short_name: "TCM",
        name: "Transmission Control Module",
    },
    ModuleTarget {
        tx_header: 0x7E2,
        rx_header: 0x7EA,
        short_name: "ABS",
        name: "ABS / Stability Control",
    },
    ModuleTarget {
        tx_header: 0x7E3,
        rx_header: 0x7EB,
        short_name: "SRS",
        name: "Airbag / Restraint Control",
    },
    ModuleTarget {
        tx_header: 0x7E4,
        rx_header: 0x7EC,
        short_name: "BMS",
        name: "Hybrid / Battery Management",
    },
    ModuleTarget {
        tx_header: 0x760,
        rx_header: 0x768,
        short_name: "BCM",
        name: "Body Control Module",
    },
    ModuleTarget {
        tx_header: 0x720,
        rx_header: 0x728,
        short_name: "IPC",
        name: "Instrument Panel Cluster",
    },
    ModuleTarget {
        tx_header: 0x730,
        rx_header: 0x738,
        short_name: "EPS",
        name: "Electric Power Steering",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDtcEntry {
    pub code: String,
    pub status_mask: u8,
    pub active: bool,
    pub pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleScanResult {
    pub tx_header: u16,
    pub rx_header: u16,
    pub short_name: String,
    pub name: String,
    pub responding: bool,
    pub dtcs: Vec<ModuleDtcEntry>,
}

fn send_and_extract(transport: &mut dyn Transport, cmd: &str) -> Option<Vec<u8>> {
    let raw = transport.send_command(cmd).ok()?;
    let upper = raw.to_ascii_uppercase();
    if upper.contains("NO DATA")
        || upper.contains("UNABLE TO CONNECT")
        || upper.contains("BUS ERROR")
        || upper.contains("CAN ERROR")
        || upper.contains("TIMEOUT")
    {
        return None;
    }
    let lines = normalize_response_lines(&raw);
    if lines.is_empty() {
        return None;
    }
    extract_iso_tp_payload(&lines).ok()
}

/// Probes each target CAN module with UDS `0x3E` TesterPresent and reads DTCs via `0x19 02 0C`
/// from every responding module. Always restores functional OBD header `ATSH7DF` before returning.
pub fn scan_all_modules(
    transport: &mut dyn Transport,
    targets: &[ModuleTarget],
) -> Vec<ModuleScanResult> {
    let tp_cmd = format_frame_hex(&encode_tester_present(false));
    let dtc_cmd = format_frame_hex(&encode_read_dtc_by_status_mask(0x0C));
    let mut results = Vec::with_capacity(targets.len());

    for target in targets {
        let header_cmd = format!("ATSH{:03X}", target.tx_header);
        if transport.send_command(&header_cmd).is_err() {
            results.push(ModuleScanResult {
                tx_header: target.tx_header,
                rx_header: target.rx_header,
                short_name: target.short_name.to_string(),
                name: target.name.to_string(),
                responding: false,
                dtcs: Vec::new(),
            });
            continue;
        }

        let responding = send_and_extract(transport, &tp_cmd)
            .and_then(|payload| decode_tester_present_response(&payload).ok())
            .is_some();

        let dtcs = if responding {
            send_and_extract(transport, &dtc_cmd)
                .and_then(|payload| decode_read_dtc_by_status_mask_response(&payload).ok())
                .map(|records| {
                    records
                        .into_iter()
                        .map(|r| ModuleDtcEntry {
                            code: r.code,
                            status_mask: r.status_mask,
                            active: (r.status_mask & 0x08) != 0,
                            pending: (r.status_mask & 0x04) != 0,
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        results.push(ModuleScanResult {
            tx_header: target.tx_header,
            rx_header: target.rx_header,
            short_name: target.short_name.to_string(),
            name: target.name.to_string(),
            responding,
            dtcs,
        });
    }

    // Always restore default functional OBD-II broadcast header.
    let _ = transport.send_command("ATSH7DF");
    results
}
