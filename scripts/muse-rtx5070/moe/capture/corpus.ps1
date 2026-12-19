$ErrorActionPreference='Stop'
$commit='bb6b487f89cffbb354cc9cd4c185004fef74f0e1'
$files=@('docs/local-runtime-doctor.pt-BR.md','docs/plugin-platform.pt-BR.md','docs/channel-bridge-protocol-v1.pt-BR.md',
        'docs/agent_architecture.md','docs/ooda-runtime.md','crates/core/src/lib.rs','crates/providers/llamacpp/src/lib.rs',
        'crates/daemon/src/runtime_doctor.rs','docs/brand-identity.pt-BR.md','crates/daemon/src/lib.rs')
$folder=Join-Path $PSScriptRoot 'corpus'
New-Item -Path $folder -ItemType Directory -Force | Out-Null
$manifest=for($i=0;$i -lt $files.Count;$i++){
  $src=$files[$i]
  $file=if($i -lt 8){"train-$i.txt"}else{"test-$($i-8).txt"}
  $out=Join-Path $folder $file
  git -C $PSScriptRoot show ($commit+':'+$src) > $out
  if($LASTEXITCODE){throw "Missing $src"}
  [pscustomobject]@{file=$file;path=$src;commit=$commit;sha256=(Get-FileHash $out).Hash}
}
$manifest | Export-Csv -LiteralPath "$PSScriptRoot/sources.csv"
