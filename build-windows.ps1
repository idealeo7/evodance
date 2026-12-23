$ErrorActionPreference = 'Stop'

Write-Host 'Checking Rust toolchain...'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'Rust is not installed. Install rustup from https://rustup.rs/ and reopen PowerShell.'
}

rustup target add x86_64-pc-windows-msvc
cargo test
cargo build --release --target x86_64-pc-windows-msvc

$exe = Join-Path $PSScriptRoot 'target\x86_64-pc-windows-msvc\release\echo-music-windows.exe'
if (-not (Test-Path $exe)) {
    throw "Build finished without the expected executable: $exe"
}
Write-Host "Build completed: $exe"
