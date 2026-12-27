#Requires -Version 7.2
[CmdletBinding(DefaultParameterSetName='Run')]
param(
    [Parameter(Mandatory, ParameterSetName='Run')][scriptblock]$Run,
    [Parameter(Mandatory, ParameterSetName='Check')][switch]$CheckOnly,
    [string]$ExperimentalTrunk,
    [string]$SessionDir,
    [string]$Strata037Root,
    [string]$DFlashPack,
    [switch]$DisableLayerMajor,
    [switch]$CaptureWsp,
    [switch]$UntilStop,
    [ValidateSet(4096,8192,16384,32768,65536)][int]$ContextLength=4096
)
$ErrorActionPreference = 'Stop'
$base = $env:MLX_PILOT_DATA_DIR
$strata = "$base\strata"
$runtime = $strata
$release = '0.2.32'
$controlVersion = '0.1.82'
$version = '0.1.81'
$engineHash = '000f08a709a06f424ca7d95c344dd9a256d4401ce8906c526578620d87fed40e'
if ($Strata037Root) {
    $runtime = (Resolve-Path -LiteralPath $Strata037Root).Path
    $release = '0.2.37'
    $controlVersion = '0.1.89'
    $version = '0.1.89'
    $engineHash = '550129391014c53d14b43a15e3ba86286d2f1995c4a2b5a6b391b44e9f124755'
}
$control = "$runtime\control-v$release"
if ((Get-Content -Raw -LiteralPath "$control\VERSION").Trim() -ne $controlVersion) {
    throw 'Unexpected Strata Control version'
}
$components = "$runtime\components-v$release"
$engine = "$components\shapes\q4_lite\engine\$version-windows-x86_64-cuda-cuda13"
$launcher = (Resolve-Path "$PSScriptRoot\..\..\..\crates\daemon\src\strata_runtime\control_launcher.py").Path
$model = 'qwen4-35b-a3b-gsq-rco-q3_k'
$profile = "$strata\profiles\4d97b53f856e35f48c835663804152244b503d61a16f7385169021b35d053214-4096\strata-$model.json"
$hash = '3244FA6BCC23AA2E4CAE071B7EDD5389B473326D8D0B032C6B9EFFFAEDC8E004'
if ((Get-FileHash -LiteralPath $profile).Hash -ne $hash) { throw 'Manual profile changed. Review before running.' }
$prefs = Get-Content -Raw -LiteralPath $profile | ConvertFrom-Json
$pack = "$strata\data\packs\$model"
$prep = "$strata\data\models\qwen4-35b-a3b\prepared\GSQ-RCO-Q3_K"
$trunk = "$prep\trunk40-GSQ-RCO-Q3_K.gguf"
if ($ExperimentalTrunk) {
    $trunk = (Get-Item -LiteralPath $ExperimentalTrunk).FullName
}
$ple = "$base\models\qwen4-35b-a3b-q3_k\Qwen4-35B-A3B-ngram-Q8_0.gguf"
$experts = "$prep\expert-profile-40x256.bin"
$mtp = "$prep\mtp-rt-blk40"
$python = "$control\python\python.exe"
$weights = @($trunk,$ple,$experts,"$mtp\dense.bin","$mtp\experts.bin","$mtp\draft_vocab.bin","$pack\dense.bin")
$weights += (Get-ChildItem -LiteralPath "$pack\tokenizer" -File | Sort-Object Name).FullName
if ($DFlashPack) {
    $DFlashPack = (Resolve-Path -LiteralPath $DFlashPack).Path
    if ((Get-FileHash -LiteralPath $DFlashPack).Hash -ne '5998c27230a728413d0011a3f9522ea9f856b1ccd8d7f078c4a3335b62ff008b') {
        throw 'Unexpected Qwen4 DFlash2 Q4_0-selq4 pack'
    }
    $weights += $DFlashPack
}
foreach ($f in $weights + @($python,"$control\strata.py","$pack\tokenizer\tokenizer.json","$pack\tokenizer\chat_template.jinja")) {
    if ((Get-Item -LiteralPath $f).Length -eq 0) { throw "Empty file $f" }
}
if ((Get-Item $trunk).Length -ne 16127950144 -or (Get-Item $ple).Length -ne 21760487616) { throw 'Unexpected model size' }
if ((Get-FileHash -LiteralPath "$engine\strata.exe").Hash -ne $engineHash) { throw 'Unexpected engine binary' }

