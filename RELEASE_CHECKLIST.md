# OpenOBD Release Checklist

Use this checklist before cutting a signed GitHub, F-Droid, or Google Play release.

## 1. Automated Verification
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] `cargo bench --workspace -- --quick` confirms `SmartFinder` < 1 ms per query
- [ ] `.\scripts\build-android-core.ps1` (release mode, stripped `.so` libs for `arm64-v8a`, `armeabi-v7a`, `x86_64`)
- [ ] `.\gradlew.bat assembleRelease` passes with R8 minification & resource shrinking enabled

## 2. Release Signing Environment Variables
OpenOBD never commits keystores or credentials. Configure signing via environment variables:

```powershell
$env:OPENOBD_KEYSTORE_PATH = "C:\keys\openobd-release.jks"
$env:OPENOBD_KEYSTORE_PASSWORD = "<password>"
$env:OPENOBD_KEY_ALIAS = "openobd"
$env:OPENOBD_KEY_PASSWORD = "<password>"
```

When `OPENOBD_KEYSTORE_PATH` is unset, `assembleRelease` produces an unsigned release APK suitable for F-Droid reproducible builds.

## 3. Store & Privacy Disclosures
- **Offline-first diagnostics:** All protocol decoding, DTC lookup, Smart Finder search, and SQLite session logging run strictly on-device with no cloud account or telemetry tracking.
- **Bluetooth (`BLUETOOTH_SCAN`):** Uses `neverForLocation` flag on Android 12+.
- **Location (`ACCESS_FINE_LOCATION`):** Strictly opt-in inside **Sessions → Telemetry Extensions → GPS Route Correlation**; never requested at startup.
- **Network (`INTERNET`):** Used only for local Wi-Fi ELM327 TCP adapters and optional user-configured Home Assistant / webhook publishing.

## 4. Physical Adapter Field-Test Matrix
| Adapter | Transport | Status | Notes |
| --- | --- | --- | --- |
| Genuine OBDLink MX+ / STN1170 | BT Classic / BLE | Pending | Verify `STI` / `STPX` fast-path |
| ELM327 v1.5 Clone | BT Classic | Pending | Verify insecure RFCOMM & single-PID fallback |
| BLE 4.0 OBD Dongle | BLE | Pending | Verify Nordic UART / standard UUID discovery & MTU |
| CH340 / FTDI USB Cable | USB OTG Serial | Pending | Verify auto-baud detection & permission prompt |
| Wi-Fi ELM327 (`192.168.0.10:35000`) | TCP | Pending | Verify `TCP_NODELAY` & reconnect backoff |

## 5. Vehicle Protocol Field-Test Matrix
| Protocol | Status | Notes |
| --- | --- | --- |
| ISO 15765-4 CAN 11-bit 500k | Pending | Standard post-2008 baseline |
| ISO 15765-4 CAN 29-bit | Pending | Verify `18DAF1xx` header stripping |
| ISO 9141-2 | Pending | Verify `486B<ecu>` header & checksum stripping |
| KWP2000 (ISO 14230-4) | Pending | Verify `8<len>F1<ecu>` header & checksum stripping |

## 6. Version Bump & Tagging
- [ ] Bump `versionCode` and `versionName` in `android/app/build.gradle.kts`
- [ ] Update `README.md` / `TODO.md` if needed
- [ ] Tag release (`git tag vX.Y.Z && git push origin vX.Y.Z`)
