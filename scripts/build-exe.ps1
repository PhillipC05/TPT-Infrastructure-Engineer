# Builds the single-file program: release\TPT-Infrastructure-Engineer.exe
#
# Needs: Node.js 20+, Rust (rustup). The result runs on any Windows PC that has
# PostgreSQL 16+ installed. Nothing else is needed on the target machine.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

Write-Host '==> Building the web UI' -ForegroundColor Cyan
Push-Location (Join-Path $root 'frontend')
try {
    npm ci
    if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' }
    npm run build
    if ($LASTEXITCODE -ne 0) { throw 'frontend build failed' }
} finally {
    Pop-Location
}

Write-Host '==> Building the backend (embeds the UI)' -ForegroundColor Cyan
Push-Location (Join-Path $root 'backend-rs')
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'backend build failed' }
} finally {
    Pop-Location
}

$out = Join-Path $root 'release'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$exe = Join-Path $out 'TPT-Infrastructure-Engineer.exe'
Copy-Item -Force (Join-Path $root 'backend-rs\target\release\tpt-backend.exe') $exe

Write-Host ''
Write-Host "Built: $exe" -ForegroundColor Green
Write-Host 'Install PostgreSQL 16+ on the target PC, then double-click the exe.'
