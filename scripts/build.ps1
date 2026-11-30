$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "msvc-env.ps1")

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$TauriDir = Join-Path $RepoRoot "src-tauri"

if (-not (Test-Path (Join-Path $TauriDir "Cargo.toml"))) {
    Write-Host "Missing src-tauri/Cargo.toml" -ForegroundColor Red
    exit 1
}

Push-Location $TauriDir
try {
    Write-Host "1/4 Checking formatting (cargo fmt --check)..." -ForegroundColor Cyan
    cargo fmt --check
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "2/4 Running Clippy (cargo clippy --all-targets)..." -ForegroundColor Cyan
    cargo clippy --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "3/4 Running Rust tests (cargo test)..." -ForegroundColor Cyan
    cargo test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "4/4 Building release binary (cargo build --release)..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "Release build succeeded." -ForegroundColor Green
} finally {
    Pop-Location
}
