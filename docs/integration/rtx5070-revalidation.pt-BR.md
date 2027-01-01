# RTX 5070 · revalidação de 27/12/2026

[English](rtx5070-revalidation.md) · [Protocolo independente](rtx5070-synthetic.pt-BR.md)

O [diagnóstico do primeiro prefill](rtx5070-prefill.pt-BR.md) separa os 973,50 tok/s das medianas e inclui os comandos de reprodução com aquecimento adaptativo.

[Revisão do aplicativo](https://github.com/MLX-Pilot/MLX-Pilot/commit/7cbea11594018bd18063a789ffaf28cb0879ff5a) · Windows x64 · NVIDIA RTX 5070 de 12 GB · driver 621.01 · 32 GB de RAM. Este registro complementa o [inventário de integração](rtx5070-windows.pt-BR.md). As taxas são observações locais. Nenhum perfil experimental foi promovido.

## Controle e identificação

Qwen4 35B A3B GSQ-RCO Q3_K, PLE Q8_0, KV int8 e ranking uniforme congelado. O log de cada execução incluída confirmou o registro de memória CUDA e os 11,77 GiB de especialistas em RAM. Sem residência parcial, mmap de especialistas ou leituras de blocos em disco durante o decode. O cache de especialistas na GPU ficou em modo automático.

| Componente | SHA-256 |
| --- | --- |
| Strata 0.2.32, executor CUDA 0.1.81 | `000f08a709a06f424ca7d95c344dd9a256d4401ce8906c526578620d87fed40e` |
| Strata 0.2.37, executor CUDA 0.1.89 | `550129391014c53d14b43a15e3ba86286d2f1995c4a2b5a6b391b44e9f124755` |
| Trunk Q3_K | `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538` |
| PLE | `537fac733dd303202d4d13e517fd27eb0726b4e6452a45ae6540fa5db067ba0e` |
| Ranking | `2d2b771dcf90d3a9d56b0ebb4180717eade94adbf4392308dfe90782040a292c` |
| Template | `fa5c7fb06ab489f810663114f507c0473460162d89721c3b6b85081a1b65da4f` |

## Motor direto, contexto 4.096

Oito processos na ordem A B C D D C B A. Por processo, 13 entradas de preparação e dois blocos de nove entradas. A mediana por perfil cobre os 24 pedidos longos aquecidos, de 2.774 a 3.760 tokens, com 128 de saída cada. Os mesmos seis textos foram repetidos nos blocos, com zero tokens de prefixo reaproveitados. Ordem, limites, tamanhos e hashes dos IDs conferiram com as sessões históricas equivalentes. O prefill é o número de tokens novos dividido pelo tempo de processamento da entrada. O decode usa só a geração. TTFT é o tempo até o primeiro token. As medianas de TTFT e de primeiro texto coincidiram neste ensaio.

Configuração comum com prefill 4.096, reservas de 1.024 MiB de VRAM e 6 GiB de RAM, cache de conversa zero, temperatura zero, seed 42, top-k 20 e top-p 0,95. A usou FP16 e a calibração de PCIe do executor antigo. B, C e D usaram 40 camadas com kernels fundidos, W8A8 e fração PCIe de 0,55. O mínimo do MTP era 0,50 para janela 3 e 0,65 para janela 4. Fetch adaptativo em 2, exceto D em 0.

| Perfil | Prefill tok/s | Decode tok/s | TTFT ms | Total ms | Pico de VRAM / RAM / compromisso, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| A · 0.2.32 MTP 3 | 1.730,36 | 154,85 | 1.914 | 2.700 | 10.695 / 23.251 / 40.120 |
| B · 0.2.37 MTP 3 | 4.569,35 | 169,05 | 735 | 1.497 | 10.680 / 23.788 / 40.230 |
| C · 0.2.37 MTP 4 | 4.535,21 | 160,79 | 725 | 1.506 | 10.662 / 23.421 / 40.290 |
| D · derivado do perfil 7 | 4.563,20 | 155,63 | 729 | 1.556 | 10.653 / 23.705 / 40.214 |

Os 72 pedidos longos aquecidos de B, C e D superaram 4.000 tok/s. Com menos aquecimento, uma medição de C caiu a 973,50 tok/s. As medianas de B e C ficaram 4,1% e 4,6% abaixo das referências de 4.763,96 e 4.753,28. O decode histórico era 167,52 e 174,99 tok/s, respectivamente. A medição de 4.850,50 do Engine Builder usou outro ranking e uma arena de 7,61 GiB, com decisão `no_gain`. D não replica essas condições. Os picos de memória são do sistema.

## Daemon e qualidade

Com C, o daemon entregou 68 respostas nas janelas de 4K, 8K e 16K. Nos cinco longos em 4K, prefill mediano de 4.284,60 tok/s, decode de 162,80 tok/s, TTFT e primeiro texto de 672 ms, total de 1.453 ms. Com 5.620 tokens em 8K e 11.123 em 16K, as amostras individuais sem prefixo reaproveitado foram 4.613,00 e 5.217,40 tok/s. Esses tempos medem o cliente HTTP.

A [suíte Q53](../../scripts/muse-rtx5070/mac/q53/prompts.json) no Control HTTP direto usou o mesmo limite por tarefa e raciocínio desligado. Em ABBA, A acertou 20/72 e C acertou 22/72. A parte dirigida caiu de 10/48 para 9/48. Com uma execução cada, B acertou 11/36, sem drafting 11/36, DFlash2 8/36 e MTP 4 sem W8A8 6/36. Nenhum dos 56 pedidos livres de JSON resultou em JSON bruto válido. Havia blocos Markdown em todos. Os pedidos não usaram formato obrigatório. Os três pedidos com prefixo reaproveitaram 36 tokens cada por execução e ficaram fora das taxas de prefill novo.

Separadamente, o perfil manual preservado, com prefill 1.024 e MTP 3, foi testado pelo daemon 0.2.0 com temperatura 0,2 e esforço padrão Low. Os limites da suíte produziram 29/36 acertos. Em três itens pontuados e nos cinco longos com limite de 128 tokens, o orçamento terminou durante o raciocínio. No teste das 36 tarefas com as opções normais do chat, sem impor o limite do benchmark, foram 31/36, sem vazios ou truncamento, 7/7 pelo protocolo e 4/7 JSON brutos válidos. As duas sondas separadas com `json_mode` passaram nas duas execuções. Essas medições não constituem comparação de velocidade com os braços de raciocínio desligado.

A nota exige conteúdo correto e término normal. O campo `message` do evento `done` permitiu distinguir `stop` de `length` no reteste. O diagnóstico anterior do daemon não guardava esse campo. Não atribuímos nota retroativa. Uma tentativa com apenas 7,34 GiB de especialistas em RAM foi interrompida antes das requisições. A evidência não autoriza trocar automaticamente o perfil validado.
