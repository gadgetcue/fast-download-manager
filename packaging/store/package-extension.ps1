# Packages the browser extension for the stores, so browsers can install it
# with no clicks:
#   dist\extension-chrome-edge.zip  -> Chrome Web Store and Microsoft Edge Add-ons
#   dist\extension-firefox.zip      -> addons.mozilla.org (listed or self-distributed/signed)
#
#   powershell -ExecutionPolicy Bypass -File packaging\store\package-extension.ps1
#
# After publishing, put the store IDs in src/integration.rs (CHROME_STORE_ID,
# EDGE_STORE_ID) and rebuild. The installer then registers the extension with
# each browser, which offers it on its next start.
$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$src = Join-Path $root "extension"
$dist = Join-Path $root "dist"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("fdm-ext-" + [Guid]::NewGuid())
New-Item -ItemType Directory -Force $dist, $tmp | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Pack($name, [scriptblock]$editManifest) {
  $stage = Join-Path $tmp $name
  Copy-Item $src $stage -Recurse
  $mf = Join-Path $stage "manifest.json"
  $m = Get-Content $mf -Raw | ConvertFrom-Json
  & $editManifest $m
  $m | ConvertTo-Json -Depth 10 | Set-Content -Encoding utf8 $mf
  $zip = Join-Path $dist "$name.zip"
  if (Test-Path $zip) { Remove-Item $zip }
  [IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip)
  Get-Item $zip | Select-Object Name, Length
}

# Stores assign their own ID; the development "key" must not be uploaded.
Pack "extension-chrome-edge" { param($m) $m.PSObject.Properties.Remove("key"); $m.PSObject.Properties.Remove("browser_specific_settings"); $m.background.PSObject.Properties.Remove("scripts") }
Pack "extension-firefox" { param($m) $m.PSObject.Properties.Remove("key"); $m.background.PSObject.Properties.Remove("service_worker") }
Remove-Item $tmp -Recurse -Force
