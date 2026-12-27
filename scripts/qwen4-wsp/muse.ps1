#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Dest)
$ErrorActionPreference = 'Stop'
if (![IO.Path]::IsPathFullyQualified($Dest)) { throw 'Dest must be an absolute path' }
$requests = Get-Content -LiteralPath "$Dest\requests.json" -Raw | ConvertFrom-Json -NoEnumerate
if ($requests -isnot [array] -or !$requests.Count) { throw 'Expected a nonempty request list' }
$seen = @{}
foreach ($item in $requests) {
    $id = $item.id
    if ($id -isnot [string] -or $id -cnotmatch '^[a-z0-9_-]+\z' -or $seen[$id] -or
        $item.effort -cne 'low' -or $item.external -isnot [bool] -or
        (!$item.external -and $id -notin 'check','main') -or
        ($item.external -and !(Test-Path -LiteralPath "$Dest\$id.json" -PathType Leaf))) { throw 'Invalid Muse request' }
    $seen[$id] = $true
    if ((Test-Path -LiteralPath "$Dest\$id.jsonl") -or (Test-Path -LiteralPath "$Dest\$id.log")) { throw "Existing run: $id" }
}
if (Get-Process -Name llama-server,strata -ErrorAction SilentlyContinue) { throw 'Another inference server is running' }
$repo = (Resolve-Path "$PSScriptRoot\..\..").Path
$client = (Resolve-Path "$repo\target\debug\compare-muse.exe").Path
$llama = "$repo\output\glimmer15\llama"
$exe = "$llama\llama-server.exe"
$meta = Get-Content -LiteralPath "$PSScriptRoot\..\muse-rtx5070\small\IQ2_XXS.json" -Raw | ConvertFrom-Json
$gguf = Join-Path $env:MLX_PILOT_DATA_DIR "models\muse-glimmer-1.5-30b-ud-iq2_xxs\$($meta.rfilename)"
if ((Get-Item -LiteralPath $gguf).Length -ne $meta.size -or (Get-FileHash -LiteralPath $gguf).Hash -ne $meta.sha) {
    throw 'Unexpected Muse IQ2_XXS model'
}
if ((Get-FileHash -LiteralPath $exe).Hash -ne 'D99C83A6EF0DB69C7B3B6CC9B3938BBD3285185DCAEA9E1EB610BEC6D9920BDD' -or
    (Get-FileHash -LiteralPath "$llama\llama-server-impl.dll").Hash -ne '14915D90837F99B615B2AB402D8CDEC4DF52DC8CEE6B2159DB418C186D75A8F8') {
    throw 'Expected llama-server b13514 for Windows CUDA 13.5'
}
$listener = [Net.Sockets.TcpListener]::new([ipaddress]::Loopback,0)
try { $listener.Start(); $port = $listener.LocalEndpoint.Port } finally { $listener.Stop() }
$url = "http://127.0.0.1:$port"
$opts = @(
    '--host','127.0.0.1','--port',$port,'--cors-origins',$url,'--no-agent','--no-ui',
    '-m',"`"$gguf`"",'-a','muse','-c',4096,'-np',1,'--jinja','--no-mmproj','--temp',0,'--reasoning-effort','low',
    '-b',256,'-ub',128,'-fa','on','-t',6,'-tb',6,'--load-mode','none','--fit','off','--cache-ram',0,
    '-ngl',53,'-ot','^token_embd[.]weight$=CUDA0','-lv',4,'--perf'
)
$log = "$Dest\muse-server.log"
$timer = [Diagnostics.Stopwatch]::StartNew()
$server = Start-Process -FilePath $exe -WorkingDirectory $llama -ArgumentList $opts -WindowStyle Hidden -PassThru `
    -RedirectStandardOutput "$Dest\muse-stdout.log" -RedirectStandardError $log
try {
    while ($true) {
        if ($server.HasExited -or $timer.Elapsed.TotalSeconds -gt 240) { throw "Muse failed to start. See $log" }
        try {
            if ((Invoke-RestMethod "$url/health" -NoProxy -TimeoutSec 2 -MaximumRedirection 0).status -eq 'ok') { break }
        } catch { Start-Sleep -Milliseconds 250 }
    }
    $listener = @(Get-NetTCPConnection -LocalPort $port -State Listen)
    if ($listener.Count -ne 1 -or $listener[0].LocalAddress -ne '127.0.0.1' -or $listener[0].OwningProcess -ne $server.Id) {
        throw 'Unexpected Muse listener'
    }
    $startup = Get-Content -LiteralPath $log -Raw
    if ($startup -notmatch 'build 13514 \(d01252fb5\)' -or $startup -notmatch 'offloaded 53/53 layers to GPU') {
        throw "Unexpected Muse runtime or offload. See $log"
    }
    foreach ($item in $requests) {
        $id = $item.id
        $plan = if ($item.external) { "@$Dest\$id.json" } else { $id }
        & $client $port low $plan "$Dest\$id.jsonl" > "$Dest\$id.log"
        if ($LASTEXITCODE -or $server.HasExited) { throw "Failed $id" }
    }
} finally {
    if (!$server.HasExited) { $server.Kill($true); $server.WaitForExit() }
    $server.Dispose()
}
