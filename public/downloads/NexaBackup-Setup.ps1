# NexaBackup Automated Windows Setup Script
# Clones NexaBackup, installs dependencies, configures defaults, and launches locally.

$ErrorActionPreference = "Stop"
Write-Host "=== NexaBackup Automated Windows Setup ===" -ForegroundColor Cyan

$InstallDir = Join-Path $env:LOCALAPPDATA "NexaBackup\Source"
$DataDir = Join-Path $env:LOCALAPPDATA "NexaBackup"
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null

function Ensure-Cmd($cmd, $wingetId) {
    if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
        Write-Host "Installing $cmd via winget..." -ForegroundColor Yellow
        winget install --id $wingetId --silent --accept-package-agreements --accept-source-agreements
    }
}

Ensure-Cmd "git" "Git.Git"
Ensure-Cmd "node" "OpenJS.NodeJS.LTS"

if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue) -and -not (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe")) {
    Write-Host "Installing Rust toolchain..." -ForegroundColor Yellow
    $rustup = "$env:TEMP\rustup-init.exe"
    Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $rustup -UseBasicParsing
    & $rustup -y --default-toolchain stable
}

$env:PATH = "$env:USERPROFILE\.cargo\bin;" + $env:PATH

if (Test-Path (Join-Path $InstallDir ".git")) {
    Write-Host "Updating NexaBackup repository..." -ForegroundColor Green
    Push-Location $InstallDir
    git pull origin main
} else {
    Write-Host "Downloading NexaBackup from GitHub..." -ForegroundColor Green
    git clone https://github.com/rt-bt/NexaBackup.git $InstallDir
    Push-Location $InstallDir
}

Write-Host "Installing frontend packages..." -ForegroundColor Green
npm install

Write-Host "Launching NexaBackup Desktop & Local Web UI (http://localhost:1420)..." -ForegroundColor Cyan
Start-Process "http://localhost:1420"
npm run tauri dev
Pop-Location
