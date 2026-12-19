$ErrorActionPreference='Stop'
$stock=Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'llama'
$model=(Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf')
$old=$env:Path
Push-Location $PSScriptRoot
try{
 if((Get-Item $model).Length -ne 10740580128){throw 'Wrong model'}
 if(Get-Process llama-server,strata,capture -ErrorAction SilentlyContinue){throw 'Other engine in use'}
 if((Test-Path train) -or (Test-Path test)){throw 'Destination exists'}
 $env:Path="$stock;$old"
 & ".\capture.exe" $stock $model 1> capture.log 2> capture.err
 if($LASTEXITCODE){Get-Content capture.err -Tail 10;throw "Capture failed $LASTEXITCODE"}
 Get-Content capture.log -Tail 12
}finally{Pop-Location; $env:Path=$old}
