# Stage the private Windows engine before Tauri bundles its resources.
# Digests from ggml-org/llama.cpp release assets. Pin the matching MIT notice too.
[CmdletBinding()]
param(
  [ValidateSet('b9601')][string]$Release = 'b9601',
  [ValidateSet('cpu', 'vulkan', 'cuda')][string]$Variant = 'cpu',
  [switch]$Force
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$dest = Join-Path (Split-Path -Parent $PSScriptRoot) 'apps\desktop-ui\src-tauri\binaries\llamacpp'
$hashes = @{
  cpu = '33b1888cdc8e0469561a58019174bad8a2705d2717270f35e99757b342c25596'
  vulkan = '8ac86643963709946ccb9faf809b620e6c3aa5ec68c3b2059153f0d0244b57b3'
  cuda = '5b3322714efb6378e2e1294e9b9facc0d2a0aa605b2bd0703d84a1db348ece74'
}
$backend = if ($Variant -eq 'cuda') { 'cuda-12.4' } else { $Variant }
$asset = "llama-$Release-bin-win-$backend-x64.zip"
$staging = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$archive = Join-Path $staging $asset
$payload = Join-Path $staging 'payload'
New-Item -ItemType Directory -Path $staging | Out-Null
try {
  Write-Host "Fetching $asset"
  Invoke-WebRequest "https://github.com/ggml-org/llama.cpp/releases/download/$Release/$asset" -OutFile $archive -UseBasicParsing -TimeoutSec 600
  if ((Get-FileHash -LiteralPath $archive).Hash -ne $hashes[$Variant]) { throw "SHA-256 mismatch for $asset" }
  Expand-Archive -LiteralPath $archive -DestinationPath $payload
  $license = Join-Path $payload 'LICENSE-llama.cpp.txt'
  Invoke-WebRequest "https://raw.githubusercontent.com/ggml-org/llama.cpp/$Release/LICENSE" -OutFile $license -UseBasicParsing
  if ((Get-FileHash -LiteralPath $license).Hash -ne '94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d') {
    throw 'Unexpected llama.cpp license'
  }
  $required = @('llama-server.exe','llama-server-impl.dll','llama.dll','ggml.dll','ggml-base.dll','ggml-cpu-x64.dll')
  if ($Variant -ne 'cpu') { $required += "ggml-$Variant.dll" }
  $files = Get-ChildItem -LiteralPath $payload -File | Where-Object {
    $_.Extension -eq '.dll' -or $_.Name -in 'llama-server.exe','LICENSE-llama.cpp.txt'
  }
  foreach ($name in $required) {
    if ($name -notin $files.Name) { throw "Missing $name in $asset" }
  }
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  $existing = @(Get-ChildItem -LiteralPath $dest -File | Where-Object {
    $_.Extension -eq '.dll' -or $_.Name -in 'llama-server.exe','LICENSE-llama.cpp.txt'
  })
  if ($existing.Count -and !$Force -and (Compare-Object $existing.Name $files.Name)) {
    throw "Different or incomplete engine in $dest. Use -Force to replace it."
  }
  foreach ($old in $existing) {
    $source = Join-Path $payload $old.Name
    if ($old.Name -notin $files.Name -or (Get-FileHash -LiteralPath $old.FullName).Hash -ne (Get-FileHash -LiteralPath $source).Hash) {
      if (!$Force) { throw "Different or unverified $($old.Name) in $dest. Use -Force to replace the staged engine." }
    }
  }
  foreach ($old in $existing) {
    if ($old.Name -notin $files.Name) { Remove-Item -LiteralPath $old.FullName -Force }
  }
  foreach ($file in $files) { Copy-Item -LiteralPath $file.FullName -Destination $dest -Force }
  Write-Host "Verified $asset $($hashes[$Variant]) ($($files.Count) files)"
} finally {
  Remove-Item -LiteralPath $staging -Recurse -Force
}