# Reuse the already prepared files. Mirror Control setup.py (Qwen4 GGUF) without invoking setup.
$lab = if ($SessionDir) { [IO.Path]::GetFullPath($SessionDir) } else { Join-Path $PSScriptRoot ([guid]::NewGuid().ToString('N')) }
if (Test-Path -LiteralPath $lab) { throw "Session directory already exists: $lab" }
$cfg = @{
    exe="$engine\strata.exe"; cwd=$lab; lib_dirs=@($engine); arch='qwen4exp_q4_lite'
    model_name=$model; tokenizer="$pack\tokenizer"; log="$lab\engine.log"
    host='127.0.0.1'; open_browser=$false; effort='off'; thinking='off'; ui_thinking_written='off'
    drafting=$prefs.drafting; mtp=$prefs.mtp; qwen4_mtp_mode=$prefs.qwen4_mtp_mode
    qwen4_mtp=$mtp; qwen4_mtp_spec=3; qwen4_ple='default'
    args=@('--pack',$pack,'--native',$trunk,'--native-dense-gguf',$trunk,'--ple-gguf',$ple,
        '--expert-profile',$experts,'--expert-cache','auto','--prefill','4096','--vram-reserve-mib','512',
        '--kv','int8','--spec','2','--max-context',[string]$ContextLength)
    # User flags override generated defaults. Match engine-builder's disable_parking().
    user_args=($prefs.user_args + @('--conversation-cache-mib','0'))
}
$draftFlags = @("--mtp $mtp",'--spec 3','--spec-min-p 0.5')
if ($DFlashPack) {
    $cfg.drafting = 'dflash2'
    $cfg.user_args += @('--draft-model',$DFlashPack,'--mtp-draft-vocab',"$mtp\draft_vocab.bin",
        '--spec','6','--draft-conf','0.35','--draft-tap','block-input')
    $draftFlags = @('--draft dflash2',"--draft-model $DFlashPack",'--draft-fallback none',
        "--mtp-draft-vocab $mtp\draft_vocab.bin",'--spec 6','--draft-conf 0.35','--draft-tap block-input')
}
if ($DisableLayerMajor) {
    $cfg.env = @{ STRATA_PREFILL_LAYER_MAJOR='0' }
}
if ($UntilStop) {
    $cfg.answer_room = $false
    $cfg.reasoning_budget_tokens = 0
}
$cfg.args_written = $cfg.args
if ($CheckOnly) {
    $cfg | ConvertTo-Json -Depth 5
    return
}

