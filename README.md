<div align="center">
  <img src="assets/logo.png" width="128" height="128" alt="OpenOBD Logo" />
  <h1>OpenOBD</h1>
  <p><strong>A fast, modern OBD-II diagnostics &amp; live telemetry app built with a Rust core and Kotlin / Jetpack Compose UI.</strong></p>

  <p>
    <img src="https://img.shields.io/badge/core-Rust-orange?style=flat-square&logo=rust" alt="Rust Core" />
    <img src="https://img.shields.io/badge/android-Kotlin%20%2B%20Compose-7F52FF?style=flat-square&logo=kotlin" alt="Kotlin and Jetpack Compose" />
    <img src="https://img.shields.io/badge/native%20arm64--v8a-623%20KB-4FC3F7?style=flat-square" alt="623 KB native arm64-v8a library" />
    <img src="https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-81C784?style=flat-square" alt="MIT or Apache-2.0 License" />
    <img src="https://img.shields.io/badge/Android-8.0%2B%20(API%2026)-3DDC84?style=flat-square&logo=android" alt="Android 8.0+" />
  </p>

  <p>
    <a href="#features">Features</a> ·
    <a href="#why-rust-core--kotlincompose">Why Rust?</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#quick-start">Quick Start</a> ·
    <a href="TODO.md">Roadmap</a>
  </p>
</div>

---

OpenOBD reimagines open-source vehicle diagnostics (inspired by [fr3ts0n/AndrOBD](https://github.com/fr3ts0n/AndrOBD)) around two goals:

1. **Performance** — Zero-GC protocol parsing in Rust, CAN multi-PID batching, adaptive priority scheduling, O(1) ring buffers, and a **623 KB** stripped native `arm64-v8a` library.
2. **Simplicity & Findability** — A clean 4-tab Material 3 interface anchored by a global **Universal Smart Finder** that understands PID codes (`010C`), short names (`RPM`), fault codes (`P0301`), plain-language symptoms (`overheating`, `stalling`, `gas smell`), and guided diagnostic checks.

## Features

### Performance-First Rust Core
- **Zero-GC Frame & Protocol Parsing** (`obd-protocol`) — Strict ISO-TP multi-frame sequence validation, Mode `01` PID decoders, Mode `02` freeze frames, Mode `03`/`07`/`0A` SAE J2012 DTCs, Mode `06` on-board monitoring tests, Mode `01` PID `01` MIL/readiness decoding, supported-PID bitmask discovery, and Mode `09` PID `02` VIN decoding.
- **ELM327 State Machine & Clone Fallback** (`obd-elm327`) — Batches up to 6 Mode `01` PIDs per CAN request and automatically falls back to single-PID polling when cheap clone adapters reject batched queries.
- **Adaptive Priority Scheduler & Ring Buffers** (`obd-engine`) — `Fast` (50 ms), `Medium` (250 ms), `Slow` (2000 ms), and `OnDemand` tiers feed fixed-capacity O(1) ring buffers for silky-smooth charts without starving health sensors.
- **Sub-Millisecond Smart Finder** (`obd-search`) — In-memory exact, prefix, alias, substring, token, and typo-tolerant fuzzy search across PIDs, DTCs, symptoms, and guided checks.
- **Built-in Virtual ECU Simulator** (`obd-sim`) — Test and demo offline with 5 realistic scenarios: *Cylinder 1 Misfire*, *Overheating*, *Weak Alternator*, *Lean Fuel Trim*, and *Healthy Cruise*.

### Simplified Android UX & Hardware Support
- **All 4 Physical ELM327 Transports** — `Wi-Fi TCP` (`TCP_NODELAY`), `Bluetooth Classic` (RFCOMM/SPP with insecure clone fallback), `BLE GATT` (`FFF0`, `FFE0`, Nordic UART auto-detection), and `USB OTG Serial` (`FTDI`, `CH340`, `CP210x`, `PL2303` with auto baud probing).
- **1-Tap Auto-Reconnect & Vehicle Garage** — Remembers your last adapter and saves discovered vehicles by VIN with custom nicknames.
- **Live Telemetry & HUD Mirror** — High-contrast Compose `Canvas` area line charts backed by Rust ring buffers, warning highlights, and a 1-tap mirrored windshield HUD mode with `keepScreenOn`.
- **Diagnose, Freeze Frame & Safe Clear** — Plain-English DTC explanations, likely causes, Mode `02` Freeze Frame snapshot card, links to related live sensors, and a guarded clear-codes dialog.
- **Interactive Guided Checks** — Step-by-step diagnostic checklists with live monitored sensor `OK`/`WARN` pills and active fault summaries.
- **Background Recording & Export** — Foreground logging service (`ObdSessionService`), CSV export via Android Storage Access Framework, and 1-tap shareable Vehicle Health Report.

## Why Rust Core + Kotlin/Compose?

| Criteria | Legacy Java Fork | OpenOBD (Rust Core + Kotlin/Compose) |
|---|---|---|
| **Runtime Performance** | JVM GC pauses during fast polling & charting | Zero-GC Rust parsing, pre-allocated ring buffers, native speed |
| **Polling Throughput** | Sequential command-response loop | CAN multi-PID batching + staleness-first priority scheduler |
| **Findability** | Nested dialogs and flat PID tables | Global fuzzy + alias + symptom + DTC Smart Finder |
| **Native Footprint** | Coupled to legacy Android Views / Swing | **623 KB** stripped `arm64-v8a` `.so` reusable across Android, iOS, Desktop, CLI |
| **Licensing** | GPL-3.0 copyleft | Clean-room `MIT OR Apache-2.0` against public SAE/ISO/ELM327 specs |

## Architecture

```text
openobd/
├── core/
│   ├── obd-protocol/     # Frame parser, ISO-TP sequence check, PID/DTC/Mode 06/VIN decoders
│   ├── obd-elm327/       # AT commands, CAN batching, clone-adapter fallback state machine
│   ├── obd-catalog/      # Curated SAE J1979 PIDs, J2012 DTCs, symptoms & guided checks
│   ├── obd-search/       # Sub-millisecond Universal Smart Finder
│   ├── obd-engine/       # Transport trait, adaptive scheduler, O(1) ring buffer
│   ├── obd-sim/          # Virtual ECU simulator (5 diagnostic scenarios)
│   └── obd-ffi/          # UniFFI facade & FfiTransport callback interface (cdylib/rlib)
├── android/              # Kotlin + Material 3 Jetpack Compose app (minSdk 26, compileSdk 36)
├── scripts/              # Windows PowerShell toolchain & cross-compile scripts
├── ARCHITECTURE.md       # Deep-dive technical design & UX flow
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

*No adapter handy? Tap **Try Demo ECU** on the Home screen to explore live charts, fault codes, freeze frames, guided checks, and Smart Finder offline.*

## Contributing & Roadmap

Contributions are welcome! Check [TODO.md](TODO.md) for planned features including full SAE J1979/J2012 catalog packs, KWP2000 / ISO 9141-2 support, localization, and real-vehicle field testing.

GitHub Actions CI (`.github/workflows/ci.yml`) automatically verifies `cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`, UniFFI generation, and Android debug builds.

## License

Dual-licensed under either **MIT** or **Apache-2.0**, at your option.
