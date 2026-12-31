$ErrorActionPreference = "Stop"

Write-Host "==> Installing frontend dependencies..." -ForegroundColor Cyan
npm install

Write-Host "==> Running TypeScript typecheck..." -ForegroundColor Cyan
npm run typecheck

Write-Host "==> Running Rust unit tests..." -ForegroundColor Cyan
Push-Location src-tauri
cargo test --lib
Pop-Location

Write-Host "==> Building Windows release (portable .exe + NSIS installer)..." -ForegroundColor Cyan
npm run tauri build

Write-Host ""
Write-Host "Build succeeded!" -ForegroundColor Green
Write-Host "Portable .exe : src-tauri\target\release\eye-ease.exe"
Write-Host "NSIS installer: src-tauri\target\release\bundle\nsis\"
