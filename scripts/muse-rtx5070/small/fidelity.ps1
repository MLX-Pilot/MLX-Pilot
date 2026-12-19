$ErrorActionPreference='Stop'
$w=Split-Path $PSScriptRoot
$folder=Join-Path $PSScriptRoot 'fidelity'
$weights=Join-Path $PSScriptRoot 'weights'
if(Get-Process llama-server,strata,llama-perplexity -ErrorAction SilentlyContinue){throw 'Another engine is using the GPU'}
New-Item -ItemType Directory -Path $folder|Out-Null
$revision='bb6b487f89cffbb354cc9cd4c185004fef74f0e1'
$docs=git -C "$w\..\.." show ($revision+':README.pt-BR.md')
if($LASTEXITCODE){throw 'Missing docs'}
$code=git -C "$w\..\.." show ($revision+':crates/hardware-fit/src/lib.rs')
if($LASTEXITCODE){throw 'Missing source'}
$builder=[Text.StringBuilder]::new()
for($i=0;$i -lt 10;$i++){
  foreach($corpus in ($docs,$code)){
    $start=25*$i
    $null=$builder.Append(($corpus[$start..($start+24)] -join "`n")+"`n`n")
  }
}
$file="$folder\corpus.txt"
[IO.File]::WriteAllText($file,$builder.ToString())
(Get-FileHash $file).Hash|Set-Content "$folder\sha256.txt"
$base="$folder\base.bin"
$exe="$w\llama\llama-perplexity.exe"
foreach($variant in 'Q4_K_XL','IQ2_XS','IQ2_XXS'){
  $model=if($variant -eq 'Q4_K_XL'){(Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-q4_k_xl\Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf')}else{"$weights\Muse-Glimmer-1.5-30B-UD-$variant.gguf"}
  if(!(Test-Path -LiteralPath $model)){
    $model=Join-Path "$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-$($variant.ToLowerInvariant())" "Muse-Glimmer-1.5-30B-UD-$variant.gguf"
  }
  $opts=@('-m',$model,'--fit','off','-ngl',31,'--load-mode','none','-fa','on','-b',512,'-ub',128,'-c',512,'-np',1,'-t',6,'-tb',6,'--chunks',8,'--no-escape','--kl-divergence-base',$base)
  if($variant -eq 'Q4_K_XL'){$opts+=@('-f',$file)}else{$opts+=@('--kl-divergence')}
  $opts|ConvertTo-Json|Set-Content "$folder/$variant.json"
  & $exe @opts *> "$folder/$variant.log"
  if($LASTEXITCODE){Get-Content "$folder/$variant.log" -Tail 8;throw "Failure $variant"}
  Get-Content "$folder/$variant.log" -Tail 4
}
