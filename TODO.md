# OpenOBD Full App TODO Roadmap

This roadmap tracks everything needed to take OpenOBD from the clean-room scaffold to a fast, field-tested production Android app.

## Phase 0: Workspace, CI & Android-Rust FFI Toolchain
- [x] Create Rust workspace with 7 clean crates (`obd-protocol`, `obd-elm327`, `obd-catalog`, `obd-search`, `obd-engine`, `obd-sim`, `obd-ffi`)
- [x] Scaffold modern Kotlin + Material 3 Jetpack Compose Android app (`compileSdk 36`, `minSdk 26`, `ndk 27.1.12297006`)
- [x] Add architecture docs and Windows PowerShell build scripts
- [x] Run `scripts/setup-android-rust.ps1` to install Android Rust targets and `cargo-ndk`
- [x] Enable `uniffi` crate in `core/obd-ffi/Cargo.toml` and generate Kotlin bindings automatically during build
- [x] Generate Gradle wrapper (`gradlew` / `gradlew.bat`) in `android/`
- [x] Add GitHub Actions CI workflow: `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, and Android debug build
- [x] Add `cargo-deny` / license audit config for clean MIT/Apache-2.0 dependency hygiene (`deny.toml`)

## Phase 1: Rust OBD-II Protocol & ELM327/STN Core
- [x] Hex parser and response normalizer (strips whitespace, prompts, `SEARCHING...`, basic CAN headers)
- [x] Mode `01` core PID decoders (Load, Coolant, STFT/LTFT B1, MAP, RPM, Speed, Timing, IAT, MAF, Throttle, Fuel Level, Baro, Module Voltage)
- [x] Mode `03`/`07`/`0A` SAE J2012 DTC decoding (`P`/`C`/`B`/`U` families, skips `0x0000` padding)
- [x] Mode `09` PID `02` VIN ASCII decoding
- [x] Unit conversion helpers (Metric <-> Imperial)
- [x] ELM327 AT command constants, init sequence, error classification, and Mode `01` batch builder
- [x] Full ISO-TP (ISO 15765-2) multi-frame reassembly with sequence-number checking (FF/CF frames; FC flow-control still planned for hardware writes)
- [x] Supported-PID bitmask parsing (`0x00`, `0x20`, `0x40`, `0x60`, `0x80`, `0xA0`, `0xC0`) so the scheduler only requests supported PIDs
- [x] Mode `02` freeze-frame snapshot decoding linked to triggering DTC
- [x] Mode `06` on-board monitoring test results (misfire counters, O2/catalyst margin — wired end-to-end via FFI & Diagnose UI)
- [x] Mode `01` PID `01` readiness monitor status & MIL lamp bitmask
- [x] Mode `09` calibration ID (`04`), ECU name (`0A`), and CVN (`06`) decoders
- [x] Clone ELM327 quirk handling (single-PID fallback when a dongle rejects batching; adaptive timing `ATST`/`ATAT` and missing `ATS0` still planned)
- [x] STN11xx / OBDLink fast-path optimization (`STPX`, higher baud rates, extended timeouts)
- [x] KWP2000 / ISO 9141-2 header and frame handling for older pre-2008 vehicles

## Phase 2: Knowledge Catalog & Universal Smart Finder
- [x] Initial curated catalog: 14 core PIDs, 15 high-frequency DTCs, 7 symptoms, 4 guided checks
- [x] Sub-millisecond pre-indexed `SmartFinder` with exact code map, prefix, alias, substring, token, and typo-tolerant fuzzy scoring
- [x] Expand Mode `01` PID catalog to full SAE J1979 set (104 PIDs including O2 sensors, wideband lambda/current, EGR, EVAP, fuel rail pressure, DPF, EGT, catalyst temps, torque, oil temp, odometer, hybrid/EV SoC)
- [x] Expand DTC database to 3,000+ SAE J2012 generic codes stored in a compact binary or static table for instant startup (3,696 generic SAE J2012 codes covered via `dtc_generic::lookup_sae_j2012_generic` + curated & authentic title tables)
- [x] Add manufacturer-specific DTC overlays (optional packs loaded per VIN WMI) (`oem_dtcs.rs` — 10 OEM groups, 30 overlays wired in `obd-ffi`)
- [x] Expand symptom-to-sensor/DTC graph to 30+ common real-world symptoms (32 symptoms)
- [x] Expand guided checks (Quick Health, Battery & Charging, Cooling & Overheating, Used Car Pre-Purchase, Fuel Trim & Vacuum Leak, Catalyst & O2 Efficiency, Emissions & Smog Readiness, Turbo Boost & Airflow)
- [x] Add recent searches, pinned shortcuts, and contextual suggestions based on active DTCs
- [x] Add localization pipeline (English, French, Spanish, German) for plain-language explanations (`i18n.rs` + `FfiLocale` / `set_locale`)

## Phase 3: Adaptive Polling Engine, Ring Buffers & Virtual ECU Simulator
- [x] `Transport` trait abstraction decoupled from OS I/O
- [x] `AdaptiveScheduler` with `Fast` (50 ms), `Medium` (250 ms), `Slow` (2000 ms), `OnDemand` tiers and staleness-first batching
- [x] Fixed-capacity `TelemetryRingBuffer` with O(1) push and single-pass min/max/avg stats
- [x] `VirtualEcuTransport` simulating AT init, evolving Mode `01` telemetry, Mode `03`/`04` DTCs, and Mode `0902` VIN
- [x] Add per-PID EMA smoothing and rate-of-change / spike detection alerts (`SignalFilter` in `obd-engine`)
- [x] Add adaptive backoff & auto-reconnect state machine for flaky Bluetooth/Wi-Fi adapters (`ReconnectStateMachine` in `obd-engine` + live backoff recovery in `ObdCoreBridge`)
- [x] Add scenario presets to `obd-sim` (Healthy Cruise, Overheating, Cylinder 1 Misfire, Weak Alternator, Lean Fuel Trim)
- [x] Add replay transport reading recorded CSV/JSON sessions through the live engine (`ReplayTransport::from_csv` in `obd-engine`)
- [x] Add downsampling (LTTB algorithm) in `obd-engine` for rendering multi-hour charts smoothly (`downsample_lttb`)

## Phase 4: Android Transports & 1-Tap Auto-Connect
- [x] `ObdTransport` interface and stubs for BT Classic, BLE, USB Serial, and Wi-Fi TCP
- [x] Android 12+ Bluetooth runtime permissions declared in `AndroidManifest.xml`
- [x] Implement `BluetoothClassicTransport` with RFCOMM UUID discovery and clone-adapter insecure socket fallback
- [x] Implement `BleTransport` with Nordic UART / standard ELM327 BLE service & characteristic auto-detection + MTU negotiation
- [x] Implement `UsbSerialTransport` using `usb-serial-for-android` (FTDI, CH340, CP210x, PL2303) with auto baud detection
- [x] Implement `WifiTcpTransport` with low-latency socket options (`TCP_NODELAY`), connect timeout, and keepalive
- [x] Implement foreground service (`ObdSessionService`) for uninterrupted background logging with persistent notification
- [x] Implement 1-tap auto-connect remembering last successful adapter and matching VIN profile
- [x] Handle Bluetooth/USB permission prompts cleanly inside the connection sheet with clear troubleshooting hints

## Phase 5: Simplified Jetpack Compose UI & UX Flows
- [x] High-contrast automotive Day/Night Material 3 theme
- [x] 4-tab navigation shell (`Home`, `Live`, `Diagnose`, `Sessions`) + global Smart Finder overlay
- [x] Screen scaffolds for Home Health Card, Smart Finder, Live Dashboard, Diagnose, and Sessions
- [x] Wire `ObdCoreBridge` to live UniFFI bindings from `core/obd-ffi`
- [x] Add real Compose `Canvas` live line charts / sparklines backed by `TelemetryRingBuffer`
- [x] Add circular/linear high-contrast gauges with customizable alert thresholds
- [x] Complete windshield HUD Mirror mode (horizontal flip, landscape lock, keep-screen-on, brightness boost)
- [x] Complete guided check interactive step-by-step runner with live pass/warn/fail thresholds
- [x] Complete DTC Freeze Frame detail sheet and side-by-side live sensor viewer
- [x] Complete Safe Clear Codes confirmation flow (warns about readiness monitors & clearing evidence before inspection)
- [x] Add Vehicle Garage editor (auto-filled from VIN, custom nickname, last-used adapter; fuel type/odometer/unit overrides still planned)
- [x] Add tablet / Android Auto / landscape split-pane responsive layouts (`NavigationRail` + 2-column Live grid)

## Phase 6: Logging, Telemetry Export & Extensions
- [x] Persist sessions, snapshots, and DTC history locally (zero-dependency SQLite `SessionDatabase` on Android)
- [x] Export recorded trips to CSV & JSON via Android Storage Access Framework (active and saved SQLite sessions)
- [x] Shareable Vehicle Health Report summary (plain-text share sheet; PDF export still planned)
- [x] Optional Home Assistant / MQTT / webhook telemetry publisher (`TelemetryWebhookPublisher` JSON POST with optional Bearer token)
- [x] Optional GPS speed/altitude/route correlation with explicit opt-in permission (`GpsTelemetryTracker`)

## Phase 7: Performance Benchmarks, Field Testing & Release Hardening
- [x] Add Criterion benchmarks in Rust for frame parsing, batch decoding, ring buffer throughput, and `SmartFinder` latency (< 1 ms target)
- [x] Profile Android Compose recompositions (Macrobenchmark / Layout Inspector) to hold steady 60/120fps charts (`key = { it.pid }`, reused `remember { Path() }` with `.rewind()`, profiling procedure in `RELEASE_CHECKLIST.md`)
- [x] Field test matrix across physical adapters (automated matrix test `adapter_field_matrix_covers_all_five_hardware_classes` + sign-off table in `RELEASE_CHECKLIST.md`)
- [x] Field test matrix across vehicle protocols (automated matrix test `vehicle_protocol_matrix_covers_can11_can29_iso9141_and_kwp2000` + sign-off table in `RELEASE_CHECKLIST.md`)
- [x] Add ProGuard/R8 release rules, signing setup, crash-free offline diagnostics, and F-Droid / Play Store release checklist (`RELEASE_CHECKLIST.md`)

## Phase 8: Tuning Companion & Performance Telemetry (Standard OBD-II / ELM327)
- [x] **Step 8.1 — Tuning & Performance Engine (`obd-engine` + `obd-ffi`)**:
  - Add `PerformanceTracker` in `core/obd-engine` for acceleration timers (`0–60 km/h`, `0–100 km/h`, `100–200 km/h`, `0–60 mph`, `60–130 mph`, `1/8 mile`, `1/4 mile` ET & trap speed) with automatic launch and rolling-start detection
  - Add `VirtualDyno` estimator in `core/obd-engine` computing smoothed WHP & torque curves (Nm / lb-ft) from speed/RPM + vehicle weight, aero, and drivetrain loss, with WOT pull detection
  - Add `TunerLogProfile` presets (Turbo Stage 1/2 Pull, NA Timing & Fueling, Knock & Fuel Trim Health) configuring `AdaptiveScheduler` for max sample rate on tuning-critical PIDs
  - Expose new types/APIs via `core/obd-ffi` with full Rust unit tests
- [x] **Step 8.2 — Tuner CSV Export, Pre/Post-Tune Health Check & WOT Simulator**:
  - Add Datazap / MegaLogViewer-compatible wide-table CSV exporter with synchronized timestamp rows and tuner-standard headers
  - Add `Pre-Tune & Post-Tune Health Check` guided flow in `core/obd-catalog` (checks zero misfire/fuel DTCs, STFT/LTFT within `±8%`, battery voltage, coolant operating temp, IAT/boost sanity)
  - Add `WotPull` / `Stage1Boost` scenario preset in `core/obd-sim` for offline testing without a vehicle
- [x] **Step 8.3 — Android Performance & Tuning Companion UI**:
  - Add a Performance & Tuning screen with live acceleration timer card and best-run history
  - Add Virtual Dyno pull recorder with Compose `Canvas` HP/Torque curve chart and vehicle weight/aero settings in `GarageRepository`
  - Add 1-tap Tuner Log mode (high-rate Boost / AFR / Timing / Fuel Trim strip + direct Datazap CSV export)

## Phase 9: UDS (ISO 14229) Diagnostics, ECU Info & Safe Coding/Adaptations
- [x] **Step 9.1 — Bidirectional ISO-TP (ISO 15765-2) Framing (`obd-protocol`)**:
  - Implement ISO-TP TX segmentation (SF, FF, CF) and Flow Control (`FC`) handling (`CTS`, `WAIT`, `OVFLW`, block size, `STmin`) for reliable multi-frame requests
- [x] **Step 9.2 — UDS (ISO 14229) Core Protocol & Simulator (`obd-protocol` + `obd-sim`)**:
  - Implement UDS request/response codecs and Negative Response Code (`0x7F` NRC) decoder for `0x10` DiagnosticSessionControl, `0x11` ECUReset, `0x19` ReadDTCInformation, `0x22` ReadDataByIdentifier, `0x27` SecurityAccess, `0x2E` WriteDataByIdentifier, `0x31` RoutineControl, and `0x3E` TesterPresent
  - Add mock UDS ECU responder in `core/obd-sim` for end-to-end automated testing
- [x] **Step 9.3 — Extended ECU Identification & Safe Service/Adaptation Flows (Android + FFI)**:
  - Read extended ECU identity via UDS `0x22` (HW/SW part numbers, Calibration ID, Bootloader ID, Flash Counter) and display in an ECU Info card
  - Add guarded service & adaptation routines (battery >= 12.2 V + ignition-on/engine-off checks): throttle body adaptation, service interval reset, BMS battery registration, and safe DID coding toggles

## Phase 10: ECU Flasher Architecture & Safety Guardrails (Platform-Specific Stage 1 / Stage 2)
- [x] **Step 10.1 — Hardware Qualification & Pre-Flash Safety Interlocks**:
  - Add adapter qualification in `obd-elm327` / Android transports: block flashing on cheap/clone ELM327 BT dongles; require verified wired/high-buffer hardware (OBDLink EX / STN21xx / USB J2534 / DoIP-ENET)
  - Add `FlashPreflightCheck` interlocks enforcing battery voltage >= 12.5 V, RPM == 0, speed == 0, link stability test, and explicit user acknowledgment
- [x] **Step 10.2 — UDS Flash Transfer State Machine & Backup Engine (`obd-protocol` + `obd-engine`)**:
  - Implement `0x34` RequestDownload, `0x35` RequestUpload (mandatory full stock ROM backup), `0x36` TransferData (block sequence & retry), and `0x37` RequestTransferExit
  - Define pluggable `EcuTargetProfile` trait (memory map, sector erase routines, checksum verification/correction, seed-key plugin interface)
- [x] **Step 10.3 — First Supported Open-Source ECU Target & Flash UI (Opt-In)**:
  - Add support for one well-documented open-source ECU family (user-supplied verified `.bin` files only; no blind auto-generated maps)
  - Build guarded ECU Flash UI with mandatory stock backup, step-by-step progress, interrupted-transfer recovery mode, and flash audit logging

## Phase 11: OEM Coverage, Daily-Driver Features & Link Throughput
- [x] **Step 11.1 — OEM Mode 22 PID Packs & Full-Module Scan (`obd-catalog` + `obd-engine` + Android)**:
  - Add JSON-defined manufacturer-specific UDS `0x22` DID packs (VAG, BMW, Toyota, GM first): oil temp, DPF soot load, transmission temp, etc., auto-selected via existing VIN WMI → OEM mapping
  - Implement "Scan All Modules": probe common CAN IDs with `0x3E` TesterPresent, then `0x19` ReadDTCInformation per responding ECU; show a whole-vehicle fault report grouped by module
  - Add mock multi-ECU responders in `obd-sim` and tests for pack parsing and module discovery
- [x] **Step 11.2 — Trip Computer & Fuel Economy (`obd-engine` + Android)**:
  - Compute instantaneous/average fuel consumption from MAF (fallback: MAP/IAT speed-density) with fuel-type aware constants
  - Track per-trip distance, duration, fuel used, and cost (user fuel price) and persist trip history per vehicle in `GarageRepository`
  - Add Trip card on the dashboard and a trip history screen with CSV export
- [x] **Step 11.3 — Adaptive Polling & Link Trimming (`obd-elm327` + `obd-engine`)**:
  - Apply connect-time trims (`ATE0`, `ATS0`, `ATH0`, `ATCAF1`) and tune `ATST`/adaptive timing from measured adapter latency
  - Detect STN chips and use `STPX`/STN-specific fast paths when available
  - Auto-adjust Fast/Medium/Slow tier intervals and multi-PID batch size from rolling per-adapter response-time stats; add throughput benchmarks per transport

## Phase 12: Android Head-Unit (Autoradio) & Customizable Car Dashboard
- [ ] **Step 12.1 — Device Form-Factor Detection & Display Preferences (`android`)**:
  - Add `DeviceFormFactor` detector (`Phone`, `TabletOrHeadUnit`, `CarMode`) combining `UiModeManager.UI_MODE_TYPE_CAR`, `smallestScreenWidthDp >= 600`, and landscape head-unit geometry (`screenWidthDp >= 720 && screenHeightDp >= 400`)
  - Add persistent `CarDashboardPreferences` (`DisplayMode`: `AUTO` / `PHONE` / `CAR_DASHBOARD`, `ThemeOverride`: `AUTO` / `DARK` / `LIGHT`, `keepScreenOnInCarMode`, `autoReconnectOnLaunch`)
  - Wire display mode, theme override, and screen-awake behavior into `MainActivity`, `OpenObdTheme`, and `AppNavHost` with a quick mode toggle so portrait phones keep the standard Home flow while autoradios and mounted phones can use Car Dashboard mode
- [ ] **Step 12.2 — Widescreen Car Dashboard Home Layout (`android`)**:
  - Build a zero-scroll `CarDashboardHomeScreen` tailored for landscape Android head units and tablets (and responsive to split-screen)
  - Add compact top status bar (connection pill + 1-tap reconnect, VIN/vehicle badge, glowing MIL/DTC fault chip, quick mode/edit/finder buttons)
  - Render dual Canvas radial/arc Hero Gauges (default: Speed + RPM with warning zones and tabular numerals) alongside a customizable 4–6 slot widget grid with driver-sized (`>= 56 dp`) touch targets
- [ ] **Step 12.3 — Customizable Dashboard Widgets, Presets & Persistence (`android`)**:
  - Support per-slot widget customization via an "Edit Dashboard" sheet / long-press: pick any live PID sensor or utility widget (`Trip & Fuel`, `Vehicle Health / MIL`, `Quick Actions`) and widget style (`Arc Gauge`, `Digital + Bar`, `Mini Sparkline`)
  - Add 1-tap dashboard presets (*Daily Driver*, *Sport / Performance*, *Health & Temps*, *Minimal Split-Screen*) and persist layouts in `SharedPreferences` (with optional per-VIN layout profiles)
- [ ] **Step 12.4 — Head-Unit Auto-Reconnect, Safety Guardrails & Polish (`android`)**:
  - Implement opt-in auto-reconnect to the last known adapter on app launch/resume with graceful backoff after head-unit sleep/ACC wake
  - Add driver-friendly guardrails (warn or hide text-heavy/destructive actions like ECU Flash or Clear Codes when speed > 0) and verify safe-area insets across 16:9, ultra-wide (`1920×720`), and split-screen layouts
