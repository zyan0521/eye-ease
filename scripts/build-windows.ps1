# EyeEase Local Windows Build Script (Pure Rust Win32 + Direct2D)
$ErrorActionPreference = "Stop"

Write-Host "==> Running unit tests..." -ForegroundColor Cyan
cargo test

Write-Host "==> Building release binary..." -ForegroundColor Cyan
cargo build --release

New-Item -ItemType Directory -Force -Path dist-release | Out-Null
Copy-Item "target/release/eye-ease.exe" "dist-release/EyeEase.exe" -Force

$sizeMB = [math]::Round((Get-Item "dist-release/EyeEase.exe").Length / 1MB, 2)
Write-Host "==> Done! dist-release/EyeEase.exe ($sizeMB MB)" -ForegroundColor Green
