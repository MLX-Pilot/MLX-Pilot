#Requires -Version 7.4
param([switch]$Published)
$ErrorActionPreference='Stop'
$root=if($Published){(Resolve-Path "$PSScriptRoot/../../../docs/benchmarks/muse-moe-rtx5070").Path}else{$PSScriptRoot}
$log=if($Published){'load.txt'}else{'server.log'}
$plan=(Get-Content "$PSScriptRoot/../mac/suite.json" -Raw|ConvertFrom-Json).main
$tags=@('dense-main','pair-stable-main')
$runs=foreach($tag in $tags){
    $rows=@(Get-Content "$root/$tag/results.jsonl"|ConvertFrom-Json)
    if($rows.Count -ne 25 -or $rows[0].id -ne 'warmup-0'){throw "Execução incompleta em $tag"}
    if((!$Published -and (Get-Item "$root/$tag/err.log").Length) -or !(Select-String -Path "$root/$tag/$log" -SimpleMatch 'offloaded 53/53' -Quiet)){throw "Erro em $tag"}
    $rows|ForEach-Object {
        if($_.tokens -lt 1 -or $_.timings.cache_n -or !$_.decode -or !$_.finish){throw "Erro na resposta $($_.id)"}
    }
    ,$rows
}
for($i=0;$i -lt 25;$i++){
    $hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($plan[$i].prompt)))
    if($runs[0][$i].prompt_hash -ne $hash -or $runs[0][$i].id -ne $plan[$i].id -or $runs[0][$i].limit -ne $plan[$i].max_tokens){throw "Divergência da suíte em $i"}
    foreach($k in @('id','prompt_hash','limit','effort')){
        if($runs[0][$i].$k -ne $runs[1][$i].$k){throw "Par divergente em $i, $k"}
    }
    if($runs[0][$i].usage.prompt_tokens -ne $runs[1][$i].usage.prompt_tokens){throw "Tokenizer em $i"}
}
$routes=Import-Csv "$root/final-z/routes.csv"
foreach($s in @('train','test')){
    $n=if($s -eq 'test'){1024}else{4096}
    $r=@($routes|Where-Object split -eq $s)
    if($r.Count -ne 52){throw 'Contagem das camadas'}
    for($i=0;$i -lt 52;$i++){
        $x=$r[$i]
        if($x.layer -ne "$i" -or $x.k -ne '1' -or $x.tokens -ne "$n" -or [int]$x.expert_0 -lt 1 -or [int]$x.expert_1 -lt 1 -or [int]$x.expert_0+[int]$x.expert_1 -ne $n){throw "Roteamento $s $i"}
    }
}
if(@(Select-String "$root/pair-stable-main/$log" -Pattern 'Pilot layer \d+: top-1 of 2').Count -ne 52){throw 'Grafo incorreto'}
$prefix=if($Published){'../../docs/benchmarks/muse-moe-rtx5070'}else{'moe'}
$labels=$tags|ForEach-Object {"$prefix/$_"}
$metrics=& "$PSScriptRoot/../stats.ps1" -Labels $labels -ByGroup
if($Published){
    $expected=Import-Csv "$root/results.csv"
    if($metrics.Count -ne $expected.Count){throw 'Grupos incompletos'}
    foreach($r in $metrics){
        $tag=Split-Path -Leaf $r.name
        $r.name="moe/$tag"
        $old=@($expected|Where-Object {$_.name -eq $r.name -and $_.group -eq $r.group})
        if($old.Count -ne 1){throw "Grupo inválido em $tag"}
        foreach($key in @('N','decode','prefill','e2e','ttft','total','gpu','rss','shown','ok')){
            $actual=[string]($r.$key ?? '')
            $saved=[string]($old[0].$key ?? '')
            if($actual -ne $saved.Replace(',','.')){throw "Métrica divergente em $tag $key ($actual, $saved)"}
        }
    }
}else{$metrics|Export-Csv "$root/results.csv"}
$metrics|Format-Table name,group,N,decode,prefill,ttft,total,shown,ok,gpu,rss
foreach($tag in $tags){
    $ram=Import-Csv "$root/$tag/ram.csv"
    $peak=($ram|ForEach-Object {[long]$_.dedicated}|Measure-Object -Maximum).Maximum/1MB
    $temp=(Get-Content "$root/$tag/gpu.csv"|ForEach-Object {if($_ -match ',\s*([\d.]+)$'){[double]$Matches[1]}}|Measure-Object -Maximum).Maximum
    Write-Output "$tag dedicated $peak MiB, max $temp C"
}
Write-Output 'OK, 25 pares e roteamento nas 52 camadas nas duas partições.'