if (Get-Process -Name strata,llama-server -ErrorAction SilentlyContinue) { throw 'Another inference server is running.' }
$listener = [Net.Sockets.TcpListener]::new([ipaddress]::Loopback,0)
try { $listener.Start(); $port = $listener.LocalEndpoint.Port } finally { $listener.Stop() }
$url = "http://127.0.0.1:$port"
$cfg.port = $port
$null = New-Item -ItemType Directory -Path "$lab\tmp" -Force
$cfg | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$lab\profile.json" -Encoding utf8NoBOM
$key = [guid]::NewGuid().ToString('N')
$http = @{ NoProxy=$true; MaximumRedirection=0; TimeoutSec=15; Headers=@{Authorization="Bearer $key"; Accept='application/json'} }
$info = [Diagnostics.ProcessStartInfo]::new($python)
$info.WorkingDirectory = $lab
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardOutput = $true
$info.RedirectStandardError = $true
$info.Environment.Clear()
foreach ($name in 'SystemRoot','WINDIR','SystemDrive','ComSpec','ProgramFiles','ProgramFiles(x86)','ProgramW6432','CUDA_PATH') {
    $value = [Environment]::GetEnvironmentVariable($name)
    if ($value) { $info.Environment[$name] = $value }
}
$settings = @{
    PATH="$engine;$env:SystemRoot\System32;$env:SystemRoot"; TEMP="$lab\tmp"; TMP="$lab\tmp"
    STRATA_HOME=$lab; STRATA_INSTALL_DIR=$lab; STRATA_RUNTIME_DIR="$lab\run"; STRATA_PROFILE_DIR="$lab\profiles"
    STRATA_STATE_DIR="$lab\state"; STRATA_CONNECTION_DIR="$lab\connections"; STRATA_DATA_DIR="$lab\data"
    STRATA_COMPONENTS_DIR=$components; STRATA_CONTROL_INSTALL='1'; STRATA_NEED_ENGINE='1'
    STRATA_UPDATE_FEED="$runtime\feed-v$release"; STRATA_API_KEY=$key
    MLX_STRATA_FEED_URL="https://github.com/Niko1221/Strata/releases/download/v$release/strata-feed.json"
    HOME=$lab; USERPROFILE=$lab; APPDATA="$lab\config"; LOCALAPPDATA="$lab\local"
    XDG_CONFIG_HOME="$lab\config"; XDG_DATA_HOME="$lab\local"; XDG_CACHE_HOME="$lab\cache"
}
foreach ($entry in $settings.GetEnumerator()) { $info.Environment[$entry.Key] = $entry.Value }
if ($CaptureWsp) {
    $info.Environment['STRATA_TAP_FILE'] = "$lab\states.bin"
    $info.Environment['STRATA_TAP_LAYERS'] = '2,3,6,7,10,11,14,15,18,19,22,23,26,27,30,31,34,35'
    $info.Environment['STRATA_DUMP_FIRST_LOGITS'] = "$lab\logits"
}
foreach ($arg in @('-E','-s','-u','-B','-P','-c',(Get-Content $launcher -Raw),"$control\strata.py",
    'serve','--profile',"$lab\profile.json",'--host','127.0.0.1','--port',$port,'--parallel','1',
    '--max-queue','4','--queue-timeout','60','--offline','--shutdown-timeout','10',
    '--output','jsonl','--ready-file',"$lab\ready.json")) {
    $info.ArgumentList.Add([string]$arg)
}
$oldKey = $env:STRATA_API_KEY
$locks = @()
$server = $null
$connected = $false
Write-Host "Strata session: $lab"
try {
    foreach ($path in $weights) { $locks += [IO.File]::OpenRead($path) }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $server = [Diagnostics.Process]::Start($info)
    $stdout = $server.StandardOutput.ReadToEndAsync()
    $stderr = $server.StandardError.ReadToEndAsync()
    while (!(Test-Path -LiteralPath "$lab\ready.json")) {
        if ($server.HasExited) { throw "Control exited $($server.ExitCode). Check $lab\stderr.log and $lab\stdout.log" }
        if ($timer.Elapsed.TotalSeconds -gt 300) { throw 'Server startup timed out' }
        Start-Sleep -Milliseconds 250
    }
    $startupMs = $timer.ElapsedMilliseconds
    $ready = Get-Content -Raw -LiteralPath "$lab\ready.json" | ConvertFrom-Json
    if ($ready.pid -ne $server.Id -or $ready.bound_host -ne '127.0.0.1' -or $ready.bound_port -ne $port) { throw 'Unexpected server identity' }
    $m = (Invoke-RestMethod @http -Uri "$url/v1/models").data[0]
    if ($m.id -ne $model -or $m.context_length -ne $ContextLength) { throw 'Unexpected model or context' }
    $connected = $true
    $metrics = (Invoke-RestMethod @http -Uri "$url/metrics").engine
    $active = @(Get-CimInstance Win32_Process -Filter "Name='strata.exe'" | Where-Object { $_.ExecutablePath -eq $cfg.exe })
    if ($active.Count -ne 1) { throw 'Ambiguous Strata process' }
    $cmd = $active[0].CommandLine.Replace('"','')
    @{
        startupMs=$startupMs; release=$release; engine=$metrics; command=$cmd
        profileSHA256=$hash; engineSHA256=$engineHash
        files=@(Get-Item -LiteralPath $weights | Select-Object FullName,Length,LastWriteTimeUtc)
    } | ConvertTo-Json -Depth 8 | Set-Content "$lab\session.json"
    if ($metrics.version -ne $version) { throw 'Unexpected running engine version' }
    if ($metrics.drafting -ne $cfg.drafting) { throw "Control did not activate $($cfg.drafting)" }
    $flags = @('--kv int8',"--max-context $ContextLength",'--prefill 1024','--vram-reserve-mib 1024',
        '--conversation-cache-mib 0',"--native $trunk","--native-dense-gguf $trunk","--ple-gguf $ple","--pack $pack")
    foreach ($flag in $flags + $draftFlags) {
        if (!(" $cmd ").Contains(" $flag ")) { throw "Missing $flag. Check $lab\session.json" }
    }
    $env:STRATA_API_KEY = $key
    & $Run $url $model $port $lab
    $after = (Invoke-RestMethod @http -Uri "$url/metrics").engine
    $after | ConvertTo-Json -Depth 8 | Set-Content "$lab\after.json"
    if ($after.gen -ne $metrics.gen) { throw 'Engine restarted during test' }
} finally {
    $env:STRATA_API_KEY = $oldKey
    try {
        if ($server) {
            if ($connected -and !$server.HasExited) {
                try { $null = Invoke-RestMethod @http -Uri "$url/v1/unload" -Method Post -Body '{}' -ContentType 'application/json' } catch { Write-Warning 'Unload failed. Stopping the session tree.' }
            }
            if (!$server.HasExited) { $server.Kill($true) }
            $server.WaitForExit()
            $server.Dispose()
            $stdout.GetAwaiter().GetResult().Replace($key,'[redacted]') | Set-Content "$lab\stdout.log"
            $stderr.GetAwaiter().GetResult().Replace($key,'[redacted]') | Set-Content "$lab\stderr.log"
        }
    } finally {
        foreach ($handle in $locks) { $handle.Dispose() }
        if ((Get-FileHash -LiteralPath $profile).Hash -ne $hash) { throw 'Manual profile changed during test' }
    }
}
