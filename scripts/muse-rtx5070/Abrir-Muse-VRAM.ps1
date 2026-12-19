# Perfil de texto para a RTX 5070 de 12 GB. Encerre com Ctrl+C.
$ErrorActionPreference='Stop'
$exe=Join-Path $PSScriptRoot 'llama\llama-server.exe'
$gguf=(Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf')
if((Get-Item -LiteralPath $gguf).Length -ne 10740580128){throw 'Tamanho inesperado do GGUF. Confira a instalação do modelo.'}
if(Get-Process llama-server,strata -ErrorAction SilentlyContinue){throw 'Descarregue o outro modelo local antes de abrir o Muse.'}
$free=nvidia-smi.exe -i 0 --query-gpu=memory.free --format=csv,noheader,nounits
if($LASTEXITCODE -ne 0){throw 'Não foi possível consultar a GPU NVIDIA.'}
if([int]$free -lt 10800){Write-Warning "Há $free MiB de VRAM livre. O perfil medido usou cerca de 10.594 MiB. Se ficar lento, encerre outros aplicativos que usam a GPU e reinicie o Muse."}
$opts=@(
    '--host','127.0.0.1','--port',18086,'--cors-origins','http://127.0.0.1:18086','--no-agent','--ui',
    '-m',$gguf,'-a','muse','-c',4096,'-np',1,'--jinja','--no-mmproj','--temp',0,'--reasoning-effort','low',
    '-b',256,'-ub',128,'-fa','on','-t',6,'-tb',6,'--load-mode','none','--fit','off','--cache-ram',0,
    '-ngl',53,'-ot','^token_embd[.]weight$=CUDA0','-lv',4,'--perf'
)
Write-Host 'Após o carregamento, abra http://127.0.0.1:18086 no navegador. Encerre com Ctrl+C.'
& $exe @opts
if($LASTEXITCODE -ne 0){throw "O llama-server encerrou com código $LASTEXITCODE."}
