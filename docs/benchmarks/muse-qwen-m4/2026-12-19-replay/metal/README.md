# Muse no M4 sob a lupa do Metal

No Mac mini M4 de 24 GiB, o Q4_K puro usa **14,91 GB de matrizes densas por passo**. O UD-IQ2_XXS usa **10,14 GB**, com uma mistura de cinco formatos. A GPU atingiu **104,27 GB/s** numa redução sequencial e o kernel Q4_K atingiu **98,69 GB/s úteis** na forma de gate/up. Os dados sustentam duas explicações para a diferença de velocidade. O modelo denso lê muitos pesos a cada passo e os formatos mais compactos exigem trabalho de decodificação que varia com o kernel.

Nas 18 descrições de grafos do [rastreio IQ2](../grafos.json), cada uma das 417 multiplicações de matrizes estava no MTL0. Entre os nós sem visualizações e marcados para cálculo, foram 1.545 na GPU e **um GET_ROWS do embedding na CPU**. O [carregador b13514](https://github.com/ggml-org/llama.cpp/blob/b13514/src/llama-model.cpp#L1981-L1983) aloca a entrada na CPU por projeto. O simples registro de um buffer CPU de 551 MiB para o embedding Q3_K não implica ler essa tabela toda por token. O grafo mostra onde o runtime alocou as operações. Não mede quanto tempo a CPU gastou com amostragem, tokenização ou sincronização.

## Quanto custa ler os pesos

O [inventário Rust](../../../../../scripts/muse-rtx5070/mac/metal/inventory.rs) lê o cabeçalho GGUF v3, verifica os tamanhos dos blocos, intervalos alinhados e tamanho final. Usa o leitor de metadados do Pilot. Conta as 416 matrizes de atenção e FFN das 52 camadas, mais a projeção de saída. São **26.508.558.336 pesos**. As 313 normalizações, a tabela de embeddings de entrada, o KV, as ativações e o tráfego de controle ficam fora dessa conta. Escalas e códigos de quantização entram nos bytes dos pesos conforme as [estruturas do GGML](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-common.h#L330-L458).

| GGUF | GB de matrizes | GB só FFN | bits/peso nas matrizes | tokens/s a 120 GB/s | tokens/s a 104,27 GB/s |
|---|---:|---:|---:|---:|---:|
| [UD-IQ2_XXS](inventory-UD-IQ2_XXS.json) | 10,144 | 7,763 | 3,061 | 11,83 | 10,28 |
| [UD-Q3_K_XL](inventory-UD-Q3_K_XL.json) | 13,340 | 10,246 | 4,026 | 9,00 | 7,82 |
| [UD-Q4_K_XL](inventory-UD-Q4_K_XL.json) | 14,911 | 11,663 | 4,500 | 8,05 | 6,99 |
| [INT4-Q4_K](inventory-INT4-Q4_K.json) | 14,911 | 11,663 | 4,500 | 8,05 | 6,99 |

As duas colunas finais são **estimativas**. Dividem a largura de banda em bytes/s pelo tamanho das matrizes em bytes, supondo uma leitura integral por token, sem reutilização entre tokens e sem outros custos. A [Apple especifica 120 GB/s para o M4](https://www.apple.com/newsroom/2024/10/apple-introduces-m4-pro-and-m4-max/). Os 104,27 GB/s vêm da redução abaixo. Nenhuma das colunas é uma medição de tokens/s ou um limite rígido para prefill, verificação de lotes especulativos ou MoE.

- No UD-IQ2_XXS, a distribuição dos bytes dessas matrizes é 37,28% IQ3_S, 32,56% IQ3_XXS, 21,61% IQ2_S, 5,29% Q4_K e apenas **3,26% IQ2_XXS**. Otimizar exclusivamente IQ2_XXS teria alcance pequeno.
- O UD-Q3_K_XL não contém tensores Q3_K. As matrizes usam 51,71% Q4_K e 37,72% IQ3_S em bytes. O restante está em IQ3_XXS, Q5_K e Q6_K.
- Nos dois Q4, as 418 matrizes, incluindo a tabela de entrada, são Q4_K. A [comparação por tensor](../q4-tensors.json) encontrou igualdade binária só nas 313 normalizações. É preciso manter cada variante separada no teste de qualidade.
- O template original `tokenizer.chat_template` tem 17.034 bytes UTF-8 e SHA-256 `ea996e9c9830d740c1527fbd51a3dd88ef2633bbfce9a6e969b2d617af5f5be3` nos quatro GGUF. A identidade do template sozinho não garante prompts renderizados iguais.
- O [MoE de 77/78 blocos](../../../../muse-moe-rtx5070.md) pouparia no máximo 99.520.512 bytes de projeções FFN por passo no modelo de leitura acima. Isso representa 0,98% das matrizes densas do UD-IQ2_XXS, antes de roteamento e operações adicionais. Os 78 blocos continuam residentes.

## Leitura sequencial verificada

O [programa Objective-C++ e Metal](../../../../../scripts/muse-rtx5070/mac/metal/stream.mm) usa 512 MiB compartilhados e 64 KiB de saída. Cada passagem soma 16.384 blocos de 8.192 inteiros de 17 bits gerados por xorshift32 com semente 42. O limite por bloco cabe em uint32. Cada saída começa com um sentinela e é comparada integralmente com as somas independentes produzidas na inicialização. A CPU usa NEON e até dez tarefas do GCD, sem fixação de núcleos. A GPU usa grupos de 256 threads, leituras consecutivas de uint4 e redução SIMD.

Três aquecimentos por modo, depois 15 repetições, com rotação da ordem. A coluna de tempo de GPU usa a diferença entre [gpuEndTime](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpuendtime) e [gpuStartTime](https://developer.apple.com/documentation/metal/mtlcommandbuffer/gpustarttime) após a conclusão. O cronômetro do host inclui submissão e espera. A compilação, alocação, geração e conferência ficam fora dos dois tempos. As taxas contam só a entrada em GB decimais.

| Modalidade | Mediana limpa, GB/s | Mín. a máx. | Mediana na triagem com transferências, GB/s |
|---|---:|---:|---:|
| NEON, 1 tarefa | 68,51 | 64,16 a 68,91 | 37,82 |
| NEON, 4 tarefas | 74,10 | 73,63 a 80,62 | 66,77 |
| NEON, 10 tarefas | 109,58 | 97,45 a 112,14 | 79,32 |
| Metal, relógio do host | 93,84 | 87,38 a 99,35 | 79,00 |
| Metal, relógio da GPU | 104,27 | 94,90 a 105,00 | 87,81 |

As 60 passagens [sem downloads](stream.jsonl) e as 60 de [triagem](stream-triage.jsonl) passaram na conferência, com pressão 1 antes e depois. A repetição de um buffer grande busca reduzir o efeito do cache. Não há contadores de tráfego físico de DRAM. CPU e GPU foram medidas separadamente e compartilham o mesmo subsistema de memória. Somar as duas taxas ou projetar que o decode em CPU seria mais rápido seria incorreto.

## Custo dos kernels reais

O [teste C++](../../../../../scripts/muse-rtx5070/mac/metal/matvec.cpp) chama diretamente o backend MTL0 da compilação arm64 b13514 usada no laboratório MoE. Faz quatro MUL_MAT independentes por grafo, com quatro cópias em buffers distintos. Cada cópia tem 132.907.008 pesos. A fonte é o primeiro tensor FFN de tamanho suficiente no UD-IQ2_XXS para os tipos IQ e no UD-Q4_K_XL para Q4_K. Q3_K usa um prefixo do embedding do UD-IQ2_XXS. A ordem dos blocos quantizados é preservada e reinterpretada nas duas formas. Não se trata de equivalência semântica entre matrizes nem de comparação de qualidade das quantizações.

Para cada tipo, forma e lote, três aquecimentos e 11 medições de [ggml_backend_graph_compute síncrono](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-backend.cpp#L815-L819). Os tempos seguintes são as medianas do tempo do grafo dividido por quatro, incluindo submissão e espera. As quatro operações podem se sobrepor. Este valor mede custo amortizado. A entrada F32 é determinística com semente 42. Após cada execução, todas as saídas devem ser finitas. Para cada matriz e token, 64 linhas espaçadas, inclusive a primeira e a última, são comparadas com a desquantização GGML em CPU seguida de produto escalar em double. A tolerância para L2 relativo agregado é 1%. O pior caso dos [264 grafos limpos iniciais](matvec-clean.jsonl) foi 0,166%. Essa conferência testa a multiplicação dos mesmos pesos quantizados, sem comparar com o modelo FP16.

| Formato | gate/up 1, ms | gate/up 4, ms | down 1, ms | down 4, ms | GB/s úteis gate/up 1 |
|---|---:|---:|---:|---:|---:|
| IQ2_XXS | 0,580 | 0,873 | 0,583 | 0,873 | 59,12 |
| IQ2_S | 0,625 | 0,905 | 0,625 | 0,909 | 68,13 |
| IQ3_XXS | 0,624 | 0,903 | 0,642 | 0,904 | 81,51 |
| IQ3_S | 0,706 | 0,932 | 0,704 | 0,931 | 80,94 |
| Q3_K | 1,114 | 1,065 | 1,288 | 1,090 | 51,26 |
| Q4_K | 0,758 | 1,029 | 0,769 | 1,093 | 98,69 |

Na projeção gate/up há 6.656 colunas e 19.968 linhas. Em down, invertem-se as dimensões. O IQ2_XXS usa 66 bytes por bloco de 256 pesos, frente aos 144 do Q4_K. Isso reduz os bytes em 54,2%, mas o tempo de gate/up de um token caiu só 23,5%. A taxa útil mais baixa é compatível com custo extra de reconstrução e sincronização. Não há isolamento ciclo a ciclo dessas causas.

Para estimar o peso de cada tipo no FFN, o [resumo](summary.json) multiplica a mediana de um token em cada forma pelo número de matrizes correspondentes. São 104 gate/up e 52 down. No UD-IQ2_XXS, 44 das 52 matrizes down são IQ3_XXS e 48 das 104 gate/up são IQ3_S. A soma dos custos amortizados deu 102,06 ms para o FFN do UD-IQ2_XXS e 118,77 ms para o UD-Q4_K_XL. A redução de 33,4% nos bytes do FFN corresponde a 14,1% nesse indicador de tempo. A conta ajuda a priorizar quais kernels testar. O servidor pode fundir operações e agendar as matrizes de outra forma.

O [kernel Q4_K](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/kernels/mul_mv.metal#L1631-L1749) usa máscaras, escalas, mínimos e redução SIMD. O [IQ2_XXS](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/kernels/mul_mv.metal#L2018-L2147) carrega 2.176 bytes de tabelas de códigos e sinais por grupo, sincroniza e reconstrói os valores por índice. O [IQ2_S](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/kernels/mul_mv.metal#L2606-L2655) consulta a tabela no espaço de constantes. O caminho `split` dos kernels IQ depende de haver menos de 32 grupos de 32 elementos por linha, além de divisibilidade. Com 208 ou 624 grupos ele ficou desligado. Forçá-lo nessas formas invalidaria a divisão de trabalho.

Os logs de compilação confirmam `kernel_mul_mv_*` com dois grupos SIMD por threadgroup para um token e `kernel_mul_mv_mma_*` com oito para quatro tokens. O [despacho de poucos tokens](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/ggml-metal-common.cpp#L127-L165) usa limiares determinados no M3 Ultra. No M4, quatro colunas de ativações custaram 1,36 vez o tempo de uma em gate/up Q4_K. Isso ajuda a explicar por que verificar propostas em conjunto pode compensar. O ganho final depende do custo do rascunho, da aceitação e do resto do grafo.

## Ajustes experimentais

A [triagem](matvec-screen.jsonl) ocorreu enquanto ainda havia transferências. Cada configuração tem 24 casos, com 11 tempos por caso. Os tempos de grafo estão em segundos e na ordem de execução dentro de cada caso. O campo `series` identifica a passagem. Os dois sentidos da ordem ajudam a detectar efeitos de aquecimento, mas não eliminam a interferência de outras cargas.

- Nos grupos `a` e `b`, mudaram-se os números de grupos SIMD por threadgroup em quatro pares. O primeiro valor vale para Q3_K, Q4_K e IQ2_S de um token. O segundo vale para MMA com quatro tokens. O padrão é 2 e 8. As demais rotinas IQ de um token carregam tabelas com 64 threads fixas. Alterar apenas esse número nelas causaria endereçamento inválido. Não houve um par melhor para todos os casos.
- Em `aa` e `bb`, a [variante de tabelas constantes](../../../../../scripts/muse-rtx5070/mac/metal/constant-tables.awk) removeu as cópias cooperativas e a barreira de IQ2_XXS, IQ3_XXS e IQ3_S, preservando a alocação de memória de grupo. Em gate/up, IQ3_S piorou 2,2% e 2,5%. As diferenças pequenas nos outros tipos não justificaram a troca.
- Em `xx` e `yy`, variou-se o número de linhas calculadas por grupo SIMD. Duas linhas em lugar de quatro reduziram o tempo do IQ3_S em 2,6% a 8,5% e do IQ2_S em 1,3% a 4,4%, considerando as duas formas e ordens. Nos formatos XXS, o mesmo ajuste piorou todas as comparações de um token. Oito linhas em Q3_K reduziram o tempo de down em 29,4%, mas esse tipo aparece apenas na tabela de entrada do UD-IQ2_XXS e está ausente do UD-Q3_K_XL.
- A primeira tentativa de quatro linhas em Q4_K duplicou a instanciação Metal de `kernel_mul_mv_id_q4_K_f32_r4` e falhou ao inicializar. O script corrigido mantém a instanciação original de duas linhas em MUL_MAT_ID. O controle solto `x-2-8` anterior à falha e a primeira coleta `matvec` ficaram fora da comparação pareada.

O [patch candidato](../../../../../scripts/muse-rtx5070/mac/metal/iq-s-rows2.patch) muda apenas `N_R0_IQ2_S` e `N_R0_IQ3_S` de 4 para 2. Não muda pesos nem configurações do aplicativo. Os valores afetam as especializações que compartilham esses parâmetros no shader e no host, inclusive variantes indexadas. A experiência tem como alvo o denso. Um resultado de MUL_MAT isolado não valida MUL_MAT_ID ou uma melhora de ponta a ponta.

## Controles finais sem transferências

As cinco séries [sem downloads](matvec-clean.jsonl) totalizam 1.320 grafos medidos, com pressão 1 em todas as leituras. A série original usou a biblioteca dinâmica às 16h21. Às 16h36, na ordem indicada nas quatro colunas seguintes, executamos as alternativas de linhas por grupo, o controle adjacente com parâmetros originais e o candidato seletivo. Os horários são de Brasília. A ordem dos casos dentro de cada processo foi fixa. Esta etapa tem uma execução por configuração e 11 observações por caso. As repetições dentro de um processo compartilham as condições térmicas.

Cada célula traz o tempo mediano amortizado em milissegundos por matriz, primeiro gate/up e depois down, com um token.

| Formato | Original | IQ 2, K 4 | IQ 8, K 8 | Controle adjacente | Seletivo |
|---|---:|---:|---:|---:|---:|
| IQ2_S | 0,6248 / 0,6252 | 0,6013 / 0,5943 | 0,6229 / 0,6485 | 0,6249 / 0,6199 | **0,6009 / 0,5945** |
| IQ3_S | 0,7056 / 0,7043 | 0,6370 / 0,6365 | 0,7194 / 0,7096 | 0,6937 / 0,7038 | **0,6381 / 0,6373** |
| IQ2_XXS | 0,5796 / 0,5831 | 0,6062 / 0,6068 | 0,5746 / 0,5808 | 0,5788 / 0,5836 | 0,5799 / 0,5844 |
| IQ3_XXS | 0,6242 / 0,6420 | 0,6516 / 0,6667 | 0,6235 / 0,6321 | 0,6249 / 0,6406 | 0,6225 / 0,6384 |
| Q3_K | 1,1142 / 1,2880 | 1,0325 / 1,1094 | 0,9416 / 0,9063 | 1,1123 / 1,2889 | 1,1120 / 1,2872 |
| Q4_K | 0,7575 / 0,7691 | 0,7543 / 0,7567 | 0,7603 / 0,7657 | 0,7516 / 0,7570 | 0,7560 / 0,7548 |

A série `clean-matvec` é a original. Em `clean-rows-2-4` e `clean-rows-8-8`, os números indicam linhas por grupo nos tipos IQ e K, respectivamente. O controle `clean-2-8` usa parâmetros originais em objetos ligados ao executável. Nesse nome os números representam grupos SIMD por threadgroup nos caminhos de um e quatro tokens. A série `clean-rows2` usa a biblioteca dinâmica com o mesmo patch do servidor candidato.

**O ajuste seletivo reduziu o tempo do IQ2_S em 3,84% e 4,91% e o do IQ3_S em 9,57% e 9,52%** em relação à biblioteca original. Frente ao controle adjacente, as quedas foram de 3,84% e 4,09% no IQ2_S e de 8,01% e 9,45% no IQ3_S. As duas formas dos tipos XXS regrediram quando também passaram a duas linhas, justificando preservar a configuração desses formatos. Com quatro tokens, o caminho MMA não usa o ajuste. Para os dois tipos modificados, a variação do tempo nesse lote ficou abaixo de 0,5% em módulo frente à biblioteca original.

A soma ponderada das medianas do FFN do UD-IQ2_XXS foi de 102,06 ms na biblioteca original, 98,95 ms com IQ 2 e K 4, 102,28 ms com oito linhas para todos, 101,40 ms no controle adjacente e **97,30 ms no candidato**. A diferença é de −4,66% frente à biblioteca original e −4,04% frente ao controle adjacente. O mesmo indicador para UD-Q4_K_XL variou de 117,53 a 118,89 ms, sem mudança intencional no Q4_K do candidato. O efeito sobre a velocidade de geração deve ser medido no servidor com os mesmos prompts, pois atenção, KV e sincronizações ficam fora desse indicador.

Os erros amostrais L2 relativo e absoluto máximo registrados foram iguais entre as cinco séries em cada um dos 24 casos, na precisão impressa. O maior L2 relativo foi 8,86 × 10⁻⁷ com um token e 0,001657 com quatro. A amostragem não estabelece igualdade bit a bit dos tensores completos. Com as 20 séries de triagem, o total é de 6.600 grafos, excluídos os aquecimentos.

O [registro de proveniência](provenance.json) identifica os binários, as bibliotecas, o horário de conclusão e o SHA-256 dos JSONL originais. Os binários intermediários das séries `aa`, `bb` e `x-2-8` foram removidos na limpeza antes do registro dos hashes. Esses cinco campos ficam nulos. Todos os dados brutos podem ser reconstruídos dos registros agrupados e conferidos pelo analisador. [SHA256SUMS](SHA256SUMS) cobre as fontes e os resultados desta pasta.

## Reprodução

Use macOS arm64, Command Line Tools, Rust e Python 3 para a análise offline. Versões desta coleta em 19/12/2026, macOS 26.7.3 (25G342), Apple clang 21.0.0, rustc 1.100.1 e llama.cpp b13514. Confira os [hashes dos arquivos e versões](../manifest.json). Na raiz do repositório, defina `models` para o diretório dos GGUF e `llama` e `build` para a fonte e o build Release arm64 b13514 com Metal incorporado, bibliotecas compartilhadas e os objetos CMake preservados. A compilação usada aqui tem o patch de arquitetura do experimento MoE. O [script de compilação](../../../../../scripts/muse-rtx5070/mac/metal/build-matvec.sh) usa cópias privadas e os objetos originais. A versão de biblioteca esperada é 1.3.0.

```bash
set -e
src=scripts/muse-rtx5070/mac/metal
data=docs/benchmarks/muse-qwen-m4/2026-12-19-replay/metal
shasum -a 256 -c "$data/SHA256SUMS"
python3 "$src/analyze.py" verify "$data"
tmp=$(mktemp -d)
export CARGO_TARGET_DIR="$tmp/target"
manifest="$src/Cargo.toml"
cargo fmt --manifest-path "$manifest" -- --check
cargo test --manifest-path "$manifest" --locked
cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
cargo build --manifest-path "$manifest" --locked
for q in UD-IQ2_XXS UD-Q3_K_XL UD-Q4_K_XL INT4-Q4_K; do
  "$tmp/target/debug/muse-matrix-bytes" "$models/Muse-Glimmer-1.5-30B-$q.gguf" > "$tmp/inventory-$q.json"
  cmp "$tmp/inventory-$q.json" "$data/inventory-$q.json"
done
xcrun clang++ -std=c++17 -O3 -Wall -Wextra -Werror -fobjc-arc -framework Foundation \
  -framework Metal "$src/stream.mm" -o "$tmp/stream"
"$src/build-matvec.sh" "$llama" "$build" "$tmp/probes"
"$src/build-rows2.sh" "$llama" "$build" "$tmp/rows2"
```

A construção de `rows2` aplica o patch a uma cópia do cabeçalho e atualiza a mesma definição na fonte Metal incorporada. Religa apenas a biblioteca Metal e ajusta os caminhos de carga das cópias locais. A verificação por `DYLD_PRINT_LIBRARIES` confirmou a biblioteca privada. O SHA-256 da biblioteca original foi `75bd5151df4efb7672935a95dc62d0c169c86375d44f9ac2f5aa4e8d0462e696` e o da variante `c12c2f5bd02177f84fa8e94a347a5409fed7da20c5e4e1465caca5528ab24208`. Compare `$build/bin/llama-server` com `$tmp/rows2/bin/llama-server` nos mesmos argumentos. O comando `--version` da compilação local a partir do arquivo compactado informa build 0 e commit desconhecido. A identificação b13514 vem da fonte e do manifesto.

Pare transferências e outras cargas antes das medições. Execute os controles sem outros modelos carregados. Os programas interrompem em caso de pressão crítica. O procedimento abaixo grava as medições em diretório novo e permite conferir o resumo publicado a partir dos arquivos versionados.

```bash
iq="$models/Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf"
q4="$models/Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf"
"$tmp/stream" > "$tmp/stream.jsonl"
run_probe() {
  "$1" "$iq" "$q4" > "$tmp/$2.jsonl" 2> "$tmp/$2.log"
}
run_probe "$tmp/probes/matvec" clean-matvec
for key in rows-2-4 rows-8-8 2-8; do
  run_probe "$tmp/probes/matvec-$key" "clean-$key"
done
run_probe "$tmp/rows2/bin/matvec" clean-rows2
python3 "$src/analyze.py" pack "$tmp"/clean-*.jsonl > "$tmp/matvec-clean.jsonl"
python3 "$src/analyze.py" summary "$tmp" > "$tmp/summary.json"
```

Para repetir os ajustes de triagem com os mesmos pares, use a ordem abaixo. O [analisador](../../../../../scripts/muse-rtx5070/mac/metal/analyze.py) verifica o backend, as especializações, as repetições e os resultados numéricos ao agrupar os tempos sem descartar observações.

```bash
for id in a-2-8 a-4-4 a-8-16 a-1-2 b-1-2 b-8-16 b-4-4 b-2-8 \
          aa-constant aa-2-8 bb-2-8 bb-constant \
          xx-2-8 xx-rows-2-4 xx-rows-8-8 yy-rows-8-8 yy-rows-2-4 yy-2-8; do
  run_probe "$tmp/probes/matvec-${id#*-}" "$id"
done
python3 "$src/analyze.py" pack "$tmp"/{a,b,aa,bb,xx,yy}-*.jsonl > "$tmp/matvec-screen.jsonl"
```

Para diagnóstico de alocação em execução separada, use `GGML_SCHED_DEBUG=2` no ambiente de `llama-server` e `--log-verbosity 5`. Na [saída do scheduler](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-backend.cpp#L1484-L1502), conte linhas com `c=1` e use o backend do nó, antes dos argumentos. `GGML_METAL_GRAPH_DEBUG=1` e `GGML_METAL_FUSION_DEBUG=1` ajudam a inspecionar grafos e fusões. Reserve esses logs para diagnóstico, pois o volume de escrita interfere nos tempos.
