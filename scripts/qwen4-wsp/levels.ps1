#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Dest, [Parameter(Mandatory)][int]$ContextLength)
$ErrorActionPreference = 'Stop'
$client = (Resolve-Path "$PSScriptRoot\..\..\target\qwen-effort\debug\compare-muse.exe").Path
$smi = (Get-Command nvidia-smi.exe -CommandType Application).Source
$files = @(Get-ChildItem -LiteralPath $Dest -File -Filter '*.json' | Sort-Object Name)
if (!$files.Count) { throw 'Expected input files' }
foreach ($file in $files) {
    if ($file.BaseName -cnotmatch '^\d{2}-(off|high|xhigh)-[a-z0-9]+\z') { throw 'Invalid level or suite' }
    if (Test-Path -LiteralPath "$Dest\$($file.BaseName).jsonl") { throw 'Output already exists' }
}
& "$PSScriptRoot\..\muse-rtx5070\qwen\session.ps1" -UntilStop -ContextLength $ContextLength -SessionDir "$Dest\strata" -Run {
    param($url,$model,$port,$lab)
    foreach ($job in $files) {
        $label = $job.BaseName
        $level = $label.Split('-')[1]
        $effort = if ($level -eq 'off') { 'qwen' } else { "qwen-$level" }
        $prefix = Join-Path $Dest $label
        Write-Host "Starting $label $(Get-Date -Format o)"
        $monitor = Start-Process -FilePath $smi -ArgumentList @('-i','0','--query-gpu=timestamp,power.draw,temperature.gpu,utilization.gpu','--format=csv,noheader,nounits','-lms','1000','-f',"`"$prefix.csv`"") -WindowStyle Hidden -PassThru
        try {
            & $client $port $effort "@$($job.FullName)" "$prefix.jsonl" --until-stop > "$prefix.log"
            if ($LASTEXITCODE) { throw "Failed $label" }
        } finally {
            if (!$monitor.HasExited) { $monitor.Kill(); $monitor.WaitForExit() }
            $monitor.Dispose()
        }
    }
}
