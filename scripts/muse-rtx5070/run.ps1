param([int]$Port,[string]$Effort,[string]$Suite,[string]$Dest,[int[]]$Servers)
$ErrorActionPreference='Stop'
$runner=Resolve-Path "$PSScriptRoot\..\..\target\debug\compare-muse.exe"
$watch=[Diagnostics.Stopwatch]::StartNew()
$gpu=Start-Process -FilePath nvidia-smi.exe -ArgumentList '--query-gpu=timestamp,memory.used,memory.free,power.draw,utilization.gpu,temperature.gpu -lms 550 --format=csv,noheader,nounits' -WindowStyle Hidden -PassThru -RedirectStandardOutput "$Dest/gpu.csv"
try{
  $bench=Start-Process -FilePath $runner -ArgumentList @($Port,$Effort,$Suite,"$Dest/results.jsonl") -WindowStyle Hidden -RedirectStandardOutput "$Dest/progress.txt" -RedirectStandardError "$Dest/err.log" -PassThru
  $mem=[System.Collections.Generic.List[object]]::new()
  while(!$bench.WaitForExit(680)){
    if($Dest -like '*\small\*'){
      $sample=nvidia-smi.exe dmon -s t -o T -c 1 | Select-Object -Last 1
      if($sample -match '^\s*\d\d:\d\d:\d\d\s+0\s+\d+\s+\d+'){Add-Content "$Dest/pcie.txt" $sample}
    }
    $procs=Get-Process -Id $Servers -ErrorAction SilentlyContinue
    $wm=Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUProcessMemory -Filter "Name LIKE 'pid_$($Servers[0])[_]%'" -ErrorAction SilentlyContinue
    $board=if($wm){$wm|Sort-Object DedicatedUsage -Descending|Select-Object -First 1}
    $mem.Add([pscustomobject]@{t=$watch.ElapsedMilliseconds;rssMiB=[Math]::Round(($procs|Measure-Object WorkingSet64 -Sum).Sum/1MB);privateMiB=[Math]::Round(($procs|Measure-Object PrivateMemorySize64 -Sum).Sum/1MB);freeMiB=[Math]::Round((Get-CimInstance Win32_PerfFormattedData_PerfOS_Memory -Property AvailableMBytes).AvailableMBytes);dedicated=$board.DedicatedUsage;shared=$board.SharedUsage;localBytes=$board.LocalUsage;nonlocalBytes=$board.NonLocalUsage;committed=$board.TotalCommitted})
  }
  $bench.WaitForExit()
  $mem | Export-Csv "$Dest/ram.csv"
  Get-Content "$Dest/progress.txt"
  if($bench.ExitCode -ne 0){Get-Content "$Dest/err.log";throw "Benchmark failed: $Dest"}
}finally{
  if($bench -and !$bench.HasExited){$bench.Kill()}
  if(!$gpu.HasExited){$gpu.Kill();$gpu.WaitForExit()}
}
