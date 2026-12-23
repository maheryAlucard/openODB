# Installs Rust Android cross-compilation targets and cargo-ndk.
$ErrorActionPreference = "Stop"

Write-Host "Installing Android Rust targets..." -ForegroundColor Cyan
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (-not (Get-Command cargo-ndk -ErrorAction SilentlyContinue)) {
    Write-Host "Installing cargo-ndk..." -ForegroundColor Cyan
    cargo install cargo-ndk
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
    Write-Host "cargo-ndk is already installed." -ForegroundColor Green
}

Write-Host "Android Rust toolchain is ready." -ForegroundColor Green
