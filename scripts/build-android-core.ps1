# Generates UniFFI Kotlin bindings and cross-compiles core/obd-ffi for Android ABIs.
param(
    [string]$NdkVersion = "27.1.12297006",
    [switch]$Debug
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$OutDir = Join-Path $RepoRoot "android\app\src\main\jniLibs"
$BindingsOutDir = Join-Path $RepoRoot "android\app\src\main\java"
$AndroidHome = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "C:\Android" }
$env:ANDROID_NDK_HOME = Join-Path $AndroidHome "ndk\$NdkVersion"

if (-not (Test-Path $env:ANDROID_NDK_HOME)) {
    throw "Android NDK not found at $env:ANDROID_NDK_HOME. Install NDK $NdkVersion or pass -NdkVersion."
}

if (-not (Get-Command cargo-ndk -ErrorAction SilentlyContinue)) {
    throw "cargo-ndk not found. Run .\scripts\setup-android-rust.ps1 first."
}

Push-Location $RepoRoot
try {
    Write-Host "Building host obd-ffi library for UniFFI binding generation..." -ForegroundColor Cyan
    cargo build -p obd-ffi
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $HostLib = Join-Path $RepoRoot "target\debug\obd_ffi.dll"
    if (-not (Test-Path $HostLib)) {
        throw "Expected host library not found at $HostLib"
    }

    Write-Host "Generating Kotlin UniFFI bindings into $BindingsOutDir..." -ForegroundColor Cyan
    cargo run -p obd-ffi --features bindgen --bin uniffi-bindgen -- generate --library $HostLib --language kotlin --out-dir $BindingsOutDir
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $BuildArgs = @(
        "ndk",
        "-t", "arm64-v8a",
        "-t", "armeabi-v7a",
        "-t", "x86_64",
        "-o", $OutDir,
        "build",
        "-p", "obd-ffi"
    )
    if (-not $Debug) {
        $BuildArgs += "--release"
    }

    Write-Host "Building obd-ffi for Android using NDK at $env:ANDROID_NDK_HOME..." -ForegroundColor Cyan
    & cargo @BuildArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

Write-Host "Kotlin bindings written to $BindingsOutDir\uniffi\obd_ffi" -ForegroundColor Green
Write-Host "Native libraries written to $OutDir" -ForegroundColor Green
