<#
.SYNOPSIS
  Builds Circuitville's Windows release and its Inno Setup installer.

.DESCRIPTION
  1. (optional) rebuilds the Field Guide web pages from tutorial-src\ (needs Python with Pillow, and tutorial-src\shots\)
  2. cargo build --release -p circuitville          (the guide in tutorial\web is built into circuitville.exe)
  3. iscc packaging\windows\circuitville.iss        -> dist\Circuitville-<version>-Setup.exe

  Run from anywhere:  powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1

.PARAMETER Guide
  Also rebuild the Field Guide before compiling (otherwise the existing tutorial\web is used).

.PARAMETER Iscc
  Path to ISCC.exe. Found automatically on PATH or in the usual Inno Setup 6 folders.

.PARAMETER Icon
  Optional .ico for the setup program itself (the program and shortcuts use the icon inside circuitville.exe).
#>
[CmdletBinding()]
param(
    [switch]$Guide,
    [string]$Iscc,
    [string]$Icon
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $root

function Step($text) { Write-Host "`n== $text" -ForegroundColor Cyan }
function Fail($text) { Write-Host "ERROR: $text" -ForegroundColor Red; exit 1 }

# version from crates\circuitville\Cargo.toml
$version = (Select-String -Path 'crates\circuitville\Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { Fail 'could not read the version from crates\circuitville\Cargo.toml' }
Write-Host "Circuitville $version" -ForegroundColor Green

# --- tools
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Fail 'cargo not found: install Rust from https://rustup.rs' }
if (-not $Iscc) {
    $candidates = @(
        (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source),
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    ) | Where-Object { $_ -and (Test-Path $_) }
    $Iscc = $candidates | Select-Object -First 1
}
if (-not $Iscc) { Fail 'ISCC.exe not found: install Inno Setup 6 (winget install JRSoftware.InnoSetup) or pass -Iscc' }

# --- 1. the Field Guide
if ($Guide) {
    Step 'Building the Field Guide (tutorial\web)'
    if (-not (Test-Path 'tutorial-src\shots')) { Fail 'tutorial-src\shots is missing: the screenshots are needed to rebuild the guide' }
    if (Test-Path 'tutorial\web') { Remove-Item -Recurse -Force 'tutorial\web' }
    Push-Location 'tutorial-src'
    try {
        & python build.py shots ..\tutorial\web
        if ($LASTEXITCODE -ne 0) { Fail 'building the guide failed' }
    } finally { Pop-Location }
}
if (-not (Test-Path 'tutorial\web\index.html')) { Fail 'tutorial\web\index.html is missing: run again with -Guide' }

# --- 2. the program
Step 'cargo build --release -p circuitville'
& cargo build --release -p circuitville
if ($LASTEXITCODE -ne 0) { Fail 'cargo build failed' }
$exe = Join-Path $root 'target\release\circuitville.exe'
if (-not (Test-Path $exe)) { Fail "$exe was not produced" }

# --- 3. the installer
Step 'Compiling the installer (Inno Setup)'
New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
$isccArgs = @('/Q', "/DVersion=$version", "/DExe=$exe", "/DGuide=$root\tutorial\web", "/DOutDir=$root\dist")
if ($Icon) { $isccArgs += "/DIcon=$((Resolve-Path $Icon).Path)" }
& $Iscc @isccArgs 'packaging\windows\circuitville.iss'
if ($LASTEXITCODE -ne 0) { Fail 'ISCC failed' }

$setup = Join-Path $root "dist\Circuitville-$version-Setup.exe"
Step 'Done'
Get-Item $exe, $setup | Format-Table Name, @{ n = 'Size (MB)'; e = { [math]::Round($_.Length / 1MB, 1) } }, LastWriteTime -AutoSize
