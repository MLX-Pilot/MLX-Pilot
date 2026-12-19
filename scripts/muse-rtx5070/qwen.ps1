#Requires -Version 7.2
param([string]$Suite='main',[Parameter(Mandatory)][ValidatePattern('^[a-z0-9_-]+$')][string]$Label,[switch]$Low)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$dest=Join-Path $root $Label
New-Item -ItemType Directory -Path $dest|Out-Null
& "$root/qwen/session.ps1" -Run {
    param($url,$model,$port,$lab)
    $lab | Set-Content "$dest/lab.txt"
    (Get-Content "$lab/session.json" -Raw | ConvertFrom-Json).startupMs | Set-Content "$dest/startup-ms.txt"
    $engineIds=@(Get-Process -Name strata | Select-Object -ExpandProperty Id)
    if($engineIds.Count -ne 1){throw 'Expected one local engine'}
    $mode=if($Low){'qwen-low'}else{'qwen'}
    & "$root/run.ps1" -Port $port -Effort $mode -Suite $Suite -Dest $dest -Servers $engineIds
}
