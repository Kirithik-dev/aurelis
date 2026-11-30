# Ensures the MSVC linker (link.exe) and Windows SDK environment variables
# are available in the current PowerShell session when running outside a
# Visual Studio Developer PowerShell.

if (Get-Command link.exe -ErrorAction SilentlyContinue) {
    return
}

$VsDevCmd = $null
$VsWhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"

if (Test-Path $VsWhere) {
    $InstallPaths = & $VsWhere -all -products * -sort -property installationPath 2>$null
    foreach ($Path in $InstallPaths) {
        $Candidate = Join-Path $Path "Common7\Tools\VsDevCmd.bat"
        $MsvcDir = Join-Path $Path "VC\Tools\MSVC"
        if ((Test-Path $Candidate) -and (Test-Path $MsvcDir)) {
            $VsDevCmd = $Candidate
            break
        }
    }
}

if (-not $VsDevCmd) {
    $SearchRoots = @(
        "${env:ProgramFiles}\Microsoft Visual Studio",
        "${env:ProgramFiles(x86)}\Microsoft Visual Studio"
    )
    foreach ($Root in $SearchRoots) {
        if (Test-Path $Root) {
            $Found = Get-ChildItem -Path $Root -Filter "VsDevCmd.bat" -Recurse -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -like "*\Common7\Tools\VsDevCmd.bat" } |
                Select-Object -First 1
            if ($Found) {
                $VsDevCmd = $Found.FullName
                break
            }
        }
    }
}

if (-not $VsDevCmd) {
    return
}

$VsRoot = Split-Path (Split-Path (Split-Path $VsDevCmd -Parent) -Parent) -Parent
$HasHost64 = Test-Path (Join-Path $VsRoot "VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe")
$HostArch = if ($HasHost64) { "x64" } else { "x86" }

$EnvLines = cmd.exe /c "`"$VsDevCmd`" -arch=x64 -host_arch=$HostArch -no_logo >nul 2>&1 && set"
foreach ($Line in $EnvLines) {
    if ($Line -match "^([^=]+)=(.*)$") {
        $Name = $Matches[1]
        $Value = $Matches[2]
        if ($Name -in @("PATH", "Path", "LIB", "LIBPATH", "INCLUDE", "WindowsSdkDir", "WindowsSDKVersion", "VCToolsInstallDir")) {
            [System.Environment]::SetEnvironmentVariable($Name, $Value, "Process")
        }
    }
}
