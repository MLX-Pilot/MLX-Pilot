#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Dest, [string]$ExperimentalTrunk, [switch]$Taps)
$ErrorActionPreference='Stop'
$client = (Resolve-Path "$PSScriptRoot\..\..\target\debug\compare-muse.exe").Path
$requests = Get-Content "$Dest\requests.json" -Raw | ConvertFrom-Json
& "$PSScriptRoot\..\muse-rtx5070\qwen\session.ps1" -ExperimentalTrunk $ExperimentalTrunk -SessionDir "$Dest\strata" -CaptureWsp:$Taps -Run {
    param($url,$model,$port,$lab)
    foreach($item in $requests) {
        $id = $item.id
        if ($id -notmatch '^[a-z0-9_-]+$' -or $item.effort -notin 'qwen','qwen-low') {throw 'Invalid run'}
        $plan = if ($item.external) { "@$Dest\$id.json" } else { $id }
        & $client $port $item.effort $plan "$Dest\$id.jsonl" > "$Dest\$id.log"
        if ($LASTEXITCODE) {throw "Failed $id"}
    }
}
