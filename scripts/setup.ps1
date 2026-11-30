$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Write-Host "AURELIS Windows Setup" -ForegroundColor Cyan
Write-Host "Repository root: $RepoRoot"
Write-Host ""

if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
    Write-Host "rustup is required. Install Rust from https://rustup.rs (select MSVC toolchain) and re-run this script." -ForegroundColor Red
    exit 1
}

Write-Host "Ensuring stable MSVC toolchain and x86_64-pc-windows-msvc target..."
rustup toolchain install stable-x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

rustup target add x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host ""
Write-Host "Setup complete. Run .\scripts\doctor.ps1 to verify your environment, or .\scripts\dev.ps1 to launch AURELIS." -ForegroundColor Green
