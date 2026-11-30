$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "msvc-env.ps1")

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$ManifestPath = Join-Path $RepoRoot "src-tauri\Cargo.toml"

if (-not (Test-Path $ManifestPath)) {
    Write-Host "Missing $ManifestPath" -ForegroundColor Red
    exit 1
}

Write-Host "Launching AURELIS (development build)..." -ForegroundColor Cyan
Push-Location (Join-Path $RepoRoot "src-tauri")
try {
    cargo run
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
