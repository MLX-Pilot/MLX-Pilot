# Variante CUDA do MLX Pilot

[English](README.md)

Este componente é opcional. O daemon oficial e a instalação Strata do usuário permanecem separados. A compilação de distribuição usa MSVC e CUDA. A compilação de kernels em uso normal usa o código Rust, NVRTC e as bibliotecas locais do kit, sem Node.js, nvcc ou MSVC no computador de destino.

## Reproduzir o kit x64

Usar PowerShell 7 em um terminal x64 de desenvolvimento Visual Studio 2022. Versões validadas de MSVC 14.44, CMake 4.2.3, Ninja 1.13.2 e CUDA 13.0.2. As ferramentas devem estar no PATH. Definir CUDA_PATH para o toolkit com nvcc 13.0.88, nvvm, crt, cccl, cudart, NVRTC e cuBLAS. Os pacotes [redistribuíveis NVIDIA](https://developer.download.nvidia.com/compute/cuda/redist/redistrib_13.0.2.json) permitem conferir as versões e os SHA-256.

Partir da pasta deste README e abrir um diretório temporário novo fora de qualquer repositório Git. Definir STRATA_COMPONENT para a pasta local autenticada do componente oficial q4_lite 0.1.89 Windows x64 cuda13. O kit usa as duas DLLs cuBLAS e o tamanho de janela de verificação de 128 linhas desse componente. O BUILD.json oficial identifica a revisão eeafb7efee3c. O kit compila o código da [tag v0.2.37](https://github.com/Niko1221/Strata/tree/7c98495a367b22cd968bb46f0a474058dbaf377b) com o patch local para sm_120. A soma do arquivo tar foi calculada com Git 2.52.0 para Windows e finais de linha LF.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$native = (Get-Location).Path
$base = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("pilot-kit-" + [guid]::NewGuid()))
Set-Location $base.FullName
$component = Get-Content "$env:STRATA_COMPONENT\BUILD.json" -Raw | ConvertFrom-Json
if ($component.version -ne '0.1.89' -or $component.commit -ne 'eeafb7efee3c' -or $component.cuda -ne '13.0' -or $component.verify_max_t -ne 128) { throw "Componente inesperado" }
$rev = "7c98495a367b22cd968bb46f0a474058dbaf377b"
git clone --bare --depth 1 --branch v0.2.37 https://github.com/Niko1221/Strata.git upstream.git
if ((git -C upstream.git rev-parse HEAD) -ne $rev) { throw "Tag do Strata alterada" }
git -C upstream.git -c core.autocrlf=false archive -o "$($base.FullName)\source.tar" $rev -- engine LICENSE
if ((Get-FileHash .\source.tar).Hash -ne "A13F7B00CC702E2EB874DD04BA904FD86B2551C12D197012D98C31E0C0EFF8B3") { throw "Arquivo fonte diferente da revisão auditada" }
New-Item -ItemType Directory -Path source,kit,kit\licenses
tar -xf source.tar -C source
git -C source -c core.autocrlf=false apply --check "$native\strata.patch"
git -C source -c core.autocrlf=false apply "$native\strata.patch"
# Dentro de outro repositório, git apply pode pular os três arquivos e ainda retornar sucesso.
if (!(Select-String -Quiet -SimpleMatch 'mlx_pilot::load()' source\engine\src\program\generate.cpp) -or
    !(Select-String -Quiet -SimpleMatch 'mlx_pilot::down(' source\engine\src\kernels\cuda\iq_kernels.cu) -or
    !(Select-String -Quiet -SimpleMatch 'MLX_PILOT_Q3' source\engine\cmake\strata_gpu_engine.cmake)) { throw "Patch do MLX Pilot ausente ou incompleto" }
Copy-Item "$native\mlx_pilot.hpp" source\engine\include\strata\kernels
Copy-Item "$native\mlx_pilot.cpp" source\engine\src\kernels
cmake -S source\engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_CUDA_ARCHITECTURES=120-real -DSTRATA_GEOMETRY=q4_lite -DSTRATA_ENABLE_CUDA=ON -DSTRATA_NATIVE_EXPERTS=ON -DSTRATA_BUILD_TESTS=OFF -DSTRATA_PORTABLE=ON -DSTRATA_Q6K_EXPERTS=ON "-DCUDAToolkit_ROOT=$env:CUDA_PATH" -DCMAKE_CUDA_RUNTIME_LIBRARY=Shared -DSTRATA_WINDOW_MAX_T=128
cmake --build build --target strata -j 6
Copy-Item build\strata.exe kit
foreach ($name in 'cudart64_13.dll','nvrtc64_130_0.dll','nvrtc-builtins64_130.dll') {
    Copy-Item -LiteralPath "$env:CUDA_PATH\bin\x64\$name" -Destination kit
}
foreach ($name in 'cublas64_13.dll','cublasLt64_13.dll') {
    Copy-Item -LiteralPath "$env:STRATA_COMPONENT\$name" -Destination kit
}
Copy-Item "$env:STRATA_COMPONENT\licenses\*.txt" kit\licenses
Copy-Item source\LICENSE kit\licenses\Strata-MIT.txt
$env:MLX_ENGINE_KIT = (Resolve-Path .\kit).Path
if ((.\kit\strata.exe --version) -ne 'strata 0.1.89') { throw "Versão do executor incorreta" }
if ((.\kit\strata.exe --geometry) -ne 'q4_lite') { throw "Geometria incorreta" }
```

Conservar também os arquivos de licença dos redistribuíveis cuda_cudart, cuda_nvrtc e libcublas em kit\licenses. Revisar os termos para cada versão antes de distribuir. Ao compilar o aplicativo no mesmo terminal, o build.rs exige a marca de compatibilidade da versão no executor e fixa os hashes do kit definido em MLX_ENGINE_KIT. A marca evita empacotar por engano o kit antigo. A verificação de origem depende da revisão das fontes e da cadeia de compilação. A geração do link MSVC pode incluir dados específicos da máquina, por isso recalcular os hashes em cada distribuição.

## Operação e prova de uso

O módulo fica vinculado à sessão antes da captura de grafos CUDA. A ausência de MLX_PILOT_CUBIN mantém o despacho normal. Uma seleção explícita exige caminho local absoluto de um binário CUDA validado pelo chamador. O loader verifica cabeçalho, arquitetura, ABI e símbolos e termina com erro em caso de divergência. O chamador deve restringir o módulo ao conteúdo autenticado da construção local e protegê-lo de troca durante o carregamento. Nunca apontar para um arquivo recebido de terceiros.

A especialização cobre a projeção down em Q3_K com linha de 220 bytes, 512 entradas Q8_1, 2.048 saídas FP32 e sem transformação adicional. Há dois pontos de despacho em `native_expert_grouped`, um para o modo 8 ativado em sm_120 e outro para o caminho CUDA usado quando a grade percorre grupos em passos. A auditoria seleciona a referência correspondente a cada caminho. Cada meia warp lê dois blocos Q3_K por linha, reutiliza os pesos entre entradas do grupo e conserva a ordem de redução da implementação de referência. O restante do grafo segue o mesmo motor.

Nas duas variantes, MLX_THREADS vale 128 ou 256. O Rust passa a fonte q3_down.cu para NVRTC com `--gpu-architecture=sm_120 --std=c++17 -DMLX_THREADS=128` ou `256`. Em Windows, carregar nvrtc-builtins64_130.dll antes de nvrtc64_130_0.dll. O CUBIN tem os símbolos mlx_q3_down, mlx_abi e mlx_count. Com MLX_PILOT_AUDIT=1 o motor primeiro escreve a referência nativa no mesmo stream e compara bit a bit cada elemento antes de substituí-lo. Divergência ou valor não finito reprova a execução.

O prefixo `[mlx-engine]` identifica logs em stderr. O contador cumulativo `down` soma entradas de especialistas realmente processadas na GPU, incluindo replays de grafos. `audited` conta elementos FP32 comparados. `mismatches` registra divergências. Na auditoria, exigir `audited == 2048 × down`. Em ambos os modos exigir delta positivo de `down` e zero divergências. Uma linha de carregamento isolada não comprova execução.

## Teste unitário na GPU

Após gerar cada CUBIN local, compilar test_q3.cpp e mlx_pilot.cpp no terminal de desenvolvimento x64 com o mesmo toolkit. Usar como diretório atual a raiz temporária acima. Definir MLX_PILOT_CUBIN para um dos dois módulos gerados pelo próprio construtor e repetir o teste para o outro.

```powershell
$env:PATH = "$env:MLX_ENGINE_KIT;$env:PATH"
cl /nologo /MT /O2 /std:c++17 /arch:AVX2 /EHsc /Isource\engine\include "/I$env:CUDA_PATH\include" "$native\test_q3.cpp" "$native\mlx_pilot.cpp" /Fe:test_q3.exe /link "/LIBPATH:$env:CUDA_PATH\lib\x64" cuda.lib cudart.lib
$env:MLX_PILOT_AUDIT = '1'
$log = .\test_q3.exe 2>&1
$status = $LASTEXITCODE
$log
if ($status -or -not ($log -match 'down=288 audited=589824 mismatches=0') -or -not ($log -match 'fp64_max_abs=')) { throw 'Falha de execução ou paridade Q3_K' }
Remove-Item Env:MLX_PILOT_AUDIT,Env:MLX_PILOT_CUBIN
```

Cada módulo deve concluir 32 replays CUDA Graph, um por semente, com grupos de 1, 0, 2 e 6 entradas. São 288 entradas de especialistas e 589.824 elementos FP32 por módulo. As três entradas originais por semente permanecem idênticas. O grupo de seis cruza o limite de quatro ativações por vez. Os vetores exercitam ativações e pesos zerados, pesos de −4 a +3, escalas inteiras −32 e +31 e escalas FP16 de zero, mínimo subnormal, mínimo normal, um e extremos finitos positivo e negativo. Verificar a integridade de todos os buffers de entrada e de três linhas sentinela na saída, incluindo um destino não usado.

A referência escalar em CPU decodifica os pesos separadamente e exige igualdade bit a bit com a redução FP32 nativa. Essa exigência implica erro zero entre os dois resultados FP32. Em paralelo, a CPU acumula os 16 produtos em FP64 e compara o resultado da GPU com esse valor por elemento. O teste informa `fp64_max_abs` e `fp64_max_rel_nonzero`, este último calculado apenas para referências diferentes de zero. Os dois valores medidos devem ser registrados por módulo.

O limite adicional contra FP64 é `(g32 + g64) / (1 − g64) × soma dos valores absolutos dos 16 termos`, com `g32 = 5 × 2⁻²⁴ / (1 − 5 × 2⁻²⁴)` e `g64 = 15 × 2⁻⁵³ / (1 − 15 × 2⁻⁵³)`. O produto das duas escalas FP16 é exato em FP32. A multiplicação pela soma inteira e as quatro adições da árvore FP32 admitem cinco arredondamentos por caminho. A soma sequencial FP64 e a soma dos módulos admitem 15 cada. Esse limite trata cancelamento sem flexibilizar a igualdade FP32. Qualquer divergência, valor não finito ou violação do limite reprova o teste.

Caminho relativo, arquivo inexistente ou arquivo diferente de um CUBIN devem falhar. Esse ensaio mede correção, sem substituir o benchmark de ponta a ponta com o modelo real.
