$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$source=Join-Path $root 'llama.cpp'
$imports=Join-Path $root 'build\imports'
if (!(Get-Command cl.exe -ErrorAction SilentlyContinue)) {
    $vswhere=Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (!$vs){throw 'Visual Studio x64 build tools are required'}
    Import-Module "$vs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
    Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments "-arch=x64 -host_arch=x64" | Out-Null
}
Push-Location $PSScriptRoot
try {
    & cl.exe /nologo /std:c++20 /O2 /MD /utf-8 /EHsc /W4 /DLLAMA_SHARED /DGGML_SHARED "/I$source\include" "/I$source\ggml\include" capture.cpp /link "/LIBPATH:$imports" llama.lib ggml.lib ggml-base.lib
    if($LASTEXITCODE){throw 'MSVC build failed'}
} finally {Pop-Location}
