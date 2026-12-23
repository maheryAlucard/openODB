# OpenOBD

A high-performance, clean-room **OBD-II diagnostics & live telemetry app** designed around a **Rust core + Kotlin/Jetpack Compose Android UI**.

Inspired by the problem space of [fr3ts0n/AndrOBD](https://github.com/fr3ts0n/AndrOBD), OpenOBD starts fresh with a modern architecture focused on two goals:
1. **Performance**: zero-GC parsing, CAN multi-PID batching, priority-tiered adaptive polling, fixed-capacity ring buffers, and sub-millisecond search.
2. **Simplicity & Findability**: a 4-tab layout with a global **Universal Smart Finder** that understands PID codes (`010C`), short names (`RPM`), plain language (`coolant temp`), fault codes (`P0301`), symptoms (`overheating`), and guided checks (`battery check`).

## Why Rust Core + Kotlin/Compose instead of forking AndrOBD (Java)?

| Criteria | Fork AndrOBD (Java) | OpenOBD (Rust Core + Kotlin/Compose) |
|---|---|---|
| **Runtime Performance** | JVM GC pauses during fast telemetry polling & charting | Zero-GC protocol parsing, pre-allocated ring buffers, native speed |
| **Polling Throughput** | Sequential command-response model in legacy Java | CAN multi-PID batching (`010C0D05...`) + adaptive priority scheduler |
| **Search & Findability** | Multi-level settings dialogs and flat PID lists | In-memory fuzzy + alias + symptom + DTC graph in Rust (`obd-search`) |
| **Legacy Debt** | 15-year-old Java/Swing/View codebase (278 grandfathered lint issues, 187 Errors) | Clean, modular crates and Material 3 Jetpack Compose UI |
| **Licensing** | GPL-3.0 copyleft across derivatives | Clean-room implementation against public SAE J1979 / ISO 15031-5 / SAE J2012 / ELM327 specs |
| **Platform Reuse** | Tightly coupled to Android/AWT | Same Rust core compiles for Android (UniFFI), Desktop, iOS, and CLI |

## Directory Layout

```text
G:\Project\openobd\
├── Cargo.toml                  # Rust workspace root (7 crates)
├── rust-toolchain.toml         # Pinned stable Rust channel
├── README.md                   # Overview & quickstart
├── ARCHITECTURE.md             # Technical design & UX flow
├── TODO.md                     # Full app roadmap (Phases 0–7)
├── scripts/
│   ├── setup-android-rust.ps1  # Install Android Rust targets + cargo-ndk
│   └── build-android-core.ps1  # Cross-compile obd-ffi into jniLibs
├── core/
│   ├── obd-protocol/           # Frame normalizer, PID/DTC/VIN decoders, unit conversions
│   ├── obd-elm327/             # ELM327 AT command builder, batching & state machine
│   ├── obd-catalog/            # Curated SAE PIDs, J2012 DTCs, symptoms & guided checks
│   ├── obd-search/             # Sub-millisecond Universal Smart Finder (exact/alias/fuzzy)
│   ├── obd-engine/             # Transport trait, adaptive priority scheduler, ring buffer
│   ├── obd-sim/                # Built-in Virtual ECU simulator for offline dev & testing
│   └── obd-ffi/                # High-level cdylib/rlib facade (ready for UniFFI bindings)
└── android/                    # Modern Kotlin + Material 3 Jetpack Compose app
    ├── settings.gradle.kts
    ├── build.gradle.kts
    ├── gradle/libs.versions.toml
    └── app/                    # compileSdk 36, minSdk 26, NDK 27.1.12297006
```

## Verified Local Toolchain

- Rust: `rustc 1.98.1`, `cargo`, `rustup`
- Java: JDK 21 (`JAVA_HOME`)
- Android SDK: `C:\Android` (`platforms/android-36`, `build-tools/36.0.0`, `ndk/27.1.12297006`)

## Quick Start

### 1. Test the Rust Core Workspace (Windows)

```powershell
Set-Location G:\Project\openobd
cargo test --workspace
```

All 7 crates currently use **zero external dependencies (`std` only)** so tests compile and run in seconds offline.

### 2. Prepare Android Cross-Compilation (One-Time)

```powershell
.\scripts\setup-android-rust.ps1
```

### 3. Build Native Android Libraries (`obd-ffi`)

```powershell
.\scripts\build-android-core.ps1
```

### 4. Open & Run the Android App

Open `G:\Project\openobd\android` in Android Studio (or run `./gradlew assembleDebug` once a Gradle wrapper is generated). The UI includes a simulated bridge (`ObdCoreBridge`) so every screen can be previewed immediately while UniFFI codegen is wired up in Phase 0.
