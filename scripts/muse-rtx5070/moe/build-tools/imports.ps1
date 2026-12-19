param([switch]$Force)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
$original = Join-Path (Split-Path $root) 'llama'
$imports = Join-Path $root 'build\imports'
New-Item -ItemType Directory -Force -Path $imports | Out-Null

if (!(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs) { throw "Visual Studio x64 build tools are required." }
    Import-Module "$vs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64 -no_logo'
}
if ($env:VSCMD_ARG_TGT_ARCH -ne 'x64') { throw 'Expected x64 compiler.' }

function Get-DllExports([string]$File) {
    $output = dumpbin.exe /nologo /exports $File
    if ($LASTEXITCODE) { throw "dumpbin failed on $File" }
    $symbols = @($output | ForEach-Object {
        if ($_ -match '^\s*\d+\s+[0-9A-F]+\s+[0-9A-F]{8}\s+(\S+)') { $Matches[1] }
    })
    if (!$symbols.Count -or !($output -match "^\s*$($symbols.Count) number of names")) { throw "Incomplete exports: $File" }
    return $symbols
}

foreach ($name in 'ggml','ggml-base','llama') {
    $dll = Get-Item -LiteralPath "$original\$name.dll"
    $lib = "$imports\$name.lib"
    if (!$Force -and (Test-Path $lib) -and (Get-Item $lib).LastWriteTimeUtc -gt $dll.LastWriteTimeUtc) { continue }
    $syms = Get-DllExports $dll.FullName
    @("LIBRARY $name.dll","EXPORTS") + $syms | Set-Content -LiteralPath "$imports\$name.def" -Encoding ascii
    lib.exe /nologo /machine:x64 "/def:$imports\$name.def" "/out:$lib"
    if ($LASTEXITCODE) { throw "Failed to generate $lib" }
}
