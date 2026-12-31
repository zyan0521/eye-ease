$ErrorActionPreference = "Stop"

Write-Host "==> Running unit tests..." -ForegroundColor Cyan
dotnet test EyeEase.Tests/EyeEase.Tests.csproj -c Release

Write-Host "==> Publishing standalone single-file exe..." -ForegroundColor Cyan
dotnet publish EyeEase/EyeEase.csproj -c Release -r win-x64 `
  --self-contained true `
  -p:PublishSingleFile=true `
  -p:IncludeNativeLibrariesForSelfExtract=true `
  -p:EnableCompressionInSingleFile=true `
  -o dist-release

Write-Host ""
Write-Host "Build succeeded! Output: dist-release\EyeEase.exe" -ForegroundColor Green
