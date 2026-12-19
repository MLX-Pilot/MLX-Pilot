#Requires -Version 7.2
param(
    [ValidateRange(1, 64)][int]$Jobs = 5,
    [string]$CMake,
    [string]$Ninja
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
. "$PSScriptRoot\imports.ps1"
$bd = Join-Path $root 'build'
$bin = Join-Path $root 'bin'
$tools = Join-Path $root '..\..\engine-lab\tools\build'

function Find-BuildTool([string]$Explicit, [string]$Relative, [string]$Program) {
    if ($Explicit) { return (Get-Item -LiteralPath $Explicit).FullName }
    $localTool = Join-Path $tools $Relative
    if (Test-Path -LiteralPath $localTool) { return (Get-Item -LiteralPath $localTool).FullName }
    return (Get-Command $Program -CommandType Application).Source
}
$cmake = Find-BuildTool $CMake 'cmake\data\bin\cmake.exe' 'cmake.exe'
$ninja = Find-BuildTool $Ninja 'bin\ninja.exe' 'ninja.exe'
$model = "$root\llama.cpp\src\models\muse-glimmer.cpp"
$before = (Get-FileHash -LiteralPath $model).Hash

& $cmake -S $PSScriptRoot -B $bd -G Ninja "-DCMAKE_MAKE_PROGRAM:FILEPATH=$ninja" '-DCMAKE_BUILD_TYPE=Release'
if ($LASTEXITCODE) { throw 'CMake configuration failed.' }
& $cmake --build $bd --target llama --parallel $Jobs *> "$bd\build.log"
$result = $LASTEXITCODE
Get-Content -LiteralPath "$bd\build.log" -Tail 8
if ($result) { throw "Build failed. See $bd\build.log" }
if ((Get-FileHash -LiteralPath $model).Hash -ne $before) { throw 'Model source changed while compiling. Rebuild.' }
$deps = & $ninja -C $bd -t deps
if ($LASTEXITCODE -or !($deps -match 'muse-glimmer\.cpp\.obj: #deps [1-9]\d*,.*\(VALID\)')) {
    throw 'Ninja did not track Muse header dependencies. Check MSVC include detection.'
}

$compiled = "$bd\llama\llama.dll"
$names = @(Get-DllExports $compiled)
$difference = Compare-Object -CaseSensitive -ReferenceObject (Get-DllExports "$original\llama.dll") -DifferenceObject $names
if ($difference) { throw "llama.dll export mismatch: $($difference | Out-String)" }
Write-Host "Verified $($names.Count) exported symbols."
New-Item -ItemType Directory -Force -Path $bin | Out-Null
foreach ($file in Get-ChildItem -LiteralPath $original -File) {
    if ($file.Name -eq 'llama.dll') { continue }
    if ($file.Name -notmatch '\.dll$|^llama-(server|perplexity|bench|tokenize|cli)\.exe$|^LICENSE') { continue }
    $dest = Join-Path $bin $file.Name
    if (!(Test-Path -LiteralPath $dest) -or (Get-Item -LiteralPath $dest).Length -ne $file.Length) {
        Copy-Item -LiteralPath $file.FullName -Destination $dest -ErrorAction Stop
    }
}
if (!(Test-Path "$bin\llama.dll") -or (Get-FileHash "$bin\llama.dll").Hash -ne (Get-FileHash $compiled).Hash) {
    Copy-Item -LiteralPath $compiled -Destination "$bin\llama.dll" -Force
}
Push-Location -LiteralPath $bin
try {
    & "$bin\llama-server.exe" --version *> "$bd\version.log"
    if ($LASTEXITCODE) { throw "Server error $LASTEXITCODE. See $bd\version.log" }
    Get-Content "$bd\version.log"
    & "$bin\llama-server.exe" --list-devices *> "$bd\devices.log"
    if ($LASTEXITCODE -or !(Select-String -LiteralPath "$bd\devices.log" -Pattern 'CUDA0:' -Quiet)) { throw "CUDA0 not found. See $bd\devices.log" }
    Get-Content "$bd\devices.log"
} finally { Pop-Location }

$manifest = @{
    tag = 'b13514'
    toolchain = "MSVC $env:VCToolsVersion"
    muse_source_sha256 = $before
    llama_dll_sha256 = (Get-FileHash "$bin\llama.dll").Hash
    base_dll_sha256 = (Get-FileHash "$original\llama.dll").Hash
    exports = $names.Count
}
$manifest | ConvertTo-Json | Set-Content "$bd\manifest.json"
