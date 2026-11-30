$ErrorActionPreference = "Stop"

. (Join-Path $PSScriptRoot "msvc-env.ps1")

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Write-Host "AURELIS Prerequisite Check (Doctor)" -ForegroundColor Cyan
Write-Host "Repository root: $RepoRoot"
Write-Host ""

$HasErrors = $false

# 1. Rust & Cargo
if (Get-Command rustc -ErrorAction SilentlyContinue) {
    Write-Host "[OK] $(rustc --version)" -ForegroundColor Green
} else {
    Write-Host "[MISSING] rustc not found in PATH. Install Rust via https://rustup.rs" -ForegroundColor Red
    $HasErrors = $true
}

if (Get-Command cargo -ErrorAction SilentlyContinue) {
    Write-Host "[OK] $(cargo --version)" -ForegroundColor Green
} else {
    Write-Host "[MISSING] cargo not found in PATH." -ForegroundColor Red
    $HasErrors = $true
}

# 2. MSVC target check
if (Get-Command rustup -ErrorAction SilentlyContinue) {
    $Targets = rustup target list --installed
    if ($Targets -contains "x86_64-pc-windows-msvc") {
        Write-Host "[OK] Rust target x86_64-pc-windows-msvc is installed" -ForegroundColor Green
    } else {
        Write-Host "[MISSING] Rust target x86_64-pc-windows-msvc. Run scripts\setup.ps1" -ForegroundColor Yellow
        $HasErrors = $true
    }
}

# 3. MSVC linker (link.exe) and Windows SDK (kernel32.lib)
if (Get-Command link.exe -ErrorAction SilentlyContinue) {
    Write-Host "[OK] MSVC linker (link.exe) available" -ForegroundColor Green
} else {
    Write-Host "[MISSING] MSVC linker (link.exe) not found. Install Visual Studio C++ Build Tools." -ForegroundColor Red
    $HasErrors = $true
}

$WinSdkLib = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\Lib\*\um\x64\kernel32.lib" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($WinSdkLib) {
    Write-Host "[OK] Windows SDK libraries found ($($WinSdkLib.Directory.Parent.Parent.Name))" -ForegroundColor Green
} else {
    Write-Host "[MISSING] Windows 10/11 SDK (kernel32.lib) not found. Install 'Windows 10/11 SDK' in Visual Studio Installer." -ForegroundColor Red
    $HasErrors = $true
}

# 4. WebView2 Runtime
$WebView2Key = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
$WebView2 = Get-ItemProperty -Path $WebView2Key -ErrorAction SilentlyContinue
if ($WebView2 -and $WebView2.pv) {
    Write-Host "[OK] Microsoft Edge WebView2 Runtime $($WebView2.pv)" -ForegroundColor Green
} else {
    Write-Host "[MISSING] Microsoft Edge WebView2 Runtime not detected." -ForegroundColor Red
    $HasErrors = $true
}

# 4. Optional Tauri CLI (for bundling installers)
if (Get-Command cargo-tauri -ErrorAction SilentlyContinue) {
    Write-Host "[OK] $(cargo tauri --version)" -ForegroundColor Green
} else {
    Write-Host "[INFO] cargo-tauri CLI not installed (optional for cargo run; required for installer bundling)." -ForegroundColor Yellow
}

Write-Host ""
if ($HasErrors) {
    Write-Host "One or more required prerequisites are missing. Run .\scripts\setup.ps1 or follow README.md." -ForegroundColor Red
    exit 1
}

Write-Host "All core prerequisites look ready." -ForegroundColor Green
exit 0
