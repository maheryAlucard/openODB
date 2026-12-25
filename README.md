<div align="center">
  <img src="assets/logo.png" width="128" height="128" alt="OpenOBD Logo" />
  <h1>OpenOBD</h1>
  <p><strong>A fast, modern OBD-II diagnostics, live telemetry, tuning companion, and car dashboard app built with a Rust core and Kotlin / Jetpack Compose UI.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/core-Rust-orange?style=flat-square&logo=rust" alt="Rust Core" />
    <img src="https://img.shields.io/badge/android-Kotlin%20%2B%20Compose-7F52FF?style=flat-square&logo=kotlin" alt="Kotlin and Jetpack Compose" />
    <img src="https://img.shields.io/badge/native%20arm64--v8a-1.2%20MB-4FC3F7?style=flat-square" alt="1.2 MB native arm64-v8a library" />
    <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-81C784?style=flat-square" alt="MIT or Apache-2.0 License" />
    <img src="https://img.shields.io/badge/Android-8.0%2B%20(API%2026)-3DDC84?style=flat-square&logo=android" alt="Android 8.0+" />
  </p>

  <p>
    <a href="#screenshots">Screenshots</a> ·
    <a href="#features">Features</a> ·
    <a href="#why-rust-core--kotlincompose">Why Rust?</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#quick-start">Quick Start</a> ·
    <a href="TODO.md">Roadmap</a>
  </p>
</div>

---

