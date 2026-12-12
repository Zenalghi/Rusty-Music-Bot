$ErrorActionPreference = "Stop"

# Refresh PATH in case tools were recently installed via winget
$env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path", "User")

Set-Location (Split-Path -Parent $PSScriptRoot)

if (-not (Test-Path ".env")) {
    Write-Host "[ERROR] File .env tidak ditemukan. Salin .env.example ke .env lalu isi DISCORD_TOKEN." -ForegroundColor Red
    exit 1
}

foreach ($bin in @("cargo", "yt-dlp", "ffmpeg")) {
    if (-not (Get-Command $bin -ErrorAction SilentlyContinue)) {
        Write-Host "[ERROR] '$bin' tidak ditemukan di PATH." -ForegroundColor Red
        exit 1
    }
}

Write-Host "[INFO] Building & starting rdm-bot (release mode)..." -ForegroundColor Cyan
$env:CMAKE_GENERATOR = "NMake Makefiles"
$env:CMAKE_POLICY_VERSION_MINIMUM = "3.5"

$vcvars = "${env:ProgramFiles}\Microsoft Visual Studio\18\Community\VC\Auxiliary\Build\vcvars64.bat"
if (-not (Get-Command "cl.exe" -ErrorAction SilentlyContinue) -and (Test-Path $vcvars)) {
    cmd /c "`"$vcvars`" && cargo run --release"
} else {
    cargo run --release
}
