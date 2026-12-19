param(
 [Parameter(Mandatory)][string]$Runtime,
 [Parameter(Mandatory)][string]$Model,
 [Parameter(Mandatory)][string]$Dest
)
$ErrorActionPreference='Stop'
$Runtime=(Resolve-Path -LiteralPath $Runtime).Path
$Model=(Resolve-Path -LiteralPath $Model).Path
if(!(Test-Path -LiteralPath "$Runtime/llama.dll") -or !(Test-Path -LiteralPath "$Runtime/ggml.dll")){throw 'Missing runtime DLLs'}
foreach($src in (Import-Csv -LiteralPath "$PSScriptRoot/sources.csv")){
 if((Get-FileHash -LiteralPath "$PSScriptRoot/corpus/$($src.file)").Hash -ne $src.sha256){throw "Corpus mismatch $($src.file)"}
}
if(Get-Process llama-server,strata,capture -ErrorAction SilentlyContinue){throw 'Another model in use'}
$work=(New-Item -Path $Dest -ItemType Directory).FullName
$old=$env:Path
Push-Location -LiteralPath $work
try {
 $env:Path="$Runtime;$old"
 & "$PSScriptRoot/capture.exe" $Runtime $Model "$PSScriptRoot/corpus" 1> capture.log 2> capture.err
 if($LASTEXITCODE){Get-Content capture.err -Tail 10;throw "Z capture failed $LASTEXITCODE"}
 Get-Content capture.log -Tail 12
}finally{Pop-Location; $env:Path=$old}
