# Builds the Windows single-file installer into .\dist
#   powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1
$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
Set-Location $root
$mingw = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Filter "BrechtSanders.WinLibs*" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($mingw) { $env:Path = "$($mingw.FullName)\mingw64\bin;$env:Path" }
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "build failed" }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\fast-download-manager.exe "dist\Fast Download Manager Setup.exe" -Force
Get-Item "dist\Fast Download Manager Setup.exe" | Select-Object Name, Length
