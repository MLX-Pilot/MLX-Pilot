# Integração Windows e Apple Silicon

[English](rtx5070-windows.md) · [Protocolo CUDA independente](rtx5070-synthetic.pt-BR.md)

26/12/2026 · Registro histórico da candidata 0.2.0. A auditoria independente do Windows foi conferida. Os números abaixo identificam os controles. Consulte a [revalidação física de 27/12](rtx5070-revalidation.pt-BR.md) para os resultados posteriores com arena integral. Nenhuma política nova foi promovida.

## Histórico e isolamento

A worktree de integração parte de [daaa582](https://github.com/MLX-Pilot/MLX-Pilot/commit/daaa58251c73b2e7807fe1905b5217cbe341aee4). A compilação física do Mac corresponde a [5bccd31](https://github.com/MLX-Pilot/MLX-Pilot/commit/5bccd312f51aa48a45ece29fccacef7157d8df11). Todas as seis referências remotas conferidas já são ancestrais da entrega do Mac.

| Referência | SHA curto | Conteúdo |
|---|---|---|
| main | e283f62 | ammonia 4.2.7 nos dois locks afetados |
| feat/muse-qwen-m4 | 2268ce9 | cliente Rust, protocolo e resultados do Mac |
| fix/strata-metal-cache | 50465ab | admissão de cache e arena |
| fix/adaptive-engine-memory | e1e1723 | memória adaptativa |
| docs/prompt-qwen4-mac-m4 | 562b554 | roteiro original de 53 pedidos |
| integration/m4-engine-memory-next | daaa582 | integração e evidência do Mac |
| integration/rtx5070-snapshot | 2672b71 | trabalho do Windows separado em laboratório, provisionamento e calibração |
| integration/rtx5070-local-next | 9eb2c3c (merge) | integração seguida das correções e validações desta candidata |

O checkout original tinha somente a branch local main. O handoff independente e a skill local mlx-pilot-local-research orientaram a conferência de origem. O pacote privado da segunda sessão contém 34 itens, incluindo um manifesto com 33 hashes. A conferência de integridade e os três verificadores reproduziram os cinco CSVs sem diferenças de bytes. Os 70 caminhos conferem com o snapshot 2672b71. Em 4092ed1, 52 arquivos permaneciam idênticos e 18 estavam adaptados. Nenhum faltava ou tinha voltado à base. Os 29 arquivos novos estavam intactos. A revisão seguinte também ajustou a identificação dos rankings. O patch não foi reaplicado. Nenhum anexo privado integra a distribuição.

O repositório legado separado tem 19 branches locais e um stash de documentação. A investigação identificou dois objetos antigos, cac0d41 e dabf056, com normalização de ID e limpeza de telemetria. Não há evidência de ganho a incorporar. O provedor Magnitude havia sido revertido. Os 11 scripts experimentais recuperados cobrem Compact-v3, medição de prefill, MTP, PCIe e o ensaio de CUDA. Dependem de caminhos privados e de entradas de laboratório. Reaproveitamos os protocolos, verificações e parâmetros, sem instalar scripts que gravam na árvore de pesquisa.

A cópia intermediária preserva o diff de 41 arquivos e 29 novos arquivos selecionados, incluindo estudos WSP, comparação de versões, CSV numérico sem texto das respostas, comandos, testes, tuning e patch de compilação. As mudanças foram reunidas na base comum e conciliadas por subsistema. A implementação mantém o avaliador de texto visível e o histórico canônico da continuação. O runner não aceita orçamento aberto no q53.

Os oito outros checkouts ficaram intactos. Os cinco em e65c353, 7b99817, 40e46dd, efb6eed e 8a68e36 estão na ancestralidade da main. Os de junho em dec82b4, e7b1b3f e f16329a contêm trabalho independente de interface e lint. O stash 1243aa6 trata de sysinfo e checkpoints. As cópias antigas de Strata e de v0.1.5, os patches de prefill e de raciocínio já têm equivalentes no histórico. Pesos, motores compilados, sessões, caches, perfis privados, fontes auxiliares de experimentos e dados brutos permaneceram no PC.

## Qual foi o ensaio de 4 mil tokens por segundo?

Na campanha local kernel-5070, as 12 sessões de 43 solicitações somam 516 pedidos. Houve três partidas por variante, na ordem ABCD, DCBA e DACB. A tabela resume as medianas de 36 solicitações longas aquecidas por variante. Entraram 2.774 a 3.760 tokens inéditos e saíram 128 tokens por pedido, sem raciocínio. Prefill usa tokens novos divididos pelo tempo nativo de entrada. Decode usa todos os tokens produzidos divididos pelo tempo nativo de geração. TTFT vai até o primeiro token na CLI. O teste de acerto contém 13 questões repetidas três vezes por variante.

| Controle histórico | Prefill tok/s | Decode tok/s | TTFT ms | Acertos |
|---|---:|---:|---:|---:|
| A · oficial | 4.649,87 | 166,07 | 715,75 | 35/39 |
| B · local sem módulo | 4.673,41 | 170,08 | 705,77 | 31/39 |
| C · CUDA 128 | 4.592,26 | 158,25 | 723,65 | 35/39 |
| D · CUDA 256 | 4.557,80 | 164,00 | 733 | 33/39 |

Windows 11, i5-11400F, 32 GiB, RTX 5070, driver 621.01, PCIe x16. Strata 0.2.37, Control e q4_lite CUDA 13 0.1.89, revisão oficial eeafb7efee3c. A variante local usa o patch sobre 7c98495. Modelo Qwen4-35B-A3B GSQ-RCO Q3_K, PLE Q8_0, tronco preparado de 40 camadas e camada MTP nativa. Contexto e bloco 4.096, KV int8, W8A8 ativo, limite de CPU 1.024, layer-major desligado, MTP 4 com probabilidade mínima 0,65, PCIe 0,55, ADAPT_FETCH 2, temperatura zero, seed 42. Reserva de VRAM 1.024 MiB, RAM 6 GiB e expert-cache 3000. O motor registrou 4.343 slots, 1.504 emprestados ao prefill e 11,77 GiB de especialistas em RAM pinada, sem leituras do arquivo nos prompts medidos.

O oficial gerou uma redação de 2.048 tokens a 158,61 tok/s de mediana. A primeira continuação de compras reutilizou 160 tokens, fora do grupo de prefill. Na campanha separada de calibração do aplicativo, o perfil 9 registrou 4.253,3 tok/s de entrada e 158,3 de geração em cinco prompts. A residência mudou e a triagem terminou em no_gain. A configuração manual anterior permaneceu com prefill 1.024, MTP ligado e reserva 1.024 MiB. As [medições de 22/12](../strata-0.2.37-rtx5070.pt-BR.md) também mostram falhas de CUDA com o caminho layer-major ativo.

### Campanha histórica de PCIe e prefill em 22/12

Na comparação de versões do Q3_K em 0.2.32, a referência de 661,24 tok/s de entrada e 152,88 de geração passou a 1.642,06 e 164,93 com bloco 4.096 e teto de contribuição da CPU de 1.024. O ensaio seguinte usou o controle otimizado em uma nova bateria e mediu os valores da tabela. As baterias são distintas.

Na série de PCIe, foram dois processos por opção e 24 entradas longas aquecidas, com seis textos repetidos mas zero tokens reutilizados pelo motor. Entradas de 2.774 a 3.760 tokens e 128 saídas, sem raciocínio. Os sete braços, incluindo um Compact-v3 com DFlash2, somam 551.488 tokens inéditos em 168 medições. A tabela inclui os controles Q3_K relevantes. As notas de conteúdo vêm de uma prova separada em Low, com limite de 512 saídas. Os 36 casos são variações de parte dos 240.

| Histórico · 4K | Prefill tok/s | Decode tok/s | TTFT ms | Total ms | Conteúdo /240 | Longos /36 |
|---|---:|---:|---:|---:|---:|---:|
| 0.2.32 MTP 3 otimizado | 1.693,08 | 166,38 | 1.873 | 2.612 | 210 | 33 |
| 0.2.37 MTP 3 sem W8A8 | 4.416,37 | 176,82 | 751 | 1.466 | 204 | 32 |
| 0.2.37 MTP 3 com W8A8 | 4.763,96 | 167,52 | 694 | 1.429 | 203 | 29 |
| 0.2.37 MTP 4 sem W8A8 | 4.421,60 | 170,73 | 752 | 1.476 | 212 | 32 |
| 0.2.37 MTP 4 com W8A8 | 4.753,28 | 174,99 | 705 | 1.416 | 209 | 29 |

O controle 0.2.32 usa CUDA 0.1.81 e PCIe automático. Os candidatos 0.2.37 usam o componente oficial CUDA 0.1.89, --pcie-frac 0.55, STRATA_PREFILL_LAYER_MAJOR=0 e fetch efetivo 2, com --spec 3 --spec-min-p 0.5 ou --spec 4 --spec-min-p 0.65. Em comum, KV int8, contexto e prefill 4.096, --conversation-cache-mib 0, --expert-cache auto, reserva de VRAM de 1.024 MiB, 6 GiB de margem, espera de arena zero, teto CPU de 1.024 e ranking uniforme. Nos braços com W8A8, a arena de especialistas tinha 11,77 GiB. Uma ablação separada no mesmo motor, com MTP 3 e W8A8, registrou 1.847,15 no caminho exato e 4.575,53 com os kernels fundidos. Isso não demonstra ganho do módulo CUDA opcional do Pilot.

O perfil 7 do Builder usou MTP 3, W8A8, PCIe 55%, teto de CPU 1.024, fetch 0, ranking calibrado, 4.526 slots e 7,61 GiB de residência parcial. Cinco entradas longas deram medianas de 4.850,50, 162,20 e 598 ms. O contador de blocos ficou em zero. Não há dados suficientes em MB para excluir acessos ao arquivo. O perfil errou uma compra, o regime da referência era diferente e a calibração terminou em no_gain. A enumeração dos perfis depende do fetch. Identifique cada braço pelos parâmetros.

### Diagnósticos físicos desta sessão

O controle integral requer pelo menos 21.600 MiB de RAM livre, 27.000 de compromisso disponível e 10.500 de VRAM. O ambiente esteve abaixo do requisito de RAM. A primeira tentativa diagnóstica da CLI parou durante a carga, com 3.067 MiB livres. A segunda, com reserva de 8 GiB e cache automático, foi interrompida após 41/43 pedidos, com 1.374 MiB de compromisso disponível durante compilações. O grupo de 12 longos registrou 3.494,1 tok/s de prefill e 60,93 de decode, TTFT de 994,9 ms e total de 3.082,4 ms. A residência parcial de 7,68 GiB e 3.590 leituras de blocos mudaram o regime de memória. As 811 aceitações em 1.210 propostas são agregadas. Esse diagnóstico incompleto não mede regressão da integração.

A execução M2 do daemon em 48b8073 confirmou Control 0.2.37, CUDA 0.1.89, Q3_K, MTP 3, mínimo 0,5, KV int8, contexto 4.096, bloco 1.024 e reserva de VRAM 1.024. Em uma cópia do perfil manual com 12 GiB de margem, a partida levou 146,20 s com verificação e preparação. Foram seis pedidos do q53, 512 tokens gerados, 36 tokens reaproveitados em cada uma das três repetições e 228 aceitações em 397 propostas, incluindo 0/2 por sufixo. No único longo, 2.774 novos, 128 saídas, 830,7 tok/s de prefill, 65,7 de decode, primeiro texto aos 3.375 ms e total de 5.313 ms. O motor usou mmap e contabilizou 35.936,3 MB acessados com zero blocos. Isso mede acesso lógico ao arquivo e pode incluir cache do sistema. A sessão encerrou em stopped.

Nas sessões M2 e Q1 o Control migrou o ranking uniforme para o calibrado antes do estado ready. As duas cópias finais coincidem com o STRP distribuído. Não houve demonstração de aprendizado. Os dados originais permaneceram idênticos. A partir de 4092ed1, o Builder reconhece MB lidos mesmo com contador de blocos zerado. As revisões 74d7724 e b49099a preservam o ranking existente do Windows desde o setup e incluem seu SHA-256 na comparação e na decisão de drafting. O perfil manual continua tendo prioridade.

No Strata direto via Control, Q1 parou após cinco pedidos com 2.815 MiB de RAM livre. Uma verificação posterior detectou a mudança de hash do ranking e abortou antes da carga. A sessão Q3 usou uma cópia isolada e imutável entre braços, --mmap-experts, --resident-budget-gib 1, STRATA_UNBUFFERED_LOAD=1 e 12 GiB de margem. O orçamento efetivo ficou em zero GiB, com 4.194 slots e fetch desligado. O log confirmou 40/40 camadas no caminho fundido, W8A8, MTP 4 e 0,65. A partida levou 37,17 s. O contador de I/O chegou a 204.107 blocos e 323.709,9 MB lógicos. O monitor registrou até 10.804 MiB de VRAM, 23.351 de RAM, 43.904 de compromisso e 56 °C.

O q53 de Q3 completou 53/53, com 49 pedidos sem reutilização e 108 tokens de reuso em três repetições. Nos cinco longos houve 640 saídas e medianas de 825,45 tok/s de prefill, 47,5 de decode, 3.392 ms até primeiro token e primeiro texto e 5.718 ms de ponta a ponta. Excluindo o aquecimento, 3.187/4.481 propostas de MTP e 175/278 de sufixo foram aceitas. A avaliação estrita registrou 3/24 de qualidade, 6/12 de rotina e 0/7 JSON válidos. Os sete JSON vieram cercados por Markdown. Quatro também divergiram do conteúdo esperado. Houve 14 términos por limite entre os 52 medidos, incluindo as saídas de tamanho fixado. Só um dos 36 avaliados atingiu o limite. As taxas não qualificam a integração para substituir o perfil anterior. M2 e Q3 têm blocos, ranking, estratégia e residência diferentes.

### Contraprova com menos memória

Após encerrar os builds, a admissão integral F1 registrou 14.108 MiB de RAM livre, 20.196 de compromisso disponível e 11.144 de VRAM livre. A admissão P1 para o diagnóstico anterior em disco também foi adiada, com 20.197 MiB de compromisso frente a 21.600 requeridos. Não foram encerrados serviços de outras sessões para forçar a carga.

R1 reduziu a memória alocada ao cache do motor elevando a reserva de VRAM de 1.024 para 4.096 MiB. A admissão dessa configuração exige 13.500 MiB de RAM livre, 19.600 de compromisso disponível, 10.500 de VRAM e menos de 75 °C. A supervisão interrompe o processo abaixo de 3.072 MiB livres em RAM ou compromisso ou a partir de 85 °C. A amostragem a cada 400 ms usa GlobalMemoryStatusEx e NVML. Os picos de PCIe são taxas instantâneas. Os contadores de page faults incluem falhas leves e não equivalem ao volume de paginação em disco.

Para repetir, use o Q3_K preparado de 40 camadas com os hashes de pesos, PLE, MTP, tokenizer, executável e STRP da evidência JSON. Execute GEN no motor nativo, KV int8, --expert-cache auto, --conversation-cache-mib 0, --max-context 4096, --prefill 4096, --vram-reserve-mib 4096, --mmap-experts e --resident-budget-gib 1. Configure STRATA_RAM_KEEP_GIB=12, STRATA_ARENA_RAM_WAIT_S=0, STRATA_PREFILL_CPU_SHARE_MAX=1024, STRATA_UNBUFFERED_LOAD=1 e STRATA_QWEN4_STRP_PROFILE=0. Use temperatura zero, seed 42, top_k 20, top_p 0,95 e raciocínio desligado. Compare o SHA-256 da lista compacta de IDs em JSON e os limites de saída antes de agrupar cada caso.

- A usa o controle otimizado 0.2.32, MTP 3, 0,5, PCIe automático e FP16.
- B usa 0.2.37, MTP 3, 0,5, PCIe 0,55, STRATA_PREFILL_LAYER_MAJOR=0 e STRATA_PF_GEMM_W8A8=1.
- C usa os parâmetros de B com MTP 4 e probabilidade mínima de 0,65.
- D usa os parâmetros de B com STRATA_ADAPT_FETCH=0, como no perfil 7. Os outros pedem 2. O ranking uniforme comum difere do ranking calibrado do perfil 7.

Cada processo começa com o aquecimento de 48 tokens. Depois vêm três entradas longas de 2.774, 3.760 e 2.868 tokens com 128 saídas cada, uma redação em português, uma questão de Python do [q53](../../scripts/muse-rtx5070/mac/q53/prompts.json) e três verificações de resposta curta. O teste de Python confere se o fluxo contém exclusivamente a alternativa C e o token de fim. Os acertos curtos usam o avaliador original, que aceita algumas marcas de pontuação. A redação não tem avaliação automática. Os grupos são pequenos e a pressão de I/O é diferente da dos ensaios históricos.

Oito processos em ABCDDCBA concluíram 72 pedidos, dos quais oito eram aquecimentos. O motor não reutilizou tokens. Em cada grupo houve seis entradas longas e 768 tokens gerados e entregues nos longos. A tabela mostra medianas nos longos, exceto os intervalos mínimo–máximo e as notas. TTFT e primeiro texto visível coincidiram. As aceitações de MTP e de sufixo abrangem todos os pedidos depois do aquecimento.

| R1 · CLI nativa | Prefill tok/s (mín–máx) | Decode tok/s | TTFT ms | Total ms | Curtas | Python estrito | MTP | Sufixo |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| A · 0.2.32 otimizado | 604,10 (562,79–677,67) | 15,45 | 5.228 | 12.974 | 6/6 | 2/2 | 457/798 | 25/61 |
| B · 0.2.37 MTP 3 | 804,36 (723,73–943,28) | 16,11 | 3.885 | 11.712 | 6/6 | 0/2 | 455/808 | 27/38 |
| C · 0.2.37 MTP 4 | 763,04 (710,66–968,07) | 15,64 | 3.898 | 12.020 | 6/6 | 0/2 | 458/774 | 22/41 |
| D · parâmetros do perfil 7 | 768,33 (730,48–957,06) | 16,07 | 3.873 | 11.692 | 6/6 | 1/2 | 438/799 | 22/37 |

A carga variou de 29,66 a 31,27 s. Picos do sistema em MiB de 9.285 de VRAM, 23.262 de RAM e 41.488 de compromisso. Temperatura máxima de 56 °C. A telemetria deixou no mínimo 5.792 MiB de compromisso disponível. Foram de 1.944 a 2.012 slots efetivos para especialistas, 0,00 GiB em RAM e 126.936,5 a 142.896,1 MB de acesso lógico ao arquivo por processo. A GPU emprestou de 900 a 1.217 slots para prefill. O motor desligou fetch em todos os processos por causa do regime de residência. Assim B e D convergiram para a mesma estratégia e sua diferença não mede efeito do fetch. A diferença no número de slots com --expert-cache auto também limita a comparação.

O resultado R1 se aplica apenas a esse regime com disco. Não reproduz o patamar histórico com arena pinada. Nenhum braço qualifica uma nova escolha automática. No q53, a questão de fatiamento de lista em Python passou, mas o caso de referências compartilhadas falhou inclusive no conteúdo. A extração por revisão incluiu uma cobrança estornada e a resposta de crase repetiu palavras além das lacunas. O resumo em português manteve a nova data, o local, a inscrição e o cancelamento remoto. Essa inspeção não altera a nota automática.

### Daemon da candidata

Duas partidas independentes de b49099a pela API local do Pilot usaram um perfil manual isolado com contexto de 8.192 e depois 4.096. Nas duas, o Control 0.2.37 confirmou o motor CUDA 0.1.89, mesmo Q3_K e MTP 4 a 0,65, W8A8, bloco 4.096, PCIe 0,55, 4.096 MiB de reserva da GPU, margem de RAM 12 GiB, arquivo sem buffer e zero GiB de especialistas em RAM. Os hashes do perfil e do ranking uniforme permaneceram intactos. A escolha veio do perfil nas duas partidas. Confirmamos modelo e estratégia após a geração e encerramento em stopped, sem filho Strata ativo na próxima admissão.

| Janela | Tokens novos | Saídas | Prefill tok/s | Decode tok/s | Primeiro texto ms | Total ms |
|---|---:|---:|---:|---:|---:|---:|
| 8.192 | 2.774 | 128 | 843,6 | 27,3 | 3.390 | 7.984 |
| 8.192 | 5.526 | 128 | 867,0 | 21,8 | 6.485 | 12.266 |
| 4.096 | 2.774 | 128 | 653,6 | 23,9 | 4.359 | 9.609 |

Uma medição por linha, sem reuso. O TTFT do cliente coincide com o primeiro texto. A entrada de 5.526 concatenou os prompts q53 de índices 5 e 7 com uma quebra de linha. O contador nativo e o do daemon conferem. Em cada partida houve três solicitações repetidas com 36 tokens em cache por pedido, separadas das linhas da tabela. O daemon usa a rota de chat e sua própria sessão de Control. O teste não isola o custo de transporte em relação ao GEN.

Em 8K, 13 requisições, 958 tokens gerados, 461/719 propostas MTP aceitas e 1.945 slots. Partida de 51,125 s, incluindo 10,787 s de preparação e 36,344 s de carga. Em 4K foram seis pedidos, 512 tokens gerados, 231/389 aceitações MTP e 2.055 slots. Partida de 41,532 s, com 4,031 s de preparação e 35,566 s de carga. A janela de 8K usou até 9.238 MiB de VRAM e 41.593 MiB de compromisso no sistema. São partidas consecutivas que podem compartilhar cache de arquivos do Windows.

Na inspeção dos cinco casos com formato prescrito em 8K, as duas alternativas selecionadas estavam certas mas com marcação ou texto adicional. As quatro lacunas em português vieram com palavras extras. Ambos os pedidos de JSON vieram com Markdown e erros de conteúdo. Nenhuma dessas cinco respostas passou no formato estrito. Isso impede extrapolar as taxas para um ganho de qualidade.

### Drafting com Control 0.2.37

O plano [confirm](../../scripts/muse-rtx5070/runner/src/main.rs) executou seis partidas em ordem DFlash2, sem drafting, MTP, MTP, sem drafting e DFlash2. Cada uma teve oito pedidos, incluindo o aquecimento. Foram 14 pedidos medidos por estratégia, com 1.728 tokens gerados, nenhum token de prompt reaproveitado e quatro entradas longas por estratégia. Os dois textos longos tinham 2.868 e 2.773 tokens de entrada e 128 de saída. Conferimos as identidades e os orçamentos dos pedidos, o log do motor, as métricas do Control e o replay do cliente Rust. Os testes passaram pelo servidor local de Control e não pelo WebView.

Os três usaram o mesmo ranking uniforme, KV int8, janela, prefill e reserva de VRAM de 4.096, W8A8, PCIe 0,55, mmap sem buffer e residência de zero GiB. A reserva é medida em MiB e a janela e o bloco em tokens. MTP usou janela 4 e mínimo 0,65. DFlash2 usou o auxiliar Q4_0 selq4, janela 6, confiança 0,35, block-input e fallback desativado. Sem drafting, a verificação excluiu também sufixo e encadeamento. Medianas dos longos abaixo. Para a aceitação, entram todos os pedidos medidos, isolando o sufixo.

| Estratégia | Prefill tok/s | Decode tok/s | TTFT e texto ms | Total ms | Aceitas / propostas | Sufixo | Slots por partida |
|---|---:|---:|---:|---:|---:|---:|---:|
| DFlash2 | 745,64 | 18,75 | 3.840 | 10.609 | 723/1.938 | 36/40 | 2.040 e 2.037 |
| Sem drafting | 788,55 | 27,25 | 3.635 | 8.298 | 0/0 | 0/0 | 2.531 e 2.510 |
| MTP 4 | 739,82 | 21,10 | 3.882 | 9.899 | 744/1.302 | 28/55 | 1.976 e 1.960 |

Sem drafting couberam mais especialistas na GPU e o tempo de geração foi menor nas duas ordens. Essa observação está limitada ao regime com leituras do SSD. O plano não pontua qualidade geral. Nas seis partidas a solicitação de JSON atingiu o limite de 160 tokens sem produzir JSON válido. Os orçamentos foram mantidos. Os resultados não habilitam promoção automática.

## Contratos e distribuição

A guarda Metal só é chamada no Apple Silicon. O cálculo mantém o orçamento inicial separado do piso da arena e não infere o KV quando a verificação está ausente. A prévia oMLX permanece opcional. O [registro do M4](m4-validation-2026-12-26.json) tem zero gerações na campanha completa. Faltaram shards MLX e as quatro admissões do Strata foram adiadas por arena_floor. O helper CUDA do oMLX não foi pareado. O WSL recusou a enumeração de distribuições e o Docker não disponibilizou o serviço Linux.

O Windows x64 separa Control, feed e componentes do Strata 0.2.37. Linux x64 e macOS ARM64 mantêm 0.2.32. Não se substituiu o q4_lite pela versão anunciada para outros motores na [0.2.44](https://github.com/Niko1221/Strata/releases/tag/v0.2.44). O [llama.cpp v1.2.0](https://github.com/ggml-org/llama.cpp/releases/tag/v1.2.0) não ofereceu o conjunto de pacotes exigido no lugar de b9601. O [Ollama 0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26) está fora da faixa 0.30.x. MLX 0.33.0, oMLX 0.8.9, Tauri 2.13.1 e Tokio 1.55.0 não foram incorporados sem qualificação específica. O aplicativo preserva Tauri 2.13.0 e Tokio 1.54.2.

O provisionador do Ollama compara os cinco arquivos fixados para 0.30.7 com os tamanhos e hashes oficiais, inclusive no caminho de cache. A ponte WhatsApp usa Baileys 7.3.1. O teste isolado conferiu instalação e reuso do cache sem contato com uma conta. A política RustSec 0.23.0 passou nos sete lockfiles após a mudança de versão, base bc59f0e1a3b483937cc168f612e1fee83e0216ec, sem exceções. Alertas informativos de chrono e ttf-parser. As cinco auditorias npm de produção passaram. As duas suítes DOM migraram para jsdom 29.1.1 e parse5 8.1.1, sem mudar o bundle do Studio. As auditorias completas dos cinco projetos ficaram sem alertas após as duas atualizações. Para os testes, use Node 20.19+ na série 20 ou 22.13+ na série 22. A importação falhou em 20.18.3. A CI usa a série 22.

O teste direto do Qwen3 0.6B no llama.cpp b9601 Vulkan carregou 29/29 camadas na RTX em dois processos. Streaming, cancelamento, retomada, concorrência e uma chamada de ferramenta passaram. Cinco contas estavam corretas, nenhuma no formato exato. O JSON veio envolto em Markdown. No Ollama 0.30.7, duas partidas em CPU confirmaram streaming, liberação do modelo e encerramento. Uma chamada de ferramenta e um JSON passaram. As duas contas vieram como equações em vez do inteiro isolado. Esses testes de motores não qualificam o desktop.

### Testes no Windows

A revisão 45a5044 separa a identificação usada na comparação de prefill daquela usada para aplicar o resultado. Só o tamanho do bloco e a reserva de VRAM podem variar entre os braços do script. O mesmo perfil precisa conservar sua identificação completa nas repetições. A mudança de orçamento após recuperação de memória invalida a comparação. O Engine Builder aplica a configuração de teste em uma sessão privada depois de identificar a base. A seleção manual e a recuperação do perfil anterior permanecem disponíveis.

Os [resultados estruturados](rtx5070-validation-2026-12-26.json) incluem as revisões, os hashes dos lockfiles e a identificação dos binários. O workspace e o teste físico CUDA cobrem b49099a. A revisão aab2881 fixa o final de linha LF do módulo CUDA para preservar o hash também em novos checkouts. As suítes de interface usam o ambiente atualizado em 48b8073.

| Verificação local | Resultado |
|---|---|
| Cargo workspace com --locked | 773 aprovados, zero falhas e quatro testes de execução explícita |
| fmt, Clippy com todos os alvos e -D warnings, runner independente | passaram, 32 testes do runner |
| Interface e Studio | 139 e 78 aprovados |
| Scripts de inferência, Strata e calibração | 110 aprovados |
| Integração de daemon e fluxos | seis testes e smoke de persistência, ciclos, webhook, MCP e ferramentas |
| Adaptador Apple, protocolo q53, WSP e Qwen | 53, 40, 29 e cinco testes aprovados |
| Política de segurança | 24 testes aprovados |
| Distribuição, migração, plugins e apresentação | 36 testes Python e 61 testes Node aprovados |
| Replay portátil | 2.139 registros anteriores conferidos, sem novas inferências |

Na primeira execução do workspace, um teste que lança um executável inválido ficou preso no diálogo de erro do Windows. O processo de teste foi encerrado e a suíte inteira repetida com SetErrorMode no processo de testes, mantendo a verificação do erro. A identificação física CUDA e o teste de OCR com download e reuso offline passaram separadamente. O replay de finalistas requer uma campanha desktop completa com o mesmo kit. A campanha disponível de dezembro usou o kit 0.2.32, incompatível com o novo executor. O laboratório de 0.2.37 não possui finalistas compilados equivalentes.

As duas reaberturas isoladas do daemon com llama.cpp b9601 e Qwen3 0.6B entregaram quatro respostas corretas em conteúdo. As duas contas falharam no formato estrito. A verificação conferiu o executável, o modelo na linha de comando e o encerramento do processo filho após a saída de cada daemon. O Ollama 0.30.7 em CPU também passou por duas partidas pelo daemon. O digest do modelo e a descarga foram conferidos. As duas respostas numéricas estavam certas e ambas falharam no formato estrito. Havia compilação concorrente durante esses testes funcionais, por isso não usamos as latências para classificar motores. No Strata 0.2.37, o cancelamento durante a carga devolveu HTTP 503 com indicação explícita de cancelamento e estado stopped.

### Instalador, abertura e publicação

O fmt, o Clippy estrito e o teste de isolamento do IPC da janela principal passaram no crate do desktop. O build Tauri 2.13.0 de b49099a produziu um NSIS 0.2.0 AMD64 de 30.635.517 bytes. O pacote de CPU do llama.cpp passou na conferência de 31 arquivos. Na extração local passaram 35 arquivos do instalador e a verificação por CRC e SHA-256 de 37 entradas do ZIP portátil. O executável extraído difere do original pelos três bytes do marcador NSIS. O ZIP foi montado para inspeção a partir da extração, sem executar um upgrade. O executável contém caminhos locais de compilação. Esses binários são privados e inadequados para distribuição. O pipeline precisa reconstruí-los em runners limpos.

O portátil anterior 0.1.8 falhou na abertura do WebView2 159.0.4402.78 com acesso negado ao processo gráfico (0xC0000022). Nem a tentativa com renderização por software em perfil privado permitiu a abertura. A candidata também falhou em 48b8073 e b49099a. No último dump o Crashpad indica “GPU process isn't usable” em gpu_data_manager_impl_private.cc:406. Não foi possível confirmar o NTSTATUS nessa execução. A falha precedeu a conexão ao daemon. A janela isolada foi fechada e a instalação 0.1.6 em uso ficou intacta.

O remoto permaneceu em e283f62 na main e daaa582 na integração do Mac. A gravação no GitHub não estava disponível. Permanecem pendentes a publicação da branch, a PR, Runtime release com publish=false nos quatro alvos, a instalação, a atualização, a geração pela interface, a reabertura e a validação do SHA final na main. Não há tag nem distribuição da candidata.