OpenOBD reimagines open-source vehicle diagnostics (inspired by [fr3ts0n/AndrOBD](https://github.com/fr3ts0n/AndrOBD)) around two goals:

1. **Performance** — Zero-GC protocol parsing in Rust, CAN multi-PID batching, adaptive priority scheduling, O(1) ring buffers, and a **~1.2 MB** stripped native `arm64-v8a` library.
2. **Simplicity & Findability** — A clean 4-tab Material 3 interface (plus a widescreen **Car Dashboard** mode for Android head units) anchored by a global **Universal Smart Finder** that understands PID codes (`010C`), short names (`RPM`), fault codes (`P0301`), plain-language symptoms (`overheating`, `stalling`, `gas smell`), and guided diagnostic checks.

## Screenshots

<div align="center">
  <table>
    <tr>
      <td align="center">
        <img src="assets/screenshots/home.png" width="210" alt="OpenOBD Home Screen" /><br />
        <sub><strong>Home &amp; Health</strong></sub>
      </td>
      <td align="center">
        <img src="assets/screenshots/live.png" width="210" alt="OpenOBD Live Telemetry Screen" /><br />
        <sub><strong>Live Telemetry</strong></sub>
      </td>
      <td align="center">
        <img src="assets/screenshots/diagnose.png" width="210" alt="OpenOBD Diagnose Screen" /><br />
        <sub><strong>Diagnose &amp; DTCs</strong></sub>
      </td>
      <td align="center">
        <img src="assets/screenshots/tuning.png" width="210" alt="OpenOBD Performance and Tuning Screen" /><br />
        <sub><strong>Performance &amp; Tuning</strong></sub>
      </td>
    </tr>
  </table>
</div>

## Features

### Performance-First Rust Core
- **Zero-GC Frame, ISO-TP, KWP2000 & UDS Parsing** (`obd-protocol`) — Bidirectional ISO-TP (ISO 15765-2 TX/RX with Flow Control), **104 Mode `01` SAE J1979 PIDs**, Mode `02` freeze frames, Mode `03`/`07`/`0A` SAE J2012 DTCs, Mode `06` on-board monitoring tests, Mode `01` PID `01` MIL/readiness decoding, supported-PID bitmask discovery, Mode `09` VIN / Calibration ID / CVN / ECU name, KWP2000 / ISO 9141-2 support, and **UDS (ISO 14229)** services (`0x10`, `0x11`, `0x19`, `0x22`, `0x27`, `0x2E`, `0x31`, `0x3E`, plus `0x34`–`0x37` flash transfer).
- **ELM327 / STN11xx State Machine & Hardware Qualification** (`obd-elm327`) — Connect-time link trimming (`ATE0`/`ATS0`/`ATH0`/`ATST`), STN11xx/OBDLink (`STPX`) fast path, CAN multi-PID batching with automatic single-PID fallback for clone adapters, and hardware qualification checks for flashing.
- **Knowledge Catalog & Smart Finder** (`obd-catalog`, `obd-search`) — **3,696 generic SAE J2012 DTCs**, **10 OEM DTC overlay groups**, **OEM Mode `0x22` PID packs** (VAG, BMW, Toyota, GM), **32 symptoms**, **8+ guided checks**, sub-millisecond exact/prefix/alias/fuzzy Smart Finder with recent & pinned shortcuts, and `EN`/`FR`/`ES`/`DE` localization.
- **Adaptive Scheduler, Signal Processing & Tuning Engine** (`obd-engine`) — `Fast`/`Medium`/`Slow`/`OnDemand` priority tiers with rolling latency tuning, O(1) ring buffers, EMA smoothing & spike alerts, LTTB chart downsampling, reconnect backoff, CSV/JSON replay transport, **Trip Computer & Fuel Economy**, **`PerformanceTracker`** (`0–60`, `0–100`, `100–200`, `1/8` & `1/4` mile), and **`VirtualDyno`** WHP/Torque estimator.
- **Built-in Virtual ECU Simulator** (`obd-sim`) — Test and demo offline with realistic scenarios (*Healthy Cruise*, *Cylinder 1 Misfire*, *Overheating*, *Weak Alternator*, *Lean Fuel Trim*, *WOT Pull / Stage 1 Boost*) plus mock UDS and multi-ECU responders.

### Android UX, Head-Unit Mode & Hardware Support
- **All 4 Physical ELM327 Transports & Diagnostics** — `Wi-Fi TCP` (`TCP_NODELAY`), `Bluetooth Classic` (RFCOMM/SPP with insecure clone fallback), `BLE GATT` (`FFF0`, `FFE0`, Nordic UART auto-detection), and `USB OTG Serial` (`FTDI`, `CH340`, `CP210x`, `PL2303` with auto baud probing), paired with a dedicated Connection Diagnostics screen and 1-tap auto-reconnect.
- **Android Head-Unit (Autoradio) & Customizable Car Dashboard** — Automatic form-factor detection (`Phone`, `TabletOrHeadUnit`, `CarMode`), zero-scroll widescreen layout with dual `Canvas` hero gauges, customizable 4–6 slot widget grid (*Arc Gauge*, *Digital + Bar*, *Mini Sparkline*), 1-tap presets (*Daily Driver*, *Sport / Performance*, *Health & Temps*, *Minimal Split-Screen*), per-VIN layouts, keep-screen-on, and moving-vehicle safety guardrails.
- **Live Telemetry & HUD Mirror** — High-contrast Compose `Canvas` charts and gauges with customizable alert thresholds and a 1-tap mirrored windshield HUD mode.
- **Diagnose, OEM Mode 22 & Full-Module Scan** — Plain-English DTC explanations, Mode `02` Freeze Frame snapshot, Mode `06` on-board tests, **Scan All Modules** across CAN ECUs, interactive Guided Checks, and a guarded Safe Clear flow.
- **Tuning Companion, UDS Service & Opt-In ECU Flasher** — Acceleration timers, Virtual Dyno curves, 1-tap Tuner Log mode with Datazap / MegaLogViewer CSV export, guarded UDS service/adaptation routines, and an opt-in ECU Flasher with verified-adapter gating, battery/parked interlocks, and mandatory stock ROM backup.
- **Trip Computer, Logging & Integrations** — Fuel economy & trip cost tracking, SQLite session persistence, foreground logging service (`ObdSessionService`), CSV/JSON export via Storage Access Framework, shareable Vehicle Health Report, optional GPS correlation, and Home Assistant / MQTT / webhook telemetry publisher.

## Why Rust Core + Kotlin/Compose?

| Criteria | Legacy Java Fork | OpenOBD (Rust Core + Kotlin/Compose) |
|---|---|---|
| **Runtime Performance** | JVM GC pauses during fast polling & charting | Zero-GC Rust parsing, pre-allocated ring buffers, native speed |
| **Polling Throughput** | Sequential command-response loop | CAN multi-PID batching + staleness-first priority scheduler |
| **Findability** | Nested dialogs and flat PID tables | Global fuzzy + alias + symptom + DTC Smart Finder |
| **Native Footprint** | Coupled to legacy Android Views / Swing | **~1.2 MB** stripped `arm64-v8a` `.so` reusable across Android, iOS, Desktop, CLI |
| **Licensing** | GPL-3.0 copyleft | Clean-room `MIT OR Apache-2.0` against public SAE/ISO/ELM327 specs |

## Architecture

```text
openobd/
├── core/
│   ├── obd-protocol/     # ISO-TP TX/RX, PID/DTC/Mode 06/VIN, KWP2000 & UDS codecs
│   ├── obd-elm327/       # AT/STN commands, link trimming, CAN batching, clone fallback
│   ├── obd-catalog/      # 104 PIDs, 3,696 J2012 DTCs, OEM overlays/Mode 22, guided checks
│   ├── obd-search/       # Sub-millisecond Universal Smart Finder
│   ├── obd-engine/       # Scheduler, ring buffer, Trip Computer, Perf/Dyno, Flash FSM
│   ├── obd-sim/          # Virtual ECU, WOT pull, UDS & multi-ECU responders
│   └── obd-ffi/          # UniFFI facade & FfiTransport callback interface (cdylib/rlib)
├── android/              # Kotlin + Material 3 Jetpack Compose app (minSdk 26, compileSdk 36)
├── assets/               # Logo and phone screenshots
├── scripts/              # Windows PowerShell toolchain & cross-compile scripts
├── ARCHITECTURE.md       # Deep-dive technical design & UX flow
├── RELEASE_CHECKLIST.md  # Signing, profiling, field-test matrix & release steps
├── deny.toml             # cargo-deny license & dependency hygiene config
└── TODO.md               # Full roadmap & progress tracker
```

For full design details, see [ARCHITECTURE.md](ARCHITECTURE.md).

## Quick Start

### Prerequisites
- Rust stable toolchain (`rustc`, `cargo`, `rustup`)
- Java 17+ / JDK 21 & Android SDK (`platform 36`, `ndk 27.1.12297006`)
- `cargo-ndk` (installed via helper script below)

### 1. Run the Rust Core Checks & Tests

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### 2. Cross-Compile Native Core & Generate UniFFI Kotlin Bindings (Windows)

```powershell
.\scripts\setup-android-rust.ps1   # one-time setup
.\scripts\build-android-core.ps1     # builds stripped release .so libs + Kotlin bindings
```

### 3. Build & Install the Android App

```powershell
Set-Location android
.\gradlew.bat assembleDebug
adb install -r app\build\outputs\apk\debug\app-debug.apk
```

*No adapter handy? Tap **Try Demo ECU** on the Home screen to explore live charts, fault codes, freeze frames, guided checks, Performance & Tuning, and Smart Finder offline.*

## Contributing & Roadmap

Contributions are welcome! See [TODO.md](TODO.md) for the completed Phases 0–12 implementation log and [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) for real-vehicle & physical adapter field-testing sign-off, profiling procedures, additional ECU target profiles, and store release steps.

GitHub Actions CI (`.github/workflows/ci.yml`) automatically verifies `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`, UniFFI generation, and Android debug builds.

## License

Dual-licensed under either **MIT** or **Apache-2.0**, at your option.
