# One-time virtual speaker setup for Orbit8D (FxSound-style routing)
# Downloads the official signed VB-CABLE driver pack (if not already placed in .\drivers\),
# extracts it, and launches VBCABLE_Setup_x64.exe as Administrator.

$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$DriversDir = Join-Path $ScriptDir "drivers\vbcable"
New-Item -ItemType Directory -Force -Path $DriversDir | Out-Null

$SetupExe = Join-Path $DriversDir "VBCABLE_Setup_x64.exe"

if (-not (Test-Path $SetupExe)) {
    $ZipPath = Join-Path $DriversDir "VBCABLE_Driver_Pack45.zip"
    $Url = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack45.zip"

    Write-Host "Downloading official signed VB-CABLE driver pack..." -ForegroundColor Cyan
    try {
        Invoke-WebRequest -Uri $Url -OutFile $ZipPath -UseBasicParsing
    } catch {
        Write-Host "Automatic download failed. Opening https://vb-audio.com/Cable/ in your browser..." -ForegroundColor Yellow
        Start-Process "https://vb-audio.com/Cable/"
        exit 1
    }

    Write-Host "Extracting VB-CABLE driver files..." -ForegroundColor Cyan
    Expand-Archive -Path $ZipPath -DestinationPath $DriversDir -Force
}

if (Test-Path $SetupExe) {
    Write-Host "Launching VBCABLE_Setup_x64.exe as Administrator..." -ForegroundColor Green
    Write-Host "Click 'Install Driver', then click 'Refresh' in Orbit8D (or reboot if Windows asks)." -ForegroundColor Yellow
    Start-Process -FilePath $SetupExe -Verb RunAs -WorkingDirectory $DriversDir
} else {
    Write-Host "Could not find VBCABLE_Setup_x64.exe after extraction." -ForegroundColor Red
    Start-Process "https://vb-audio.com/Cable/"
    exit 1
}
