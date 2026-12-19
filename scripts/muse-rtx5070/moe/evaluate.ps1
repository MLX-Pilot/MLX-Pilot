param([Parameter(Mandatory)][ValidatePattern('^[a-z0-9_-]+$')][string[]]$Variants,[ValidateSet('eval','holdout')][string]$Set='eval')
$ErrorActionPreference='Stop'
$folder=Join-Path $PSScriptRoot $Set
$root=$PSScriptRoot
$file=Join-Path $folder 'corpus.txt'
$sha=if($Set -eq 'holdout'){'E9D536DD3300F8F22E9D6E614D81430907DC7B4E54102000F68F6375D65ABD76'}else{'DE091EC6459E8754E13925D4399DF9AB6DA107E5F72FF25DA4486C3AD6B0DB34'}
if((Get-FileHash $file).Hash -ne $sha){throw 'Corpus hash'}
$base=Join-Path $folder 'logits.bin'
if(!(Test-Path $folder)){New-Item -Type Directory -Path $folder|Out-Null}
foreach($v in $Variants){
 if(Get-Process llama-server,strata,capture,llama-perplexity -ErrorAction SilentlyContinue){throw 'GPU busy'}
 $dense=$v -eq 'dense'
 $fileName=if($dense){(Join-Path $env:MLX_PILOT_DATA_DIR 'models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf')}else{(Get-Item "$root/$v.gguf").FullName}
 if((Test-Path "$folder/$v.log") -or ((Test-Path $base) -eq $dense)){throw 'Output exists or missing baseline'}
 $ops=@('-m',$fileName,'-ngl',53,'--fit','off','--load-mode','none','-ot','^token_embd[.]weight$=CUDA0','-c',512,'-b',512,'-ub',128,'-np',1,'-fa','on','-t',6,'-tb',6,'--chunks',8,'--no-escape','--kl-divergence-base',$base)
 if($dense){$ops+=@('-f',$file)}else{$ops+=@('--kl-divergence')}
 $ops|ConvertTo-Json|Set-Content "$folder/$v.json"
 & "$root/bin/llama-perplexity.exe" @ops *> "$folder/$v.log"
 if($LASTEXITCODE -or !(Select-String -Path "$folder/$v.log" -Pattern 'over 8 chunks' -Quiet)){Get-Content "$folder/$v.log" -Tail 6;throw "PPL $v failed"}
 Write-Output $v
 Select-String -Path "$folder/$v.log" -Pattern 'Same top p:|Mean    KLD|Mean PPL\(Q\)/PPL|Final estimate|Mean PPL\(base'|ForEach-Object Line
}
