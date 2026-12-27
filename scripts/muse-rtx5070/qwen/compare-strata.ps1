#Requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$Strata037Root,
    [Parameter(Mandatory)][string]$OutputDir,
    [string]$DFlashPack,
    [switch]$DisableLayerMajor
)
$ErrorActionPreference = 'Stop'
$runner = (Resolve-Path "$PSScriptRoot\..\..\..\target\debug\compare-muse.exe").Path
$session = "$PSScriptRoot\session.ps1"
$python = "$env:MLX_PILOT_DATA_DIR\strata\control-v0.2.32\python\python.exe"
$report = "$PSScriptRoot\strata_report.py"
$candidate = (Resolve-Path -LiteralPath $Strata037Root).Path
$options = @{ DFlashPack=$DFlashPack; DisableLayerMajor=$DisableLayerMajor }
& $session -CheckOnly -Strata037Root $candidate @options | Out-Null
$out = (New-Item -ItemType Directory -Path $OutputDir).FullName
& $python -I -B $report plan $out
if ($LASTEXITCODE) { throw 'Could not prepare the benchmark' }

foreach ($arm in 'A1','B1','B2','A2') {
    $root = if ($arm.StartsWith('B')) { $candidate }
    & $session -SessionDir "$out\$arm" -Strata037Root $root @options -Run {
        param($url,$model,$port,$lab)
        foreach ($mode in 'qwen','qwen-low') {
            & $runner $port $mode "@$out\$mode.json" "$lab\$mode.jsonl"
            if ($LASTEXITCODE) {
                Get-Content -LiteralPath "$lab\engine.log" -Tail 3
                throw "Failed $arm $mode. Inspect $lab. No comparison generated."
            }
        }
    }
}
$summary = & $python -I -B $report compare $out
if ($LASTEXITCODE) { throw 'Incomparable Strata sessions' }
$summary | Tee-Object -FilePath "$out\summary.json"
