param([Parameter(Mandatory)][ValidatePattern('^[a-z0-9_-]+$')][string]$Label,[string]$Suite="probe",[int]$Layers=-1,[int]$Threads=6,[int]$Fit=1024,[int]$Dflash=0,[switch]$Q8,[switch]$Ngram,[int]$Batch=512,[int]$Micro=256,[string]$Effort='low',[int]$Budget=-1,[string]$Spec='draft-dflash',[int]$TB=6,[switch]$NoMap,[double]$Pmin=0,[ValidateSet('IQ2_XS','IQ2_XXS','IQ2_M','Q2_K_XL')][string]$Quant,[switch]$EmbGPU)
$ErrorActionPreference='Stop'
$w=$PSScriptRoot;$data=$env:MLX_PILOT_DATA_DIR;$m=Get-Content "$w\weights.json" -Raw|ConvertFrom-Json; $dir=Join-Path $data 'models\muse-glimmer-1.5-30b-ud-q4_k_xl'; $gguf=Join-Path $dir $m.name;
$out=Join-Path $w $Label
if($Quant){
  if(Get-Process -Name llama-server,strata -ErrorAction SilentlyContinue){throw 'Another server is running'}
  $info=Get-Content "$w/small/$Quant.json" -Raw|ConvertFrom-Json
  $filename="Muse-Glimmer-1.5-30B-UD-$Quant.gguf"
  $gguf=Join-Path "$w\small\weights" $filename
  if(!(Test-Path -LiteralPath $gguf)){
    $gguf=Join-Path "$data\models\muse-glimmer-1.5-30b-ud-$($Quant.ToLowerInvariant())" $filename
  }
  if((Get-Item -LiteralPath $gguf).Length -ne $info.size){throw 'Invalid model size'}
  $out=Join-Path "$w/small" $Label
}
New-Item -ItemType Directory -Path $out|Out-Null
$listener=[Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback,0)
$listener.Start()
$port=$listener.LocalEndpoint.Port
$listener.Stop()
$opts=@('--host','127.0.0.1','--port',$port,'-m',$gguf,'-a','muse','--jinja','--no-mmproj','-c',4096,'-np',1,'-fa','on','-t',$Threads,'-tb',$TB,'--reasoning-effort',$Effort,'--cache-ram',0,'--no-ui','--cors-origins','http://127.0.0.1','-lv',4,'--perf','-b',$Batch,'-ub',$Micro)
if($EmbGPU){$opts+=@('-ot','^token_embd[.]weight$=CUDA0')}
if($Layers -lt 0){$opts+=@('--fit','on','--fit-target',$Fit)}else{$opts+=@('--fit','off','-ngl',$Layers)}
if($Dflash -gt 0){$opts+=@('-md',"$w\drafter\dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf",'--spec-type',$Spec,'--spec-draft-n-max',$Dflash,'-ngld','all')}
if($Ngram){$opts+=@('--spec-type','ngram-simple')}
if($NoMap){$opts+=@('--load-mode','none')}
if($Pmin -gt 0){$opts+=@('--spec-draft-p-min',$Pmin.ToString([Globalization.CultureInfo]::InvariantCulture))}
if($Q8){$opts+=@('-ctk','q8_0','-ctv','q8_0')}
if($Budget -ge 0){$opts+=@('--reasoning-budget',$Budget)}
$opts|ConvertTo-Json|Set-Content "$out/opts.json"
$sw=[Diagnostics.Stopwatch]::StartNew()
$server=Start-Process -FilePath "$w/llama/llama-server.exe" -WorkingDirectory "$w/llama" -ArgumentList $opts -WindowStyle Hidden -PassThru -RedirectStandardOutput "$out/out.log" -RedirectStandardError "$out/server.log"
try{
  while($true){
    if($server.HasExited -or $sw.Elapsed.TotalSeconds -gt 200){Get-Content "$out/server.log" -Tail 10;throw "$Label start failed"}
    try{if((Invoke-RestMethod "http://127.0.0.1:$port/health" -TimeoutSec 2 -NoProxy).status -eq 'ok'){break}}catch{}
    Start-Sleep -Milliseconds 250
  }
  $sw.ElapsedMilliseconds | Set-Content "$out/startup-ms.txt"
  Write-Output "$Label port $port, ready $($sw.ElapsedMilliseconds)ms"
  Select-String -Path "$out/server.log" -Pattern 'offloaded .*layers|CUDA0 model buffer|CPU_Mapped model buffer'|ForEach-Object Line
  & "$w/run.ps1" -Port $port -Effort $Effort -Suite $Suite -Dest $out -Servers $server.Id
}finally{
  if(!$server.HasExited){$server.Kill();$server.WaitForExit()}
}
