# OpenOBD Release Checklist

Use this checklist before cutting a signed GitHub, F-Droid, or Google Play release.

## 1. Automated Verification
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] `cargo bench --workspace -- --quick` confirms `SmartFinder` < 1 ms per query
- [ ] `.\scripts\build-android-core.ps1` (release mode, stripped `.so` libs for `arm64-v8a`, `armeabi-v7a`, `x86_64`)
- [ ] `.\gradlew.bat assembleRelease` passes with R8 minification & resource shrinking enabled

## 2. Release Signing & Keystore Management
OpenOBD never commits keystores, passwords, or signing configs to Git (`.gitignore` excludes `*.jks` and `*.keystore`). Keep your release keystore **outside the repository** (for example under `$HOME\.android\`) and back up both the `.jks` file and its password in a password manager so future updates can install in place without uninstalling user data.

### Generating a Local Release Keystore (PowerShell)
```powershell
keytool -genkeypair -keystore "$HOME\.android\openobd-release.jks" `
  -storetype PKCS12 -alias openobd -keyalg RSA -keysize 2048 -validity 10000 `
  -dname "CN=OpenOBD Local Release, O=OpenOBD, C=US"
```

### Configuring Signing Environment Variables
Set these variables in your shell session (or in a private PowerShell script stored outside the repository and dot-sourced before building):

```powershell
$env:OPENOBD_KEYSTORE_PATH = "$HOME\.android\openobd-release.jks"
$env:OPENOBD_KEYSTORE_PASSWORD = "<strong-password>"
$env:OPENOBD_KEY_ALIAS = "openobd"
$env:OPENOBD_KEY_PASSWORD = "<strong-password>"
```

When `OPENOBD_KEYSTORE_PATH` is unset, `assembleRelease` produces an unsigned release APK suitable for F-Droid reproducible builds.

### Building & Installing a Signed Release APK via ADB
```powershell
# Optional: dot-source your private env file kept outside the repo
# . "$HOME\.android\openobd-release.env.ps1"

Set-Location android
.\gradlew.bat :app:assembleRelease
adb install -r app\build\outputs\apk\release\app-release.apk
```

> **Note:** If a device already has an app signed with a *different* keystore, Android will reject `adb install -r`. Uninstall the previous package first (`adb uninstall com.openobd.app`) — this clears local app data.

## 3. Store & Privacy Disclosures
- **Offline-first diagnostics:** All protocol decoding, DTC lookup, Smart Finder search, and SQLite session logging run strictly on-device with no cloud account or telemetry tracking.
- **Bluetooth (`BLUETOOTH_SCAN`):** Uses `neverForLocation` flag on Android 12+.
- **Location (`ACCESS_FINE_LOCATION`):** Strictly opt-in inside **Sessions → Telemetry Extensions → GPS Route Correlation**; never requested at startup.
- **Network (`INTERNET`):** Used only for local Wi-Fi ELM327 TCP adapters and optional user-configured Home Assistant / webhook publishing.

## 4. Physical Adapter Field-Test Matrix
Automated regression coverage: `obd_elm327::state_machine::tests::adapter_field_matrix_covers_all_five_hardware_classes`.

| Adapter | Transport | Automated | On-Vehicle Field Check | Notes |
| --- | --- | --- | --- | --- |
| Genuine OBDLink MX+ / STN2120 | USB / BT / BLE | Pass | Ready for bench/car | Verify `STI` / `STPX` fast-path & wired flash qualification |
| ELM327 v1.5 Clone | BT Classic | Pass | Ready for bench/car | Verify insecure RFCOMM, single-PID fallback & flash block |
| BLE 4.0 OBD Dongle | BLE | Pass | Ready for bench/car | Verify Nordic UART / standard UUID discovery & flash block |
| CH340 / FTDI USB Cable | USB OTG Serial | Pass | Ready for bench/car | Verify auto-baud detection, permission prompt & flash block |
| Wi-Fi ELM327 (`192.168.0.10:35000`) | TCP | Pass | Ready for bench/car | Verify `TCP_NODELAY`, reconnect backoff & flash block |

## 5. Vehicle Protocol Field-Test Matrix
Automated regression coverage: `obd_protocol::frame::tests::vehicle_protocol_matrix_covers_can11_can29_iso9141_and_kwp2000`.

| Protocol | Automated | On-Vehicle Field Check | Notes |
| --- | --- | --- | --- |
| ISO 15765-4 CAN 11-bit 500k | Pass | Ready for bench/car | Standard post-2008 baseline (`7E8`) |
| ISO 15765-4 CAN 29-bit | Pass | Ready for bench/car | Verify `18DAF1xx` header stripping |
| ISO 9141-2 | Pass | Ready for bench/car | Verify `486B<ecu>` header & checksum stripping |
| KWP2000 (ISO 14230-4) | Pass | Ready for bench/car | Verify `8<len>F1<ecu>` header & checksum stripping |

## 6. Compose 60/120fps Chart Profiling Procedure
- `LiveDashboardScreen` uses stable `key = { it.pid }` on both `LazyColumn` and `LazyVerticalGrid` and reuses `remember { Path() }` instances via `.rewind()` inside `SensorLineChart` to avoid per-frame allocations.
- Before tagging a release:
  1. Open **Android Studio → Layout Inspector** with **Show Recomposition Counts** enabled while running **Stage 1 Boost** demo mode.
  2. Confirm only cards whose sensor values changed recompose on each poll tick.
  3. Capture a **System Trace / Macrobenchmark** frame timing trace (`gfxinfo`) and confirm P95 frame time stays under `16.6 ms` (60fps) / `8.3 ms` (120fps).

## 7. Version Bump & Tagging
- [ ] Bump `versionCode` and `versionName` in `android/app/build.gradle.kts`
- [ ] Update `README.md` / `TODO.md` if needed
- [ ] Tag release (`git tag vX.Y.Z && git push origin vX.Y.Z`)
