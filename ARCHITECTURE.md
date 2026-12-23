# OpenOBD Architecture

## 1. Layered System Overview

```text
┌─────────────────────────────────────────────────────────────────────────┐
│                    Android App (Kotlin / Jetpack Compose)               │
│  Home Health Card │ Smart Finder │ Live + Chart + HUD │ Diagnose │ Log  │
└────────────────────────────────────┬────────────────────────────────────┘
                                     │ UniFFI / Facade (core/obd-ffi)
┌────────────────────────────────────▼────────────────────────────────────┐
│                       OpenObdCore (Rust Orchestrator)                   │
│  ┌──────────────┐  ┌──────────────────┐  ┌──────────────────────────┐  │
│  │  obd-search  │  │    obd-engine    │  │       obd-elm327         │  │
│  │ Smart Finder │  │ Adaptive Sched.  │  │ AT State Machine         │  │
│  │ & Fuzzy Rank │  │ & Ring Buffers   │  │ & CAN Multi-PID Batching │  │
│  └──────┬───────┘  └────────┬─────────┘  └────────────┬─────────────┘  │
│         ▼                   ▼                         ▼                │
│  ┌──────────────┐  ┌────────────────────────────────────────────────┐  │
│  │ obd-catalog  │  │                  obd-protocol                  │  │
│  │ PIDs / DTCs  │  │ Frame Parser │ ISO-TP │ PID/DTC/VIN Decoders   │  │
│  │ Symptoms     │  │ Unit Conversions                               │  │
│  └──────────────┘  └────────────────────────────────────────────────┘  │
└────────────────────────────────────┬────────────────────────────────────┘
                                     │ Transport trait
            ┌────────────────────────┴────────────────────────┐
            ▼                                                 ▼
  VirtualEcuTransport                               Android Transports
    (core/obd-sim)                        (BT Classic | BLE | USB | Wi-Fi TCP)
```

## 2. Crate Dependency Graph

```text
obd-protocol   (leaf: frame parsing, PID/DTC/VIN decoding, unit math)
obd-catalog    (leaf: static metadata for PIDs, DTCs, symptoms, guided checks)
obd-elm327     -> obd-protocol (AT constants, batching, state machine)
obd-search     -> obd-catalog  (Smart Finder ranking & fuzzy matching)
obd-engine     -> obd-protocol (Transport trait, AdaptiveScheduler, TelemetryRingBuffer)
obd-sim        -> obd-engine, obd-protocol (Virtual ECU for tests & demo mode)
obd-ffi        -> obd-protocol, obd-elm327, obd-catalog, obd-search, obd-engine, obd-sim
```

No cyclic dependencies. Core crates stay `std`-only for fast builds, predictability, and trivial portability.

## 3. ELM327 State Machine & CAN Multi-PID Batching

1. **States**: `Disconnected` -> `Initializing` -> `Ready` <-> `Error`.
2. **Init Sequence**: `ATZ`, `ATE0` (echo off), `ATL0` (linefeeds off), `ATS0` (spaces off), `ATH0` (headers off), `ATSP0` (auto protocol).
3. **Response Normalization**: strips carriage returns, prompts (`>`), `SEARCHING...`, `BUS INIT`, and optional 11-bit CAN headers (`7E8`).
4. **Error Classification**: maps `NO DATA`, `UNABLE TO CONNECT`, `BUS ERROR`, `CAN ERROR`, `?`, timeouts, and malformed payloads to typed `ElmError` variants so the UI can give actionable feedback instead of hanging.
5. **CAN Batching**: `build_mode01_batch_command` groups up to 6 Mode `01` PIDs into a single request (e.g. `010C0D05`), multiplying effective sample rate on CAN vehicles while respecting ELM327 frame limits.

## 4. Adaptive Priority Scheduler & Ring Buffers

- **Priority Tiers**:
  - `Fast` (50 ms): RPM, Speed, Throttle, Boost/MAP (driving & charts)
  - `Medium` (250 ms): Fuel trims, MAF, Timing advance, Load
  - `Slow` (2000 ms): Coolant temp, IAT, Fuel level, Control module voltage
  - `OnDemand`: VIN, Mode 03/07/0A DTC scans, freeze frames
- **Staleness-First Ordering**: `AdaptiveScheduler::next_due_batch(now_ms, max_batch)` sorts due PIDs by priority rank first and elapsed staleness second, ensuring high-rate gauges never starve slow health sensors.
- **Fixed-Capacity Ring Buffers**: `TelemetryRingBuffer` allocates a single `Vec<Sample>` upfront, inserts in O(1), wraps without shifting memory, exposes chronological iteration for 60/120fps Canvas charts, and computes min/max/avg statistics in a single pass.

## 5. Universal Smart Finder Ranking (`obd-search`)

Every keystroke searches four entity kinds simultaneously:
- **PIDs** (live sensors)
- **DTCs** (diagnostic trouble codes)
- **Symptoms** (plain-language car problems linked to PIDs and DTCs)
- **Guided Checks** (step-by-step workflows such as Battery & Charging Check)

Ranking weights:
1. Exact code or ID match (`P0301`, `010C`, `RPM`): **1000**
2. Prefix match on code, short name, or title: **600**
3. Exact keyword/alias match (`overheating`, `temp`, `volts`): **450**
4. Substring match on title, plain name, or description: **300**
5. Token overlap + fuzzy edit-distance-1 / ordered subsequence match (`coolnt` -> Coolant Temp): **150–250**

Results carry `related_pids` so tapping a symptom or DTC can jump directly to monitoring the exact sensors that matter.

## 6. Simplified UX Flow (4 Tabs + Global Smart Finder)

Instead of AndrOBD's nested menus and dense tables:
1. **Home**: 1-tap Connect/Health Card (auto-connects last adapter or Virtual ECU), persistent Smart Finder bar, Guided Diagnostic Flow cards, and pinned favorite sensors.
2. **Live**: Clean sensor cards with status tinting, 1-tap inline Chart mode backed by ring buffers, and 1-tap Windshield HUD mirror toggle.
3. **Diagnose**: Active / Pending / Permanent DTC groups with plain-English explanations, likely causes, links to related live sensors, and a guarded **Clear Codes** flow (confirmation dialog explaining readiness monitor reset).
4. **Sessions**: Saved vehicles (auto-keyed by VIN), trip/session recordings, CSV/JSON/PDF export actions, and adapter/unit settings.
5. **Global Smart Finder**: Accessible from every screen via the top search bar, supporting filter chips (`All`, `Sensors`, `Faults`, `Symptoms`, `Checks`).

## 7. Android Transport Abstraction

The `ObdTransport` interface in Kotlin isolates platform I/O from the Rust protocol engine:
- `BluetoothClassicTransport` (RFCOMM/SPP for ELM327 v1.5/v2.1 dongles)
- `BleTransport` (GATT serial profiles for BLE 4.0/5.x adapters)
- `UsbSerialTransport` (USB Host API for FTDI/CH340/CP210x cables)
- `WifiTcpTransport` (TCP socket e.g. `192.168.0.10:35000`)

In Phase 0/4, `ObdCoreBridge` will bind directly to UniFFI-generated Kotlin classes compiled from `core/obd-ffi`.
