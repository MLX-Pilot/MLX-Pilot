# Configuração local testada em 4K na RTX 5070. Encerre com Ctrl+C.
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'llama\llama-server.exe'
$gguf = (Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-q4_k_xl\Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf')
$draft = Join-Path $PSScriptRoot 'drafter\dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf'
if(Get-Process -Name 'strata','llama-server' -ErrorAction SilentlyContinue) { throw 'Descarregue o outro modelo local antes de iniciar o Muse.' }
$opts=@(
    '--host','127.0.0.1','--port',18085,'--cors-origins','http://127.0.0.1:18085','--no-agent','--ui',
    '-m',$gguf,'-a','muse','-c',4096,'-np',1,'--jinja','--no-mmproj','--temp',0,'--reasoning-effort','low',
    '-b',512,'-ub',256,'-fa','on','-t',6,'-tb',6,'--load-mode','none','--fit','off','--cache-ram',0,
    '-ngl',31,'-md',$draft,'-ngld','all','--spec-type','draft-dflash','--spec-draft-n-max',15,'--spec-draft-p-min','0.4'
)
Write-Host 'Após o carregamento, abra http://127.0.0.1:18085 no navegador. Encerre com Ctrl+C.'
& $exe @opts
if($LASTEXITCODE -ne 0){throw "O llama-server encerrou com código $LASTEXITCODE."}
