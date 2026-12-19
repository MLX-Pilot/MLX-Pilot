#Requires -Version 7.2
param([ValidatePattern('^[a-z0-9_-]+$')][string]$Model='pair-stable',[ValidateSet('main','probe','quality')][string]$Suite)
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$exe=Join-Path $root 'bin\llama-server.exe'
$gguf=if($Model -eq 'dense'){(Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf')}else{(Get-Item -LiteralPath "$root/$Model.gguf").FullName}
if($Model -eq 'pair-stable' -and (Get-Item -LiteralPath $gguf).Length -ne 10743366496){throw 'GGUF incompleto.'}
if(Get-Process llama-server,strata,capture,llama-perplexity -ErrorAction SilentlyContinue){throw 'Descarregue o outro modelo antes de abrir este.'}
$port=18087
if($Suite){
    $out=(New-Item -Type Directory -Path "$root/$Model-$Suite").FullName
    $listener=[Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback,0)
    $listener.Start()
    $port=$listener.LocalEndpoint.Port
    $listener.Stop()
}
$url="http://127.0.0.1:$port"
$opts=@('--host','127.0.0.1','--port',$port,'--cors-origins',$url,'--no-agent','--ui',
    '-m',$gguf,'-a','muse','-c',4096,'-np',1,'--jinja','--no-mmproj','--temp',0,'--reasoning-effort','low',
    '-b',256,'-ub',128,'-fa','on','-t',6,'-tb',6,'--load-mode','none','--fit','off','--cache-ram',0,
    '-ngl',53,'-ot','^token_embd[.]weight$=CUDA0','-lv',4,'--perf')
if(!$Suite){
    Write-Host "Modelo experimental de texto. Abra $url após carregar e use Ctrl+C para encerrar."
    & $exe @opts
    if($LASTEXITCODE){throw "Falha no servidor ($LASTEXITCODE)"}
    return
}
$opts|ConvertTo-Json|Set-Content "$out/args.json"
$watch=[Diagnostics.Stopwatch]::StartNew()
$server=Start-Process -FilePath $exe -WorkingDirectory "$root/bin" -ArgumentList $opts -WindowStyle Hidden -PassThru -RedirectStandardOutput "$out/out.log" -RedirectStandardError "$out/server.log"
try{
    while($true){
        if($server.HasExited -or $watch.Elapsed.TotalSeconds -gt 90){Get-Content "$out/server.log" -Tail 8;throw 'Falha ao carregar'}
        try{if((Invoke-RestMethod "$url/health" -NoProxy -TimeoutSec 2).status -eq 'ok'){break}}catch{}
        Start-Sleep -Milliseconds 200
    }
    $watch.ElapsedMilliseconds|Set-Content "$out/startup-ms.txt"
    & "$root/../run.ps1" -Port $port -Effort low -Suite $Suite -Dest $out -Servers $server.Id
}finally{
    if(!$server.HasExited){$server.Kill();$server.WaitForExit()}
}
