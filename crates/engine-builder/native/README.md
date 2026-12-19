# Variante CUDA do MLX Pilot

Este componente é opcional. O daemon oficial e a instalação Strata do usuário permanecem separados. A compilação de distribuição usa MSVC e CUDA. A compilação de kernels em uso normal usa o código Rust, NVRTC e as bibliotecas locais do kit, sem Node.js, nvcc ou MSVC no computador de destino.

## Reproduzir o kit x64

Usar PowerShell 7 em um terminal x64 de desenvolvimento Visual Studio 2022. Versões validadas de MSVC 14.44, CMake 4.2.3, Ninja 1.13.2 e CUDA 13.0.2. As ferramentas devem estar no PATH. Definir CUDA_PATH para o toolkit com nvcc 13.0.88, nvvm, crt, cccl, cudart, NVRTC e cuBLAS. Os pacotes [redistribuíveis NVIDIA](https://developer.download.nvidia.com/compute/cuda/redist/redistrib_13.0.2.json) permitem conferir as versões e os SHA-256.

Partir da pasta deste README e abrir um diretório temporário novo fora de qualquer repositório Git. Definir STRATA_COMPONENT para a pasta local autenticada do componente oficial q4_lite 0.1.81 Windows x64 cuda13. O kit usa as mesmas duas DLLs cuBLAS do componente medido. O commit do BUILD.json é [fb649f5f43bb](https://github.com/Niko1221/Strata/commit/fb649f5f43bb875fe5338ba02a811da500c2b552). A [comparação com a revisão fixada](https://github.com/Niko1221/Strata/compare/fb649f5f43bb875fe5338ba02a811da500c2b552...5b5df5c206da229f3b68069034b8f85d7eff482b) mostra que a pasta engine permanece igual.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$native = (Get-Location).Path
$base = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("pilot-kit-" + [guid]::NewGuid()))
Set-Location $base.FullName
$rev = "5b5df5c206da229f3b68069034b8f85d7eff482b"
curl.exe -fsSL "https://codeload.github.com/Niko1221/Strata/tar.gz/$rev" -o source.tar.gz
if ((Get-FileHash .\source.tar.gz).Hash -ne "CC3E2665E1821A281FF5750BDF5E184160549C02AF01183548A0F86B7EE6C246") { throw "Arquivo fonte diferente da revisão auditada" }
New-Item -ItemType Directory -Path source,kit,kit\licenses
tar -xf source.tar.gz -C source --strip-components=1
git -C source -c core.autocrlf=false apply "$native\strata.patch"
Copy-Item "$native\mlx_pilot.hpp" source\engine\include\strata\kernels
Copy-Item "$native\mlx_pilot.cpp" source\engine\src\kernels
cmake -S source\engine -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_CUDA_ARCHITECTURES=120-real -DSTRATA_GEOMETRY=q4_lite -DSTRATA_ENABLE_CUDA=ON -DSTRATA_NATIVE_EXPERTS=ON -DSTRATA_BUILD_TESTS=OFF -DSTRATA_PORTABLE=ON -DSTRATA_Q6K_EXPERTS=ON "-DCUDAToolkit_ROOT=$env:CUDA_PATH" -DCMAKE_CUDA_RUNTIME_LIBRARY=Shared -DSTRATA_WINDOW_MAX_T=8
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
.\kit\strata.exe --version
```

Conservar também os arquivos de licença dos redistribuíveis cuda_cudart, cuda_nvrtc e libcublas em kit\licenses. Revisar os termos para cada versão antes de distribuir. Ao compilar o aplicativo no mesmo terminal, MLX_ENGINE_KIT permite fixar os hashes do kit pelo build.rs. A correspondência de fontes e opções é verificável. A geração do link MSVC pode incluir dados específicos da máquina, por isso recalcular os hashes em cada distribuição.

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
