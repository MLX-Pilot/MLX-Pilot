param([string[]]$Labels,[switch]$ByGroup)
$ErrorActionPreference='Stop'
function Get-Median([object[]]$Numbers){
  $x=@($Numbers|Where-Object { $null -ne $_ }|Sort-Object)
  if(!$x.Length){return}
  $i=[int][Math]::Floor($x.Length/2)
  if($x.Length%2){return [Math]::Round([double]$x[$i],2)}
  return [Math]::Round(($x[($i-1)]+$x[$i])/2,2)
}
if(!$Labels){$Labels=Get-ChildItem $PSScriptRoot -Directory|Where-Object { Test-Path "$($_.FullName)/results.jsonl" }|Select-Object -ExpandProperty Name}
foreach($name in $Labels){
  $dir=Join-Path $PSScriptRoot $name
  $data=@(Get-Content "$dir/results.jsonl"|ConvertFrom-Json|Where-Object id -ne 'warmup-0')
  if(!$data.Count){continue}
  $ram=if(Test-Path "$dir/ram.csv"){Import-Csv "$dir/ram.csv" | ForEach-Object {[pscustomobject]@{rss=[int]$_.rssMiB;prv=[int]$_.privateMiB;free=[int]$_.freeMiB}}}
  $gpu=Get-Content "$dir/gpu.csv" | ForEach-Object {if($_ -match '^.+?,\s*(\d+),\s*(\d+),'){[int]$Matches[1]}}
  $groups=$data|Group-Object -Property {
    if(!$ByGroup){'all'}
    elseif($_.id -match '^(short|long|novo|code|produtos|json|loja|tools)-'){ $Matches[1] }
    else{'quality'}
  }
  foreach($g in $groups){
    $r=$g.Group
    $d=($r|ForEach-Object {$_.timings.draft_n}|Measure-Object -Sum).Sum
    $a=($r|ForEach-Object {$_.timings.draft_n_accepted}|Measure-Object -Sum).Sum
    $scored=@($r|Where-Object {$null -ne $_.score})
    [pscustomobject]@{
      name=$name;group=$g.Name;N=$r.Count;decode=Get-Median $r.decode;prefill=Get-Median $r.prefill;e2e=Get-Median $r.e2e;ttft=Get-Median $r.ttft;visible=Get-Median $r.visible_ms;shown=@($r|Where-Object visible_ms).Count;total=Get-Median $r.total_ms;tokens=Get-Median $r.tokens
      cached=Get-Median @($r|ForEach-Object {$_.timings.cache_n});accepted=if($d){"$a/$d"};ok=if($scored.Count){"$(@($scored|Where-Object score).Count)/$($scored.Count)"}
      rss=($ram|Measure-Object rss -Maximum).Maximum;private=($ram|Measure-Object prv -Maximum).Maximum;free=($ram|Measure-Object free -Minimum).Minimum;gpu=($gpu|Measure-Object -Maximum).Maximum;start=if(Test-Path "$dir/startup-ms.txt"){[int](Get-Content "$dir/startup-ms.txt")}
    }
  }
}
