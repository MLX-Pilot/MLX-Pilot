# Motores de inferência · validação local

[English](resultado-motores-de-inferencia.md) · [Benchmark CUDA independente](integration/rtx5070-synthetic.pt-BR.md)

Para a atualização posterior do portátil, a integração do oMLX e a comparação entre o controle, MTP e DFlash2 em 8K, consulte [oMLX e comparação nativa](omlx-e-drafting-nativo.pt-BR.md). Os resultados abaixo pertencem à campanha de especialização CUDA.

**O MLX Pilot construiu e usou um motor especializado na RTX 5070. A configuração original continua ativa.** O resultado com o portátil aberto foi **−5,2%** frente à referência nas entradas curtas e longas combinadas. A repetição sem janela marcou +7,2% no agregado, mas caiu para −0,2% na segunda rodada. Nenhum dos dois ensaios sustentou o ganho mínimo nas duas rodadas. O teste histórico das três listas JSON ficou em **192,5 tokens/s**, abaixo da mediana histórica de 193,9.

| Resultado no portátil em 4K | A · instalado | B · só parâmetros | C · especializado | C contra A |
|---|---:|---:|---:|---:|
| Curta, tokens/s | 120,0 | 105,4 | 108,2 | −9,9% |
| Longa, tokens/s | 120,8 | 120,2 | 120,6 | −0,2% |
| JSON histórico, tokens/s | 186,7 | 197,5 | 192,5 | +3,1% |
| JSON ampliado, tokens/s | 194,0 | 194,3 | 191,2 | −1,4% |
| Respostas objetivas | 14/16 | 14/16 | 14/16 | 0 acertos de diferença |
| JSON válidos na série ampliada | 30/30 | 30/30 | 30/30 | 0 falhas |
| Pico de RAM dos processos, GiB | 15,48 | 15,63 | 15,55 | +0,07 GiB |
| Pico de VRAM do sistema, GiB | 10,67 | 10,69 | 10,71 | +0,04 GiB |

As tabelas usam medianas sem aquecimento e razões calculadas antes do arredondamento. Cada pico é o maior valor observado nas duas rodadas ampliadas daquele motor. As três listas históricas são uma execução à parte. A coluna de tempo é a mediana da latência total e P95 é o percentil 95 dessa latência. A taxa de aceitação soma os tokens aceitos e divide pelo total proposto. O traço em uma célula indica ausência de contagem ou métrica inaplicável. A coluna de entradas CUDA conta as entradas de especialistas processadas pelo kernel.

[Como usar](#operação-da-funcionalidade) · [Portátil com interface](#aplicativo-empacotado-com-a-janela-aberta-em-português) · [Controle sem janela](#repetição-sem-janela-com-os-mesmos-finalistas) · [Pacote e testes](#pacote-e-testes) · [Arquivos modificados](#arquivos-modificados)

Base de desenvolvimento [MLX Pilot 0.1.7, 955bf9e](https://github.com/MLX-Pilot/MLX-Pilot/tree/955bf9e3eb6d11013c3b48462b10602f1b2d68a3). Trabalho local em `feat/motores-de-inferencia`. Ver também o [planejamento](plano-motores-de-inferencia.pt-BR.md) e o [benchmark histórico](strata-calibracao-qwen4.pt-BR.md).

## Configuração anterior e rastreabilidade

Em 18/12/2026 o Windows 11 Pro x64 informou uma GeForce RTX 5070 com 12.227 MiB, capacidade de computação 12.0, driver 621.01, PCIe 4.0 x16, Core i5-11400F e 34.235.604.992 bytes de RAM física. O toolkit local CUDA 12.6 não gera o código nativo sm_120. A construção usou ferramentas CUDA 13.0.2 extraídas em diretório privado, sem alterar o toolkit global.

A instalação continha Strata v0.2.32, Control 0.1.82 e motor 0.1.81 para CUDA 13. O único perfil manual vigente para Qwen4 35B A3B GSQ-RCO Q3_K em 4.096 tokens pediu MTP, prefill 1.024 e reserva de VRAM de 1.024 MiB. O log confirmou `--kv int8`, `--spec 3`, `--spec-min-p 0.5` e o tronco de 40 camadas. Uma sequência, temperatura zero e raciocínio desligado. Não encontrei uma configuração instalada mais recente com superioridade comprovada. O SHA-256 inicial do arquivo do perfil era `3244fa6bcc23aa2e4cae071b7edd5389b473326d8d0b032c6b9efffaedc8e004`. O backup histórico de 1.536 MiB foi preservado.

### Duas partidas do executável original

Os testes iniciais usaram o daemon previamente instalado e a mesma sonda e os mesmos prompts do teste histórico. Os dados locais estão em `output/engine-lab/phase1` e `phase1b`, registros do Strata e NDJSON de memória em `output/engine-lab/telemetry`. A primeira execução terminou antes de editar o caminho de inferência. A segunda usou o mesmo binário antigo. A carga de compilação sobrepôs parte da segunda execução. As séries ficam separadas e não são controles de aceitação do motor gerado.

| Indicador | Histórico | Primeira partida | Repetição |
|---|---:|---:|---:|
| Entrada curta, mediana em tokens/s | 89,0 | 72,5 | 88,8 |
| Entrada longa | 108,1 | 59,4 | 97,7 |
| Repetição | 164,0 | 57,7 | 73,3 |
| Três listas de 60 produtos, decode | 193,9 | 119,9 | 168,7 |
| JSON de ponta a ponta | 189,0 | 114,1 | 165,0 |
| Respostas verificáveis | 7/8 | 7/8 | 7/8 |
| Listas completas | 3/3 | 3/3 | 3/3 |
| Aceitação do drafting em JSON | — | 83,9% | 84,8% |
| Pico de VRAM total, GiB | 11,07 | 11,32 | 10,94 |
| Soma de working sets, pico em GiB | 7,52 | 13,54 | 8,74 |
| Mínimo de RAM física livre, GiB | 7,63 | 1,51 | 5,86 |
| Especialistas residentes na RAM, GiB | — | 0,48 | 6,51 |
| Slots de especialistas na GPU | — | 4.375 | 4.272 |

A primeira partida registrou 236.983 leituras lógicas de blocos de especialistas por arquivo. A segunda registrou 15.301. O contador inclui acessos atendidos pelo cache do Windows. A mesma reserva de VRAM pode acompanhar regimes de memória de host muito diferentes. A VRAM total inclui outros aplicativos, e a soma dos conjuntos de trabalho pode contar páginas compartilhadas mais de uma vez. As três listas usaram 3.072 tokens de limite e os prefixos geral, papelaria e ferramentas. O melhor valor histórico isolado foi 200,2 tokens/s.

## O que foi compilado

O [kit nativo](../crates/engine-builder/native/README.pt-BR.md) parte da árvore fixada de Strata. O motor oficial cita o commit `fb649f5f`. A revisão `5b5df5c2` usada como fonte tem o mesmo diretório de motor. O Control e os pesos permanecem os instalados. O inventário verificou a origem, PLE, índice de especialistas, tronco, MTP e tokenizer. A leitura de integridade dos 23 arquivos, 56.903.414.103 bytes incluindo derivados, levou 68,153 s em um teste independente. A soma em disco não representa a RAM necessária.

A especialização é de nível 2. O [kernel CUDA](../crates/engine-builder/native/q3_down.cu) calcula a projeção de saída de especialistas Q3_K com entrada Q8_1 de 512 elementos e saída de 2.048 elementos. A camada é elegível apenas quando o layout executado satisfaz o contrato de despacho. Das 40 camadas principais, 31 contêm projeção de saída Q3_K. As demais operações continuam no motor de referência. O modelo tem oito pares de formatos de especialistas e a camada de MTP é independente.

Na prova isolada, o compilador em Rust reproduziu byte por byte os dois CUBINs preparados para o teste nativo. Cada imagem tinha 25.296 bytes. Os hashes SHA-256 foram `6af2692c60a5e1e83a11f27b2b02bceb76434588bcc1df5c23ef46d3f4617346` para 128 threads e `cfa503ace6657c4275ccf29bb2333a509ce3b842323de845fb56ce95866b6ec3` para 256. O [teste independente](../crates/engine-builder/native/test_q3.cpp) exercitou 32 sementes, 96 linhas e 196.608 valores FP32 por imagem, inclusive replay de CUDA Graph, sem divergência bit a bit. O carregador recusou imagens ausentes ou corrompidas. Essa evidência isolada mede correção da operação. A atribuição de ganho requer execução durante geração completa.

## Campanha de referência sem interface

A campanha `00985cd8-68f0-433e-aa81-b331bc3f74e2` usa o [serviço Rust](../crates/daemon/src/engines/campaign.rs) chamado pelo exemplo `engine_lab`. A configuração A carrega o motor oficial. B só altera prefill e reserva se uma alternativa passar nos limites. C usa a melhor configuração permitida e o executor recompilado com um módulo CUDA local. D é esse mesmo executor sem o módulo, um controle adicional para separar o efeito da recompilação do efeito do kernel.

A primeira tentativa técnica carregou a imagem, porém o contador permaneceu em zero. O Control usava o caminho de especialistas PDL do modo 8. O [patch](../crates/engine-builder/native/strata.patch) passou a tratar também esse caminho. O SHA-256 do executor recompilado é `caec5de9b462470926436bb48c0e9c91d751c8a2f4bc64c5c7f1b8455bb9c717`. O executor oficial foi mantido em sua pasta original.

Na triagem, NVRTC levou 1.114 e 965 ms para compilar as variantes de 128 e 256 threads. Com auditoria ligada em partidas separadas, a GPU comparou respectivamente 140.419.072 e 129.318.912 elementos FP32 com o resultado nativo antes de substituí-lo. Houve zero divergências. As medições de tempo desligaram a execução duplicada. A fonte direta inicial corresponde ao SHA-256 `0d9e3ebdbef945f738531d841713fd53fe4ce987cc6319ce01990b354d463281` e foi conservada localmente em `output/engine-lab/tools/q3_down.cu`.

| Triagem com aquecimento | Curta tok/s | Longa tok/s | Acertos | Decisão |
|---|---:|---:|---:|---|
| A, 1024 / 1024 | 95,4 | 101,5 | 7/8 | Referência |
| 1024 / 1536 | 103,8 | 108,2 | 7/8 | TTFT curto aumentou 18,7% |
| 512 / 1024 | 107,8 | 120,2 | 7/8 | TTFT longo aumentou 65,5% |
| 256 / 1024 | 97,5 | 99,2 | 7/8 | TTFT longo aumentou 188,7% |
| Auto / 1024 | 89,2 | 91,6 | 6/8 | Perdeu acerto |
| D, recompilado sem o módulo | 123,0 | 131,0 | 7/8 | Controle adicional |
| 128 threads | 113,3 | 120,4 | 7/8 | −7,99% combinado contra D |
| 256 threads | 118,4 | 114,8 | 7/8 | −8,15% combinado contra D |

B conservou os parâmetros de A em um processo novo. A variante de 128 threads avançou para caracterização mesmo reprovada para ativação. Cada partida teve um aquecimento e um cache novo, com reaproveitamento de prefixo admitido somente no grupo de repetição. A métrica combinada é a média geométrica das razões de decode curto e longo. O limite de promoção é 5% de ganho combinado, no máximo 3% de perda em cada um desses grupos e até 10% de aumento em TTFT e tempo total em cada um. Também se exige preservar os acertos, a geração do motor, a paridade numérica e as respostas determinísticas. O serviço compara hashes dos textos transmitidos. Não há acesso aos logits completos nem aos IDs de todos os tokens pelo protocolo de streaming do Control.

O [corpus em Rust](../crates/engine-builder/src/bench.rs) refaz a sequência histórica de 20 requisições e três listas com limite de 3.072 tokens. A sequência expandida tem 59 pedidos por partida com cinco repetições por cenário principal e oito perguntas objetivas. Os textos são sintéticos e fixos, independentes das conversas do usuário. TTFT é o tempo até a primeira parte não vazia da resposta. O tempo total vai até o evento de conclusão. A vazão de ponta a ponta inclui prefill e espera. A revisão de qualidade combina validação das 60 linhas e IDs distintos, comparação das respostas verificáveis e hashes. Um hash diferente sozinho não mede qualidade semântica de código ou prosa.

### Reprodução histórica

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 108,3 | 103,0 | 78,2 | -4,9% | -27,8% | -24,1% |
| Longa | 3 | 115,9 | 72,1 | 64,9 | -37,8% | -44,0% | -10,0% |
| Repetida | 3 | 134,8 | 82,7 | 130,0 | -38,6% | -3,6% | +57,2% |
| Respostas verificáveis | 8 | 29,1 | 35,2 | 27,2 | +21,0% | -6,4% | -22,6% |
| JSON 60, agregado | 3 | 188,0 | 134,5 | 170,7 | -28,5% | -9,2% | +26,9% |
| JSON geral | 1 | 188,0 | 111,6 | 166,0 | -40,6% | -11,7% | +48,7% |
| JSON papelaria | 1 | 205,1 | 134,5 | 170,7 | -34,4% | -16,8% | +26,9% |
| JSON ferramentas | 1 | 180,9 | 153,0 | 177,2 | -15,4% | -2,0% | +15,8% |

Ganho combinado de B contra A de -23,1%. C contra A teve -36,4% e C contra B teve -17,3%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 46,84 | 8,58 | 7,66 | 11,01 | 7,15 | 4370 | 92,5% | 246 | 0 |
| historico-B | 46,67 | 8,89 | 6,03 | 11,17 | 6,85 | 4385 | 96,1% | 987 | 0 |
| historico-C | 44,64 | 8,19 | 7,32 | 11,17 | 6,34 | 4375 | 91,8% | 9080 | 2609830 |

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 257,4 | 240 | 1412 | 2282 | 90,7 | 46,5% | — |
| B | Curta | 166,7 | 358 | 1650 | 2329 | 77,6 | 45,3% | — |
| C | Curta | 173,2 | 349 | 2058 | 2871 | 62,2 | 46,0% | — |
| A | Longa | 560,6 | 4964 | 6060 | 7791 | 21,1 | 57,8% | — |
| B | Longa | 416,2 | 6684 | 8718 | 9300 | 14,7 | 53,2% | — |
| C | Longa | 323,2 | 8603 | 11211 | 12076 | 11,4 | 54,5% | — |
| A | Repetida | 214,6 | 41 | 504 | 655 | 126,9 | 75,6% | — |
| B | Repetida | 151,1 | 55 | 816 | 959 | 78,4 | 76,7% | — |
| C | Repetida | 175,4 | 45 | 526 | 610 | 121,8 | 75,4% | — |
| A | Respostas verificáveis | 266,0 | 215 | 309 | 413 | 10,2 | 40,9% | 7/8 |
| B | Respostas verificáveis | 149,9 | 363 | 479 | 789 | 7,6 | 50,0% | 7/8 |
| C | Respostas verificáveis | 145,1 | 410 | 537 | 636 | 6,8 | 36,4% | 7/8 |
| A | JSON 60, agregado | 209,6 | 282 | 13076 | 14253 | 185,2 | 81,8% | 3/3 |
| B | JSON 60, agregado | 82,6 | 692 | 18985 | 22790 | 130,9 | 81,8% | 3/3 |
| C | JSON 60, agregado | 109,6 | 518 | 14641 | 15704 | 164,7 | 85,6% | 3/3 |
| A | JSON geral | 275,0 | 206 | 13076 | 13076 | 185,2 | 81,0% | 1/1 |
| B | JSON geral | 71,7 | 760 | 22790 | 22790 | 107,9 | 80,5% | 1/1 |
| C | JSON geral | 220,9 | 255 | 14641 | 14641 | 163,2 | 86,6% | 1/1 |
| A | JSON papelaria | 209,6 | 282 | 12421 | 12421 | 200,6 | 85,2% | 1/1 |
| B | JSON papelaria | 112,5 | 529 | 18985 | 18985 | 130,9 | 83,6% | 1/1 |
| C | JSON papelaria | 101,8 | 566 | 15704 | 15704 | 164,7 | 84,4% | 1/1 |
| A | JSON ferramentas | 167,2 | 346 | 14253 | 14253 | 176,7 | 79,2% | 1/1 |
| B | JSON ferramentas | 82,6 | 692 | 17996 | 17996 | 147,3 | 81,4% | 1/1 |
| C | JSON ferramentas | 109,6 | 518 | 14487 | 14487 | 171,0 | 86,0% | 1/1 |

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 100,2 | 96,2 | 106,8 | -4,0% | +6,6% | +11,0% |
| Longa | 5 | 115,2 | 120,4 | 121,6 | +4,5% | +5,6% | +1,0% |
| Repetida | 5 | 121,8 | 137,1 | 115,0 | +12,6% | -5,6% | -16,1% |
| Código | 5 | 118,9 | 129,0 | 125,9 | +8,5% | +5,9% | -2,4% |
| Português | 5 | 115,1 | 116,2 | 116,1 | +1,0% | +0,9% | -0,1% |
| Inédita 512 | 5 | 107,0 | 114,7 | 114,2 | +7,2% | +6,7% | -0,4% |
| Inédita 2.048 | 5 | 123,6 | 128,6 | 124,2 | +4,0% | +0,5% | -3,4% |
| Respostas verificáveis | 8 | 48,5 | 50,2 | 47,7 | +3,4% | -1,8% | -5,0% |
| JSON 60, agregado | 15 | 182,8 | 185,4 | 185,9 | +1,4% | +1,7% | +0,3% |
| JSON geral | 5 | 182,8 | 176,9 | 184,5 | -3,2% | +0,9% | +4,3% |
| JSON papelaria | 5 | 189,0 | 191,5 | 190,0 | +1,3% | +0,5% | -0,8% |
| JSON ferramentas | 5 | 178,7 | 184,6 | 180,9 | +3,3% | +1,2% | -2,0% |

Ganho combinado de B contra A de +0,2%. C contra A teve +6,1% e C contra B teve +5,9%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 48,11 | 8,18 | 7,28 | 11,07 | 5,96 | 4375 | 96,2% | 122113 | 0 |
| B1 | 46,53 | 8,50 | 7,25 | 11,12 | 7,24 | 4375 | 96,4% | 0 | 0 |
| C1 | 43,38 | 8,87 | 6,94 | 11,10 | 6,82 | 4382 | 96,7% | 1795 | 18637876 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 78,3 | 88,6 | 78,1 | +13,2% | -0,3% | -11,9% |
| Longa | 5 | 79,4 | 90,5 | 97,6 | +14,0% | +22,9% | +7,8% |
| Repetida | 5 | 105,3 | 169,6 | 76,3 | +61,1% | -27,5% | -55,0% |
| Código | 5 | 109,2 | 116,2 | 95,2 | +6,4% | -12,8% | -18,1% |
| Português | 5 | 92,6 | 116,9 | 99,5 | +26,2% | +7,5% | -14,9% |
| Inédita 512 | 5 | 106,3 | 98,4 | 96,2 | -7,4% | -9,5% | -2,2% |
| Inédita 2.048 | 5 | 118,4 | 102,0 | 117,1 | -13,9% | -1,1% | +14,8% |
| Respostas verificáveis | 8 | 28,2 | 36,7 | 27,7 | +30,0% | -1,8% | -24,4% |
| JSON 60, agregado | 15 | 187,1 | 181,8 | 173,9 | -2,8% | -7,1% | -4,3% |
| JSON geral | 5 | 175,9 | 170,2 | 179,4 | -3,2% | +2,0% | +5,4% |
| JSON papelaria | 5 | 191,7 | 194,0 | 178,6 | +1,2% | -6,8% | -7,9% |
| JSON ferramentas | 5 | 188,1 | 185,6 | 167,9 | -1,3% | -10,7% | -9,5% |

Ganho combinado de B contra A de +13,6%. C contra A teve +10,7% e C contra B teve -2,5%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 46,18 | 8,74 | 7,42 | 10,45 | 7,11 | 4383 | 94,8% | 530 | 0 |
| B2 | 63,40 | 8,23 | 7,65 | 10,24 | 6,01 | 4322 | 96,6% | 123553 | 0 |
| C2 | 46,88 | 12,04 | 2,80 | 11,81 | 6,25 | 4339 | 94,3% | 83096 | 18585516 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 97,6 | 90,9 | 90,9 | -6,9% | -6,9% | 0,0% |
| Longa | 10 | 97,0 | 97,0 | 112,6 | 0,0% | +16,1% | +16,1% |
| Repetida | 10 | 107,3 | 161,7 | 104,6 | +50,6% | -2,6% | -35,3% |
| Código | 10 | 111,0 | 120,4 | 107,7 | +8,6% | -2,9% | -10,6% |
| Português | 10 | 105,3 | 116,6 | 105,7 | +10,6% | +0,3% | -9,4% |
| Inédita 512 | 10 | 106,7 | 107,5 | 107,9 | +0,8% | +1,2% | +0,4% |
| Inédita 2.048 | 10 | 118,9 | 121,2 | 122,7 | +1,9% | +3,2% | +1,3% |
| Respostas verificáveis | 16 | 34,3 | 43,5 | 38,8 | +26,6% | +12,8% | -10,9% |
| JSON 60, agregado | 30 | 184,4 | 185,0 | 181,4 | +0,3% | -1,6% | -1,9% |
| JSON geral | 10 | 178,4 | 172,8 | 180,7 | -3,2% | +1,3% | +4,6% |
| JSON papelaria | 10 | 190,3 | 192,8 | 189,7 | +1,3% | -0,3% | -1,6% |
| JSON ferramentas | 10 | 184,3 | 185,0 | 177,4 | +0,4% | -3,7% | -4,1% |

Ganho combinado de B contra A de -3,5%. C contra A teve +4,0% e C contra B teve +7,8%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 198,5 | 315 | 1686 | 2507 | 75,9 | 45,9% | — |
| B | Curta | 162,7 | 369 | 1781 | 2574 | 71,9 | 45,1% | — |
| C | Curta | 188,7 | 322 | 1769 | 3743 | 72,4 | 45,9% | — |
| A | Longa | 421,9 | 6601 | 7930 | 9486 | 16,2 | 54,8% | — |
| B | Longa | 462,0 | 6161 | 7513 | 11669 | 17,1 | 56,6% | — |
| C | Longa | 417,4 | 6683 | 7875 | 9941 | 16,3 | 55,8% | — |
| A | Repetida | 139,3 | 52 | 641 | 858 | 99,9 | 70,1% | — |
| B | Repetida | 175,8 | 43 | 430 | 656 | 148,8 | 77,7% | — |
| C | Repetida | 131,8 | 57 | 657 | 1195 | 97,5 | 69,5% | — |
| A | Código | 122,5 | 465 | 9701 | 10643 | 105,6 | 82,4% | — |
| B | Código | 136,2 | 422 | 8912 | 9975 | 114,9 | 82,4% | — |
| C | Código | 118,7 | 491 | 10029 | 18036 | 103,1 | 82,0% | — |
| A | Português | 99,8 | 595 | 9887 | 12460 | 99,1 | 48,8% | — |
| B | Português | 119,6 | 498 | 8864 | 12127 | 109,9 | 50,8% | — |
| C | Português | 100,8 | 607 | 9922 | 13552 | 97,2 | 50,2% | — |
| A | Inédita 512 | 126,1 | 421 | 5238 | 6605 | 97,7 | 49,2% | — |
| B | Inédita 512 | 139,8 | 384 | 5093 | 6124 | 100,7 | 48,2% | — |
| C | Inédita 512 | 133,6 | 406 | 5133 | 6663 | 99,8 | 49,2% | — |
| A | Inédita 2.048 | 170,9 | 309 | 17516 | 21417 | 116,9 | 51,6% | — |
| B | Inédita 2.048 | 157,9 | 335 | 17220 | 21913 | 119,0 | 52,2% | — |
| C | Inédita 2.048 | 162,6 | 325 | 16993 | 21060 | 120,5 | 52,3% | — |
| A | Respostas verificáveis | 198,8 | 292 | 400 | 626 | 9,0 | 38,6% | 14/16 |
| B | Respostas verificáveis | 181,2 | 312 | 382 | 680 | 8,7 | 40,9% | 14/16 |
| C | Respostas verificáveis | 223,6 | 261 | 341 | 447 | 9,4 | 36,4% | 14/16 |
| A | JSON 60, agregado | 170,4 | 346 | 14260 | 15696 | 178,8 | 85,2% | 30/30 |
| B | JSON 60, agregado | 162,5 | 359 | 14045 | 15635 | 180,5 | 85,1% | 30/30 |
| C | JSON 60, agregado | 158,3 | 369 | 14462 | 22910 | 176,7 | 84,1% | 29/30 |
| A | JSON geral | 109,1 | 508 | 13971 | 15329 | 174,4 | 86,7% | 10/10 |
| B | JSON geral | 120,5 | 478 | 14596 | 15481 | 167,3 | 86,8% | 10/10 |
| C | JSON geral | 126,7 | 453 | 13908 | 16918 | 175,3 | 86,5% | 10/10 |
| A | JSON papelaria | 182,9 | 326 | 13754 | 16953 | 185,8 | 85,9% | 10/10 |
| B | JSON papelaria | 167,7 | 349 | 13430 | 15658 | 188,1 | 86,1% | 10/10 |
| C | JSON papelaria | 165,3 | 363 | 13766 | 22910 | 185,2 | 84,4% | 9/10 |
| A | JSON ferramentas | 171,1 | 342 | 14447 | 15696 | 180,2 | 83,1% | 10/10 |
| B | JSON ferramentas | 166,5 | 350 | 14280 | 15635 | 180,5 | 82,5% | 10/10 |
| C | JSON ferramentas | 157,0 | 375 | 15178 | 34334 | 173,9 | 81,6% | 10/10 |



A primeira rodada de C passou no limite de velocidade contra A, mas perdeu para B em TTFT (+17,7%) e tempo total (+16,5%) nas entradas longas. Na segunda, o ganho combinado contra B foi de −2,5% e a quarta lista de papelaria não passou no validador. Reunindo as duas rodadas, C ganhou 4,0% contra A e perdeu 6,9% nas entradas curtas. As medianas agrupadas não equivalem à média dos ganhos por rodada.

Mesmo com os mesmos argumentos, A e B diferiram mais de 1 GiB na residência dos especialistas em ambas as rodadas. A2 fez 530 leituras de blocos, B2 fez 123.553. Em C2 a RAM livre caiu até 2,80 GiB e a VRAM total chegou a 11,81 GiB. Essa variação e as respostas diferentes da própria referência impedem atribuir causalidade apenas à troca do kernel. O perfil inicial foi preservado. A reprodução específica do JSON com o primeiro kernel deu 170,7 tokens/s, 12,0% abaixo de 193,9. A mediana de 30 listas é uma estatística diferente.

## Segunda implementação da projeção

O orçamento da otimização foi de uma reescrita do kernel, duas larguras de bloco e campanhas com prazo explícito. No primeiro desenho, cada grupo de 16 threads relia os mesmos 576 bytes de ativações por entrada e os blocos de 110 bytes dos pesos causavam acessos desalinhados. O novo kernel carrega contiguamente 8 ou 16 linhas de pesos e até quatro ativações por vez em memória compartilhada. O cálculo de escala, a soma inteira e a redução FP32 mantêm a ordem do executor. A contagem passou a usar uma operação atômica por grade. A comparação com D inclui os custos dessa instrumentação e da sincronização. O perfil de acessos é uma hipótese de otimização baseada no código e nos contadores de tráfego de especialistas. Não há medição direta de transações DRAM por instrução.

Os novos módulos de 128 e 256 threads têm SHA-256 `5d99819cde5985effc291c6647ff776a9c6d3bbc222895c6380266ef8b9d46f6` e `24c7f2b5c507fb6f7ffa1ee508ed711cd46c4659ffb04075b57481c3683e8857`. No teste independente ampliado, ambos produziram `down=288 audited=589824 mismatches=0`. A suíte usou 32 sementes, grupo vazio, seis entradas no mesmo grupo, escalas extremas FP16 e sentinelas. A igualdade com o algoritmo FP32 foi exata. Contra a soma serial em FP64, com escalas sintéticas até os extremos de FP16, o máximo absoluto foi 164.475.904 e o relativo para resultados não nulos foi 4,8343%. Esses números não são erros contra o motor original. O ensaio de FP64 verifica um limite de arredondamento proporcional à soma dos módulos dos termos e considera cancelamento numérico. O teste não estabelece uma tolerância relativa universal para pesos arbitrários. Log local em `output/engine-lab/optimization/native.log`.


### Contexto de 8.192 tokens

Campanha `78debb88-a20e-4804-903a-f23c8597a88d`, 1.310 s. O perfil manual instalado cobre 4.096. Para 8.192 usou-se o padrão próprio do Control em A, com MTP confirmado. Comparações desta seção são internas à mesma janela. As duas compilações levaram 1.046 e 897 ms, com 132.585.472 e 123.193.344 elementos auditados sem divergência no modelo real. A variante de 128 threads atingiu +4,34% combinado frente a D na triagem. A de 256 threads teve −6,60%. O primeiro valor ainda está aquém do mínimo.

Na série de contexto estendido, a memória livre permitiu ao Strata criar a arena inteira de especialistas. O formato de log não informava mais os GiB de residência parcial. A versão testada tratou esses campos como desconhecidos, o que impediu a promoção. O leitor posterior distingue a arena registrada por CUDA da residência parcial e conserva os contadores de slots visíveis. A telemetria da execução anterior não foi preenchida retroativamente. O próprio log da versão sm_120 informa que `ADAPT_FETCH` fica ativo por padrão até 16 GiB e pode mudar o texto. Mantivemos a opção do usuário.

A rotina de documentos usou de 5,9 a 6 mil tokens de entrada e 512 de saída. Os ganhos agregados de curta e longa não se repetiram em nenhuma rodada isolada acima do limiar. No documento maior C perdeu 3,6% para A. O tempo de carregamento caiu para cerca de 24 segundos com a arena completa, ao custo de cerca de 15,5 GiB de working sets. A comparação com o teste de 4.096 está sujeita a configuração e momento diferentes.

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 122,0 | 129,8 | 106,7 | +6,4% | -12,5% | -17,8% |
| Longa | 5 | 116,6 | 122,7 | 139,8 | +5,2% | +19,9% | +13,9% |
| Repetida | 5 | 145,8 | 173,4 | 168,5 | +18,9% | +15,6% | -2,8% |
| Respostas verificáveis | 8 | 107,7 | 114,9 | 129,1 | +6,7% | +19,9% | +12,4% |
| Documento 8K | 5 | 161,6 | 160,9 | 154,7 | -0,4% | -4,3% | -3,9% |

Ganho combinado de B contra A de +5,8%. C contra A teve +2,4% e C contra B teve -3,2%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 27,63 | 15,57 | 7,05 | 10,63 | — | — | 95,6% | — | 0 |
| B1 | 25,45 | 15,56 | 6,62 | 10,61 | — | — | 95,3% | — | 0 |
| C1 | 24,20 | 15,49 | 7,20 | 10,64 | — | — | 96,6% | — | 1544844 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 143,1 | 143,4 | 139,1 | +0,2% | -2,8% | -3,0% |
| Longa | 5 | 151,1 | 157,4 | 160,7 | +4,2% | +6,4% | +2,1% |
| Repetida | 5 | 181,3 | 185,9 | 179,2 | +2,5% | -1,2% | -3,6% |
| Respostas verificáveis | 8 | 136,3 | 131,0 | 138,2 | -3,9% | +1,4% | +5,5% |
| Documento 8K | 5 | 163,1 | 161,3 | 158,1 | -1,1% | -3,1% | -2,0% |

Ganho combinado de B contra A de +2,2%. C contra A teve +1,7% e C contra B teve -0,5%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 25,90 | 15,56 | 6,91 | 10,60 | — | — | 95,3% | — | 0 |
| B2 | 25,96 | 15,57 | 7,02 | 10,58 | — | — | 95,5% | — | 0 |
| C2 | 23,21 | 15,49 | 7,04 | 10,61 | — | — | 95,4% | — | 1528989 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 135,9 | 138,2 | 137,7 | +1,7% | +1,4% | -0,4% |
| Longa | 10 | 135,4 | 143,4 | 151,4 | +5,9% | +11,8% | +5,6% |
| Repetida | 10 | 173,6 | 179,3 | 174,7 | +3,3% | +0,7% | -2,6% |
| Respostas verificáveis | 16 | 122,4 | 124,2 | 134,8 | +1,5% | +10,1% | +8,5% |
| Documento 8K | 10 | 162,1 | 161,2 | 156,3 | -0,6% | -3,6% | -3,0% |

Ganho combinado de B contra A de +3,8%. C contra A teve +6,5% e C contra B teve +2,6%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 278,8 | 220 | 1163 | 1466 | 110,2 | 46,3% | — |
| B | Curta | 293,4 | 211 | 1128 | 1437 | 113,5 | 46,8% | — |
| C | Curta | 266,9 | 228 | 1150 | 1516 | 111,3 | 44,3% | — |
| A | Longa | 1642,9 | 1714 | 2621 | 2904 | 48,8 | 55,0% | — |
| B | Longa | 1641,2 | 1718 | 2650 | 2797 | 48,3 | 58,7% | — |
| C | Longa | 1531,5 | 1829 | 2675 | 5684 | 47,9 | 58,9% | — |
| A | Repetida | 216,0 | 36 | 399 | 529 | 160,4 | 69,8% | — |
| B | Repetida | 211,0 | 37 | 386 | 551 | 165,7 | 70,1% | — |
| C | Repetida | 197,2 | 38 | 398 | 426 | 160,9 | 72,0% | — |
| A | Respostas verificáveis | 271,4 | 212 | 232 | 406 | 13,9 | 40,9% | 14/16 |
| B | Respostas verificáveis | 277,7 | 207 | 229 | 344 | 14,2 | 38,6% | 14/16 |
| C | Respostas verificáveis | 281,4 | 211 | 227 | 261 | 14,1 | 33,3% | 14/16 |
| A | Documento 8K | 1744,7 | 3429 | 6575 | 7078 | 77,9 | 62,8% | — |
| B | Documento 8K | 1732,7 | 3453 | 6698 | 8175 | 76,4 | 63,4% | — |
| C | Documento 8K | 1633,8 | 3713 | 6934 | 8164 | 73,8 | 61,5% | — |



## Compilação e reuso em 4.096

Campanha `484a88ff-8aca-49ef-9359-fb2bacced185`, 992 s, sem interface. O mesmo executável CUDA especializado em Q3_K serve aos dois contextos porque a projeção de especialistas tem dimensões fixas. O plano e a aprovação são específicos ao contexto. A imagem de 128 threads foi escolhida após o teste contra D (+1,26% para 128 e −0,43% para 256). Nenhum perfil alternativo atingiu o ganho mínimo com os limites de latência. O perfil oficial e o de B foram iguais.

O agregado de C perdeu 22,9% para A. A referência de 141,0 e 154,4 tokens/s nesta sessão usou a arena completa. As duas séries de 4.096 usam o mesmo modelo e perfil, porém com disponibilidade de memória distinta. Comparar os dois kernels por simples subtração das taxas entre campanhas confundiria o efeito da alteração com a mudança da arena de especialistas. Em todos os quadros, um traço representa dado ausente. O modo de arena completa não produz o contador de arquivo do modo parcial.

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 141,4 | 142,0 | 120,3 | +0,4% | -14,9% | -15,3% |
| Longa | 5 | 147,6 | 148,5 | 116,3 | +0,6% | -21,2% | -21,7% |
| Repetida | 5 | 177,9 | 182,0 | 135,9 | +2,3% | -23,6% | -25,3% |
| Respostas verificáveis | 8 | 141,2 | 131,6 | 92,2 | -6,8% | -34,7% | -30,0% |

Ganho combinado de B contra A de +0,5%. C contra A teve -18,1% e C contra B teve -18,5%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 26,01 | 15,47 | 7,19 | 10,50 | — | 4391 | 95,1% | — | 0 |
| B1 | 26,08 | 15,47 | 7,30 | 10,49 | — | 4389 | 95,1% | — | 0 |
| C1 | 26,21 | 15,40 | 6,50 | 10,52 | — | 4415 | 95,0% | — | 730478 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 140,6 | 142,3 | 110,7 | +1,2% | -21,3% | -22,2% |
| Longa | 5 | 158,9 | 147,5 | 112,3 | -7,2% | -29,3% | -23,9% |
| Repetida | 5 | 184,8 | 181,9 | 165,8 | -1,6% | -10,3% | -8,9% |
| Respostas verificáveis | 8 | 138,7 | 135,5 | 133,3 | -2,3% | -3,9% | -1,6% |

Ganho combinado de B contra A de -3,1%. C contra A teve -25,4% e C contra B teve -23,0%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 25,94 | 15,48 | 7,06 | 10,52 | — | 4408 | 95,3% | — | 0 |
| B2 | 25,43 | 15,48 | 7,15 | 10,57 | — | 4389 | 95,1% | — | 0 |
| C2 | 24,13 | 15,40 | 6,97 | 10,50 | — | 4395 | 95,2% | — | 734981 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 141,0 | 142,2 | 113,3 | +0,8% | -19,6% | -20,3% |
| Longa | 10 | 154,4 | 147,6 | 114,3 | -4,5% | -26,0% | -22,5% |
| Repetida | 10 | 181,6 | 181,9 | 159,9 | +0,2% | -11,9% | -12,1% |
| Respostas verificáveis | 16 | 140,8 | 134,7 | 119,2 | -4,4% | -15,4% | -11,5% |

Ganho combinado de B contra A de -1,9%. C contra A teve -22,9% e C contra B teve -21,4%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 289,1 | 215 | 1120 | 1149 | 114,3 | 45,7% | — |
| B | Curta | 281,7 | 219 | 1113 | 1204 | 115,0 | 45,3% | — |
| C | Curta | 275,1 | 222 | 1339 | 1604 | 95,6 | 45,5% | — |
| A | Longa | 762,6 | 3658 | 4494 | 4628 | 28,5 | 55,7% | — |
| B | Longa | 758,5 | 3700 | 4547 | 5056 | 28,2 | 54,7% | — |
| C | Longa | 754,8 | 3708 | 4786 | 5182 | 26,8 | 55,0% | — |
| A | Repetida | 218,9 | 37 | 384 | 408 | 166,7 | 71,8% | — |
| B | Repetida | 214,2 | 36 | 380 | 403 | 168,6 | 71,7% | — |
| C | Repetida | 211,9 | 37 | 429 | 538 | 149,2 | 74,3% | — |
| A | Respostas verificáveis | 292,8 | 204 | 218 | 437 | 15,3 | 44,9% | 14/16 |
| B | Respostas verificáveis | 288,4 | 198 | 212 | 246 | 15,1 | 40,9% | 14/16 |
| C | Respostas verificáveis | 267,2 | 208 | 231 | 385 | 13,6 | 40,9% | 14/16 |



## Operação da funcionalidade

1. Abra **Motores de inferência** na barra principal. A consulta ao inventário, ao histórico e à prévia é passiva. A memória disponível é uma fotografia, atualizada ao recarregar o painel. A identificação combina sistema, arquitetura, CPU, SIMD, RAM, UUID da GPU, versão do driver e capacidade de computação. O UUID entra no hash local do dispositivo.
2. Selecione o GGUF Qwen4 GSQ-RCO Q3_K já preparado pelo Strata. A prévia mostra arquitetura, quantização, memória estimada e gargalo provável. O modo curto usa a sonda de 4K. A comparação completa adiciona o histórico e os textos de até 3.072 tokens. O modo 8K usa o perfil da janela maior. A estimativa de KV considera 10 camadas de atenção, 2 cabeças KV, 256 elementos, K e V INT8 com escalas. O resto do orçamento é dividido entre pesos residentes, slots da GPU, RAM e leitura de arquivo pelo gerenciador de especialistas do Strata.
3. Pare uma sessão Strata ativa. Defina de 5 a 360 minutos, o piso de RAM livre e, se quiser, um teto para a VRAM total. A ação **Construir e testar** inicia o trabalho. É possível mudar de seção sem interromper o trabalho. Uma sessão Strata concorrente fica bloqueada. Programas externos e outros provedores ainda podem consumir memória. Os limites são monitorados por amostragem, sem garantia de conter picos entre leituras.
4. Veja fase, tempo, telemetria, logs e motivos de rejeição. **Cancelar** interrompe novas requisições e aciona a parada do processo privado. Uma interrupção abrupta é reconhecida na próxima consulta ao histórico quando a trava não existe mais. Não há retomada automática.
5. **Aplicar** requer aprovação da campanha, revisão atual e confirmação por clique. **Restaurar** troca o vínculo pelo anterior se ainda for válido. O retorno ao padrão remove a sobreposição. O serviço não reescreve o perfil. Quando a referência está instável ou um critério falha, o candidato permanece no histórico sem autorização de uso.
6. Somente sessões de texto do Strata com o mesmo modelo, contexto e modo automático de escolha de drafting são elegíveis. O perfil manual MTP continua respeitado por esse modo. A ativação verifica de novo arquivos, perfil, política, kit e hardware. Esta leitura integral custa tempo e pode aumentar substancialmente a primeira carga de cada sessão com motor aplicado. Visão, escolha explícita de outro drafting, outras janelas e outros provedores seguem seus caminhos normais. O sistema só repete a tentativa de inicialização no motor oficial antes de enviar a primeira solicitação. Não há repetição automática de uma ferramenta do Agente.

### Persistência, segurança e limites

O comando Tauri `engine_request` está limitado à WebView principal local do desktop com daemon embutido. O painel não precisa de Node.js. O Control continua usando o Python da instalação do Strata. O cliente não fornece código, comandos, diretórios de compilação ou parâmetros livres ao compilador. O código CUDA e as opções são fechados. O processo filho do NVRTC usa o próprio executável, ambiente reduzido, limite de tempo e Job Object no Windows. O servidor de medição é temporário, vinculado ao loopback com chave por ensaio e usa o mesmo provedor de streaming. As ações de construção e ativação não foram publicadas na API HTTP nem como ferramentas do Agente.

Na raiz de dados, `engines/engines.sqlite` guarda campanhas, módulos, vínculos revisionados e trocas. `engines/objects` contém CUBINs nomeados pelo hash e `engines/runs/<id>` contém o relatório, amostras NDJSON e trechos selecionados dos logs. O módulo e o manifesto precisam corresponder ao conteúdo aprovado e ao selo local DPAPI. Alteração de pesos, template, perfil, configuração de drafting, versão do kit, código CUDA ou driver pode impedir o uso. O carregamento preserva um handle de leitura. O cache de compilação pode reutilizar uma imagem se a chave coincidir, mas sempre repete auditoria e medições em uma construção nova. Um binário corrompido de entrada autenticada é isolado na próxima construção explícita. O histórico não é um instalador de código de terceiros.

A entrega é uma especialização executável de nível 2 sobre Strata, para Windows x64, NVIDIA sm_120, uma GPU, Qwen4 35B A3B GSQ-RCO Q3_K e os componentes CUDA 13 da versão testada. Outros formatos, MLX, llama.cpp, Ollama, Intel, AMD e Apple Silicon não recebem o CUBIN. A tela permite inventário e informa bloqueios. O modo de construção não é um compilador universal de grafos ou um runtime de nível 3. As políticas de cache de especialistas, roteamento, KV e MTP continuam sendo as do Strata. O construtor seleciona memória e variantes e substitui a projeção elegível do caminho nativo. Os contadores medem entradas dessa operação, não cobertura de todos os FLOPs do modelo. Não há isolamento de driver nem AppContainer dedicado. A proteção local não cobre um invasor com o mesmo usuário, acesso ao ambiente de build ou privilégios de administrador. O portátil de teste é local e não foi assinado para distribuição pública.

### Verificações reais da integração

A instalação do usuário não recebeu nenhum vínculo. Para testar o caminho de aprovação que uma campanha reprovada não libera, [o teste físico isolado](../crates/daemon/src/engines/lifecycle_tests.rs) criou uma autorização de teste em um banco descartável e compilou um módulo real. Primeiro verificou que o estado `no_gain` não pode ser aplicado. A autorização de teste não contém medições e não participa de nenhuma tabela de velocidade. A chamada com streaming do Chat retornou a resposta esperada e o provedor `chat_with_tools` usado pelo Agente concluiu a segunda solicitação. O log registrou os acumulados de 10.987 e 13.970 entradas. Não se executou ferramenta externa. O teste verificou a recusa de restauração com sessão ativa, a volta ao Strata após danificar somente o objeto isolado e a restauração da revisão original. Duração total de 608,33 s, incluindo três verificações de conteúdo sob carga de compilação. Evidência em `output/engine-lab/lifecycle.log`.

No primeiro desktop em modo release, o teste de cancelamento `906bce17` navegou por Chat, Agente e Motores antes de cancelar na carga do modelo. O trabalho parou aos 80 s e liberou o processo. O teste `9e50dff9` pediu um piso de 40.000 MiB de RAM em uma máquina com menos memória e terminou com erro explícito, sem gerar recomendação. A interrupção forçada `eef87094` fechou apenas a instância privada durante a verificação. O cliente CDP perdeu a conexão como esperado. A reabertura reconheceu os três estados `cancelled`, `failed` e `interrupted`. Duas inicializações limpas passaram sem iniciar job nem sessão de inferência e o banco ficou sem vínculo.


## Validação do portátil e controle do cache

A primeira execução completa na interface, `19b67fd8-acd4-44c6-ae8a-f1a80ff9f394`, foi invalidada após 1.395 s. O segundo pedido de JSON geral de A1 recuperou tokens de uma conversa anterior, apesar dos pedidos intercalados. O Strata dimensiona o armazenamento de conversas na RAM conforme a disponibilidade. O erro `Unexpected cache usage in json-1` interrompeu o ensaio. Essa tentativa não entra nas estatísticas abaixo.

Corrigimos a configuração privada de **todas** as variantes e passamos a exigir `--conversation-cache-mib 0` na linha de lançamento. Essa opção atua após a decisão de drafting, apenas nos testes. O cache do prefixo da conversa imediata continua presente nas repetições. Cada amostra informa o número de tokens reutilizados. Qualquer cache fora desse grupo ou contagens distintas entre os pares invalidam a comparação. Nenhuma opção de cache foi adicionada ao uso normal.

A nova sonda de 4K sem interface, `cd8fd0c3-ff1d-4529-ae13-2e9a35be49c4`, levou 999 s. Selecionou 128 threads e conservou o perfil. C perdeu 3,2% contra A. O teste completo da interface escolheu outros finalistas. Por isso a sonda inicial não estima isoladamente o custo da WebView.

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 141,6 | 124,6 | 131,9 | -12,0% | -6,8% | +5,9% |
| Longa | 10 | 151,0 | 144,5 | 151,9 | -4,3% | +0,6% | +5,1% |
| Repetida | 10 | 181,5 | 156,8 | 151,7 | -13,6% | -16,4% | -3,3% |
| Respostas verificáveis | 16 | 133,1 | 130,4 | 133,8 | -2,0% | +0,6% | +2,6% |

Ganho combinado de B contra A de -8,2%. C contra A teve -3,2% e C contra B teve +5,5%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 294,1 | 211 | 1108 | 1500 | 115,5 | 45,5% | — |
| B | Curta | 288,0 | 214 | 1238 | 1595 | 103,4 | 44,8% | — |
| C | Curta | 279,6 | 219 | 1175 | 1528 | 109,1 | 45,7% | — |
| A | Longa | 772,9 | 3636 | 4452 | 4596 | 28,8 | 55,5% | — |
| B | Longa | 771,7 | 3625 | 4512 | 4790 | 28,4 | 54,9% | — |
| C | Longa | 765,5 | 3676 | 4534 | 4949 | 28,2 | 57,7% | — |
| A | Repetida | 215,1 | 35 | 380 | 526 | 168,2 | 73,9% | — |
| B | Repetida | 218,8 | 35 | 436 | 588 | 146,9 | 69,0% | — |
| C | Repetida | 215,5 | 36 | 450 | 540 | 142,3 | 68,8% | — |
| A | Respostas verificáveis | 298,6 | 197 | 210 | 252 | 14,4 | 36,4% | 14/16 |
| B | Respostas verificáveis | 281,6 | 212 | 238 | 272 | 14,0 | 39,1% | 14/16 |
| C | Respostas verificáveis | 296,4 | 200 | 220 | 440 | 15,0 | 44,9% | 14/16 |



## Aplicativo empacotado com a janela aberta em português

Campanha `adb53c53-c7b0-4779-a8be-00ca41138f64` disparada pelo botão do desktop extraído do ZIP corrigido. Duração de 3.758 s. A seleção de 8K e a volta a 4K atualizaram a prévia sem iniciar nenhum trabalho. O modelo e a versão do driver apareceram no painel. O teste usou perfil da WebView, configurações, downloads e derivados Strata isolados. Os pesos do catálogo original ficaram protegidos em leitura. O PATH do desktop continha somente pastas do Windows. O processo de automação do teste é externo ao aplicativo.

A usou o perfil instalado. O prefill automático ganhou 6,96% na triagem e passou os limites dessa etapa. Tornou-se B. C usou esse mesmo perfil e a imagem de 256 threads. Os dois módulos vieram do cache autenticado e foram reauditados. A variante de 128 comparou 147.617.792 valores e a de 256 comparou 152.739.840, sem divergências. Frente a D, C de 256 threads marcou +4,42%, abaixo de 5%. No histórico, os três pedidos de C atingiram 185,2, 200,6 e 192,5 tokens/s. O máximo isolado superou 200,2. **A mediana de C ficou 1,4 token/s abaixo dos 193,9 históricos.** A mediana de B foi de 197,5 nesse teste específico.

Nas 118 solicitações de C1 e C2, incluindo aquecimento, o contador da GPU avançou a cada conclusão. Foram 37.040.948 entradas de especialistas executadas, com o log de carga da imagem de 256 threads nas duas partidas. Os controles não carregaram o módulo. As três alternativas tiveram 14/16 acertos objetivos e 30/30 JSON válidos. Entre A e C divergiram 51 hashes de respostas por rodada, inclusive variações de texto já observadas entre execuções da referência.

O valor combinado de C ficou **5,2% abaixo de A** e 1,5% acima de B. Na rodada 1, com arena completa, C perdeu 5,0% contra A. Na rodada inversa a residência parcial foi de 7,25 GiB em A e 9,19 GiB em C. A diferença superior a 1 GiB também bloqueou a recomendação. B obteve o menor tempo até o primeiro token em entradas longas. O TTFT mediano de 4.123 ms em A caiu para 2.037 ms em B e ficou em 2.725 ms em C. O painel mostrou “Sem ganho comprovado. A configuração atual foi mantida.” e bloqueou a aplicação.

### Reprodução histórica

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 118,9 | 120,0 | 121,6 | +0,9% | +2,3% | +1,3% |
| Longa | 3 | 113,7 | 118,5 | 108,8 | +4,2% | -4,3% | -8,2% |
| Repetida | 3 | 147,7 | 148,9 | 138,2 | +0,8% | -6,4% | -7,2% |
| Respostas verificáveis | 8 | 101,1 | 95,5 | 95,3 | -5,6% | -5,7% | -0,2% |
| JSON 60, agregado | 3 | 186,7 | 197,5 | 192,5 | +5,8% | +3,1% | -2,5% |
| JSON geral | 1 | 186,5 | 195,9 | 185,2 | +5,0% | -0,7% | -5,5% |
| JSON papelaria | 1 | 198,5 | 197,5 | 200,6 | -0,5% | +1,1% | +1,6% |
| JSON ferramentas | 1 | 186,7 | 199,5 | 192,5 | +6,9% | +3,1% | -3,5% |

Ganho combinado de B contra A de +2,6%. C contra A teve -1,1% e C contra B teve -3,5%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 22,93 | 15,48 | 6,12 | 10,62 | — | 4388 | 95,2% | — | 0 |
| historico-B | 25,14 | 15,63 | 6,25 | 10,62 | — | 4377 | 96,3% | — | 0 |
| historico-C | 21,28 | 15,55 | 6,55 | 10,67 | — | 4425 | 96,1% | — | 2705271 |

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 257,4 | 241 | 1312 | 1812 | 97,6 | 45,6% | — |
| B | Curta | 260,3 | 238 | 1283 | 1944 | 99,8 | 46,4% | — |
| C | Curta | 262,6 | 232 | 1275 | 1757 | 100,4 | 46,1% | — |
| A | Longa | 700,0 | 4116 | 5239 | 5540 | 24,4 | 51,4% | — |
| B | Longa | 1290,9 | 2165 | 3138 | 3902 | 40,8 | 54,3% | — |
| C | Longa | 1334,2 | 2094 | 3202 | 4036 | 40,0 | 55,2% | — |
| A | Repetida | 196,9 | 42 | 470 | 477 | 136,1 | 73,3% | — |
| B | Repetida | 208,3 | 41 | 457 | 539 | 139,9 | 70,3% | — |
| C | Repetida | 216,5 | 38 | 499 | 507 | 128,2 | 76,3% | — |
| A | Respostas verificáveis | 212,1 | 273 | 306 | 336 | 11,4 | 40,9% | 7/8 |
| B | Respostas verificáveis | 186,2 | 294 | 323 | 417 | 10,6 | 40,9% | 7/8 |
| C | Respostas verificáveis | 201,8 | 288 | 315 | 345 | 10,0 | 40,0% | 7/8 |
| A | JSON 60, agregado | 232,6 | 249 | 13331 | 14322 | 183,6 | 84,3% | 3/3 |
| B | JSON 60, agregado | 225,4 | 258 | 12236 | 12817 | 193,7 | 87,0% | 3/3 |
| C | JSON 60, agregado | 231,7 | 258 | 13461 | 14193 | 189,2 | 86,1% | 3/3 |
| A | JSON geral | 200,5 | 277 | 13331 | 13331 | 182,7 | 84,6% | 1/1 |
| B | JSON geral | 200,2 | 278 | 12228 | 12228 | 191,6 | 87,9% | 1/1 |
| C | JSON geral | 186,3 | 296 | 13461 | 13461 | 181,3 | 86,8% | 1/1 |
| A | JSON papelaria | 242,2 | 244 | 13098 | 13098 | 194,9 | 85,3% | 1/1 |
| B | JSON papelaria | 232,1 | 256 | 12817 | 12817 | 193,7 | 85,7% | 1/1 |
| C | JSON papelaria | 232,4 | 258 | 12826 | 12826 | 196,7 | 87,0% | 1/1 |
| A | JSON ferramentas | 232,6 | 249 | 14322 | 14322 | 183,6 | 83,0% | 1/1 |
| B | JSON ferramentas | 225,4 | 258 | 12236 | 12236 | 195,4 | 87,5% | 1/1 |
| C | JSON ferramentas | 231,7 | 251 | 14193 | 14193 | 189,2 | 84,7% | 1/1 |

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 129,4 | 110,3 | 114,3 | -14,8% | -11,7% | +3,6% |
| Longa | 5 | 120,7 | 124,8 | 123,4 | +3,4% | +2,2% | -1,1% |
| Repetida | 5 | 157,8 | 161,5 | 147,3 | +2,3% | -6,7% | -8,8% |
| Código | 5 | 149,6 | 156,6 | 156,8 | +4,7% | +4,8% | +0,1% |
| Português | 5 | 107,4 | 113,9 | 114,4 | +6,1% | +6,5% | +0,4% |
| Inédita 512 | 5 | 106,1 | 110,6 | 103,1 | +4,2% | -2,8% | -6,8% |
| Inédita 2.048 | 5 | 111,2 | 113,1 | 103,5 | +1,7% | -6,9% | -8,5% |
| Respostas verificáveis | 8 | 101,3 | 103,8 | 103,1 | +2,4% | +1,7% | -0,7% |
| JSON 60, agregado | 15 | 195,8 | 197,1 | 197,4 | +0,7% | +0,8% | +0,2% |
| JSON geral | 5 | 188,4 | 185,9 | 197,4 | -1,3% | +4,8% | +6,2% |
| JSON papelaria | 5 | 199,7 | 199,2 | 199,9 | -0,3% | +0,1% | +0,4% |
| JSON ferramentas | 5 | 191,5 | 187,3 | 192,7 | -2,2% | +0,6% | +2,9% |

Ganho combinado de B contra A de -6,1%. C contra A teve -5,0% e C contra B teve +1,2%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 22,05 | 15,48 | 5,68 | 10,67 | — | 4416 | 96,3% | — | 0 |
| B1 | 24,62 | 15,63 | 5,44 | 10,69 | — | 4422 | 97,2% | — | 0 |
| C1 | 23,09 | 15,55 | 4,25 | 10,71 | — | 4446 | 97,2% | — | 18780142 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 117,5 | 103,3 | 101,7 | -12,1% | -13,4% | -1,5% |
| Longa | 5 | 121,0 | 113,9 | 111,8 | -5,9% | -7,6% | -1,8% |
| Repetida | 5 | 160,0 | 153,6 | 154,4 | -4,0% | -3,5% | +0,5% |
| Código | 5 | 138,7 | 147,9 | 121,4 | +6,6% | -12,5% | -17,9% |
| Português | 5 | 106,7 | 113,9 | 103,4 | +6,7% | -3,1% | -9,2% |
| Inédita 512 | 5 | 103,2 | 105,9 | 101,3 | +2,6% | -1,8% | -4,3% |
| Inédita 2.048 | 5 | 114,1 | 116,4 | 112,3 | +2,0% | -1,6% | -3,5% |
| Respostas verificáveis | 8 | 54,0 | 58,4 | 37,8 | +8,2% | -30,0% | -35,4% |
| JSON 60, agregado | 15 | 193,1 | 194,0 | 188,4 | +0,5% | -2,4% | -2,9% |
| JSON geral | 5 | 190,8 | 186,4 | 177,6 | -2,3% | -6,9% | -4,7% |
| JSON papelaria | 5 | 197,7 | 198,5 | 195,1 | +0,4% | -1,3% | -1,7% |
| JSON ferramentas | 5 | 187,1 | 182,9 | 187,8 | -2,2% | +0,4% | +2,7% |

Ganho combinado de B contra A de -9,0%. C contra A teve -10,6% e C contra B teve -1,7%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 41,73 | 8,52 | 9,09 | 10,58 | 7,25 | 4358 | 95,5% | 0 | 0 |
| B2 | 45,72 | 10,46 | 7,71 | 10,63 | 9,05 | 4366 | 95,5% | 0 | 0 |
| C2 | 46,95 | 10,56 | 7,71 | 10,61 | 9,19 | 4373 | 94,3% | 0 | 18260806 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 120,0 | 105,4 | 108,2 | -12,1% | -9,9% | +2,6% |
| Longa | 10 | 120,8 | 120,2 | 120,6 | -0,6% | -0,2% | +0,4% |
| Repetida | 10 | 158,9 | 158,6 | 149,6 | -0,2% | -5,9% | -5,7% |
| Código | 10 | 142,9 | 148,9 | 125,5 | +4,2% | -12,2% | -15,7% |
| Português | 10 | 106,7 | 113,9 | 105,1 | +6,7% | -1,5% | -7,7% |
| Inédita 512 | 10 | 104,1 | 106,5 | 102,2 | +2,3% | -1,8% | -4,0% |
| Inédita 2.048 | 10 | 112,7 | 115,5 | 105,6 | +2,5% | -6,3% | -8,6% |
| Respostas verificáveis | 16 | 70,0 | 73,8 | 52,9 | +5,5% | -24,4% | -28,3% |
| JSON 60, agregado | 30 | 194,0 | 194,3 | 191,2 | +0,2% | -1,4% | -1,6% |
| JSON geral | 10 | 189,6 | 186,2 | 189,4 | -1,8% | -0,1% | +1,7% |
| JSON papelaria | 10 | 198,4 | 198,8 | 197,9 | +0,3% | -0,2% | -0,5% |
| JSON ferramentas | 10 | 188,3 | 186,8 | 188,4 | -0,8% | +0,0% | +0,9% |

Ganho combinado de B contra A de -6,5%. C contra A teve -5,2% e C contra B teve +1,5%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 271,1 | 225 | 1283 | 1954 | 99,8 | 46,8% | — |
| B | Curta | 248,6 | 246 | 1431 | 1819 | 89,4 | 44,0% | — |
| C | Curta | 252,9 | 244 | 1417 | 2017 | 90,4 | 45,8% | — |
| A | Longa | 682,2 | 4123 | 5186 | 5773 | 24,7 | 55,9% | — |
| B | Longa | 1374,4 | 2037 | 3122 | 4178 | 41,0 | 56,4% | — |
| C | Longa | 1036,2 | 2725 | 3767 | 4827 | 34,0 | 57,7% | — |
| A | Repetida | 188,0 | 41 | 437 | 534 | 146,6 | 72,2% | — |
| B | Repetida | 202,1 | 37 | 432 | 458 | 148,1 | 74,3% | — |
| C | Repetida | 186,5 | 39 | 458 | 524 | 139,8 | 69,4% | — |
| A | Código | 182,1 | 319 | 7498 | 8740 | 136,6 | 82,2% | — |
| B | Código | 185,3 | 315 | 7179 | 8732 | 142,7 | 83,3% | — |
| C | Código | 158,0 | 365 | 8556 | 9507 | 119,7 | 83,1% | — |
| A | Português | 153,6 | 387 | 9737 | 10577 | 102,2 | 50,0% | — |
| B | Português | 155,4 | 383 | 9247 | 11794 | 109,1 | 50,1% | — |
| C | Português | 139,4 | 435 | 9935 | 11193 | 100,4 | 50,6% | — |
| A | Inédita 512 | 188,0 | 286 | 5182 | 5627 | 98,8 | 48,3% | — |
| B | Inédita 512 | 185,4 | 293 | 5114 | 6977 | 100,1 | 48,1% | — |
| C | Inédita 512 | 173,0 | 311 | 5306 | 6226 | 96,5 | 49,7% | — |
| A | Inédita 2.048 | 215,2 | 246 | 18464 | 19985 | 110,9 | 51,8% | — |
| B | Inédita 2.048 | 226,0 | 237 | 17964 | 23691 | 114,0 | 52,0% | — |
| C | Inédita 2.048 | 216,8 | 249 | 19641 | 21421 | 104,3 | 51,8% | — |
| A | Respostas verificáveis | 204,7 | 268 | 315 | 391 | 10,4 | 40,9% | 14/16 |
| B | Respostas verificáveis | 189,6 | 293 | 332 | 531 | 9,7 | 43,5% | 14/16 |
| C | Respostas verificáveis | 200,4 | 281 | 335 | 408 | 10,1 | 42,9% | 14/16 |
| A | JSON 60, agregado | 219,9 | 264 | 13207 | 14928 | 189,6 | 85,3% | 30/30 |
| B | JSON 60, agregado | 213,1 | 268 | 13560 | 15990 | 190,3 | 83,7% | 30/30 |
| C | JSON 60, agregado | 214,5 | 271 | 13494 | 14743 | 187,0 | 85,0% | 30/30 |
| A | JSON geral | 192,7 | 292 | 12905 | 13721 | 185,5 | 87,0% | 10/10 |
| B | JSON geral | 191,3 | 292 | 13681 | 16999 | 182,0 | 83,0% | 10/10 |
| C | JSON geral | 193,8 | 286 | 13021 | 14372 | 184,7 | 86,7% | 10/10 |
| A | JSON papelaria | 239,7 | 247 | 12796 | 13638 | 194,5 | 85,8% | 10/10 |
| B | JSON papelaria | 229,1 | 258 | 13009 | 15226 | 195,1 | 84,7% | 10/10 |
| C | JSON papelaria | 230,1 | 262 | 13223 | 13652 | 193,6 | 85,6% | 10/10 |
| A | JSON ferramentas | 220,4 | 264 | 13799 | 16010 | 184,6 | 83,1% | 10/10 |
| B | JSON ferramentas | 216,1 | 270 | 14082 | 15990 | 182,6 | 83,5% | 10/10 |
| C | JSON ferramentas | 220,2 | 265 | 14132 | 17215 | 184,9 | 82,9% | 10/10 |



## Documentos maiores com a interface aberta

Campanha `47caf206-d25a-458e-a4d2-5d80195399c6`, 1.638 s. Com 8K de contexto, cerca de 5.950 tokens de entrada e 512 de saída, C atingiu 124,8 tokens/s contra 134,1 em A. A diferença foi de −6,9%. O indicador combinado de curtas e longas do mesmo ensaio ficou em −6,8%. O serviço manteve o padrão.

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 110,4 | 113,7 | 122,3 | +3,0% | +10,8% | +7,6% |
| Longa | 5 | 117,4 | 116,4 | 114,9 | -0,9% | -2,1% | -1,3% |
| Repetida | 5 | 135,1 | 160,4 | 162,2 | +18,7% | +20,1% | +1,1% |
| Respostas verificáveis | 8 | 61,1 | 59,7 | 65,8 | -2,3% | +7,8% | +10,3% |
| Documento 8K | 5 | 133,9 | 129,7 | 130,9 | -3,1% | -2,2% | +0,9% |

Ganho combinado de B contra A de +1,1%. C contra A teve +4,1% e C contra B teve +3,0%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 43,23 | 9,39 | 8,71 | 10,77 | 8,06 | 4441 | 95,0% | 0 | 0 |
| B1 | 44,04 | 10,18 | 7,83 | 10,66 | 8,79 | 4341 | 94,0% | 0 | 0 |
| C1 | 44,60 | 10,34 | 8,00 | 10,66 | 8,95 | 4333 | 94,8% | 0 | 1530206 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 101,7 | 96,1 | 93,5 | -5,5% | -8,1% | -2,7% |
| Longa | 5 | 123,7 | 96,5 | 81,3 | -22,0% | -34,3% | -15,8% |
| Repetida | 5 | 119,7 | 115,0 | 122,3 | -3,9% | +2,2% | +6,3% |
| Respostas verificáveis | 8 | 61,4 | 67,4 | 38,4 | +9,8% | -37,5% | -43,0% |
| Documento 8K | 5 | 134,3 | 132,1 | 116,4 | -1,6% | -13,3% | -11,9% |

Ganho combinado de B contra A de -14,1%. C contra A teve -22,3% e C contra B teve -9,5%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 46,10 | 9,37 | 8,79 | 10,79 | 8,05 | 4455 | 95,1% | 0 | 0 |
| B2 | 44,73 | 10,31 | 7,98 | 10,65 | 8,93 | 4328 | 95,3% | 0 | 0 |
| C2 | 43,89 | 10,35 | 7,21 | 10,64 | 9,01 | 4333 | 93,3% | 0 | 1491384 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 106,1 | 112,0 | 99,8 | +5,6% | -5,9% | -10,9% |
| Longa | 10 | 118,5 | 108,9 | 109,5 | -8,1% | -7,6% | +0,5% |
| Repetida | 10 | 129,4 | 145,4 | 147,9 | +12,4% | +14,3% | +1,7% |
| Respostas verificáveis | 16 | 61,4 | 62,4 | 43,3 | +1,6% | -29,4% | -30,5% |
| Documento 8K | 10 | 134,1 | 130,0 | 124,8 | -3,1% | -6,9% | -4,0% |

Ganho combinado de B contra A de -1,5%. C contra A teve -6,8% e C contra B teve -5,4%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 250,7 | 246 | 1451 | 2456 | 88,3 | 46,2% | — |
| B | Curta | 237,6 | 256 | 1388 | 3123 | 92,2 | 44,9% | — |
| C | Curta | 242,1 | 252 | 1526 | 2383 | 83,9 | 45,4% | — |
| A | Longa | 1384,8 | 2032 | 3049 | 4242 | 42,0 | 54,9% | — |
| B | Longa | 1386,5 | 2031 | 3246 | 4385 | 39,5 | 56,3% | — |
| C | Longa | 1068,7 | 2643 | 3811 | 5190 | 33,6 | 54,9% | — |
| A | Repetida | 199,2 | 37 | 523 | 720 | 122,4 | 71,6% | — |
| B | Repetida | 188,3 | 39 | 471 | 1067 | 136,2 | 71,8% | — |
| C | Repetida | 193,8 | 38 | 464 | 612 | 138,0 | 74,8% | — |
| A | Respostas verificáveis | 194,9 | 287 | 340 | 536 | 9,4 | 41,8% | 13/16 |
| B | Respostas verificáveis | 190,2 | 317 | 362 | 396 | 9,4 | 38,6% | 14/16 |
| C | Respostas verificáveis | 196,2 | 294 | 356 | 428 | 8,9 | 34,1% | 14/16 |
| A | Documento 8K | 1642,0 | 3644 | 7469 | 8093 | 68,5 | 63,2% | — |
| B | Documento 8K | 2419,2 | 2487 | 6405 | 6697 | 79,9 | 64,4% | — |
| C | Documento 8K | 1739,5 | 3927 | 8090 | 10665 | 64,6 | 61,2% | — |



## Repetição sem janela com os mesmos finalistas

Para separar a troca de finalistas do efeito da interface, repeti a campanha final em modo release, sem WebView, após os testes no pacote. O [teste Rust de repetição](../crates/daemon/src/engines/lifecycle_tests.rs) verificou o manifesto, perfil, hardware e pesos, recompilou a fonte local e exigiu o mesmo SHA-256 do CUBIN. O ensaio `replay-9333f465-d53d-466c-80ad-55867373ae9b` levou 3.010,69 s e empregou as mesmas definições de A, B e C, na mesma ordem. Cada rodada teve um processo novo por alternativa e um aquecimento. Comparei hash dos prompts, tamanhos, limites, cache, drafting efetivo, perfil e imagem. A duração informada pelo teste inclui a preparação inicial.

O quadro mostra as medianas de decode em tokens/s. Cada Δ usa a execução sem janela do **mesmo** motor como denominador. O teste sem janela ocorreu mais tarde. RAM livre, tamanho da arena de especialistas e atividade de outros aplicativos variaram. Os deltas não isolam o custo de desenhar a interface.


| Cenário | A sem UI | A com UI | Δ A | B sem UI | B com UI | Δ B | C sem UI | C com UI | Δ C |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Curta | 107,7 | 120,0 | +11,4% | 119,3 | 105,4 | -11,6% | 127,5 | 108,2 | -15,2% |
| Longa | 140,9 | 120,8 | -14,3% | 130,2 | 120,2 | -7,7% | 136,9 | 120,6 | -11,9% |
| Repetição | 144,4 | 158,9 | +10,0% | 124,7 | 158,6 | +27,2% | 164,4 | 149,6 | -9,0% |
| Verificáveis | 54,4 | 70,0 | +28,7% | 64,0 | 73,8 | +15,2% | 67,3 | 52,9 | -21,4% |
| Português | 130,9 | 106,7 | -18,5% | 135,0 | 113,9 | -15,6% | 134,3 | 105,1 | -21,7% |
| Código | 146,1 | 142,9 | -2,2% | 152,8 | 148,9 | -2,6% | 154,5 | 125,5 | -18,8% |
| Inédita 512 | 127,2 | 104,1 | -18,2% | 129,9 | 106,5 | -18,1% | 131,3 | 102,2 | -22,2% |
| Inédita 2.048 | 143,8 | 112,7 | -21,7% | 143,7 | 115,5 | -19,6% | 143,4 | 105,6 | -26,4% |
| JSON 60 | 202,4 | 194,0 | -4,2% | 203,8 | 194,3 | -4,6% | 203,3 | 191,2 | -6,0% |

**Rodada 1**. C versus A teve +14,9% sem a janela e -5,0% com ela. C versus B teve +0,2% e +1,2%, respectivamente.

**Rodada 2**. C versus A teve -0,2% sem a janela e -10,6% com ela. C versus B teve +7,3% e -1,7%, respectivamente.

**Amostras combinadas**. C versus A teve +7,2% sem a janela e -5,2% com ela. C versus B teve +6,0% e +1,5%, respectivamente.

Na reprodução das três listas históricas, as medianas sem janela foram de A com 204,7, B com 218,8, C com 191,6 tokens/s.

O ganho de 7,2% nos dados reunidos sem janela não se sustentou na segunda rodada. C teve queda acima do limite no grupo longo contra A nessa rodada e no curto contra B na primeira. A reservou 7,20 GiB de RAM para especialistas nas duas partidas e C reservou 9,16 GiB. A diferença excedeu a tolerância de 1 GiB. No pacote, a primeira rodada com as três arenas completas já apresentou regressão em C. Assim, não há evidência de ganho estável que possa ser atribuído à especialização. A repetição não cria uma recomendação nem pode modificar o vínculo.


### Reprodução histórica

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 115,6 | 130,7 | 120,1 | +13,1% | +3,9% | -8,1% |
| Longa | 3 | 131,9 | 101,1 | 138,1 | -23,4% | +4,7% | +36,6% |
| Repetida | 3 | 122,5 | 155,5 | 164,6 | +26,9% | +34,4% | +5,9% |
| Respostas verificáveis | 8 | 60,5 | 67,4 | 36,7 | +11,5% | -39,3% | -45,5% |
| JSON 60, agregado | 3 | 204,7 | 218,8 | 191,6 | +6,9% | -6,4% | -12,4% |
| JSON geral | 1 | 199,9 | 218,8 | 175,5 | +9,5% | -12,2% | -19,8% |
| JSON papelaria | 1 | 211,6 | 225,2 | 205,8 | +6,4% | -2,7% | -8,6% |
| JSON ferramentas | 1 | 204,7 | 210,5 | 191,6 | +2,8% | -6,4% | -9,0% |

Ganho combinado de B contra A de -6,9%. C contra A teve +4,3% e C contra B teve +12,0%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| historico-A | 48,97 | 8,46 | 10,28 | 10,57 | 7,21 | 4393 | 94,5% | 0 | 0 |
| historico-B | 43,40 | 10,54 | 8,35 | 10,58 | 9,16 | 4414 | 94,3% | 0 | 0 |
| historico-C | 45,45 | 10,47 | 7,70 | 10,57 | 9,16 | 4413 | 92,6% | 0 | 2676875 |

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 241,5 | 257 | 1326 | 2136 | 96,5 | 45,3% | — |
| B | Curta | 262,1 | 233 | 1195 | 1845 | 107,1 | 44,4% | — |
| C | Curta | 304,8 | 202 | 1260 | 1650 | 101,6 | 45,1% | — |
| A | Longa | 709,6 | 4002 | 5208 | 5340 | 24,6 | 56,8% | — |
| B | Longa | 1593,4 | 1758 | 2957 | 3065 | 43,3 | 51,9% | — |
| C | Longa | 1065,8 | 2705 | 3686 | 3727 | 34,7 | 51,7% | — |
| A | Repetida | 142,9 | 49 | 562 | 608 | 113,9 | 77,5% | — |
| B | Repetida | 187,3 | 38 | 449 | 523 | 142,5 | 74,5% | — |
| C | Repetida | 184,5 | 48 | 429 | 480 | 149,1 | 72,6% | — |
| A | Respostas verificáveis | 231,4 | 253 | 293 | 346 | 11,6 | 45,5% | 7/8 |
| B | Respostas verificáveis | 232,3 | 243 | 289 | 342 | 11,3 | 40,9% | 7/8 |
| C | Respostas verificáveis | 243,9 | 224 | 294 | 420 | 10,9 | 45,0% | 7/8 |
| A | JSON 60, agregado | 211,3 | 275 | 12615 | 12916 | 200,5 | 86,1% | 3/3 |
| B | JSON 60, agregado | 225,3 | 259 | 11571 | 12278 | 215,0 | 82,1% | 3/3 |
| C | JSON 60, agregado | 236,5 | 252 | 14038 | 14396 | 188,2 | 83,5% | 3/3 |
| A | JSON geral | 274,5 | 206 | 12615 | 12615 | 196,7 | 86,4% | 1/1 |
| B | JSON geral | 277,2 | 204 | 11291 | 11291 | 215,0 | 83,5% | 1/1 |
| C | JSON geral | 306,7 | 188 | 14038 | 14038 | 173,3 | 85,8% | 1/1 |
| A | JSON papelaria | 192,6 | 312 | 11586 | 11586 | 206,1 | 87,7% | 1/1 |
| B | JSON papelaria | 225,3 | 262 | 11571 | 11571 | 220,3 | 83,4% | 1/1 |
| C | JSON papelaria | 236,5 | 252 | 12105 | 12105 | 201,7 | 86,1% | 1/1 |
| A | JSON ferramentas | 211,3 | 275 | 12916 | 12916 | 200,5 | 84,4% | 1/1 |
| B | JSON ferramentas | 224,7 | 259 | 12278 | 12278 | 206,2 | 79,5% | 1/1 |
| C | JSON ferramentas | 219,6 | 268 | 14396 | 14396 | 188,2 | 79,2% | 1/1 |

### Rodada 1

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 95,3 | 124,7 | 119,3 | +30,8% | +25,2% | -4,3% |
| Longa | 5 | 131,8 | 132,4 | 139,0 | +0,5% | +5,5% | +5,0% |
| Repetida | 5 | 153,9 | 144,0 | 150,1 | -6,4% | -2,5% | +4,2% |
| Código | 5 | 146,1 | 152,3 | 153,3 | +4,2% | +4,9% | +0,7% |
| Português | 5 | 131,6 | 135,4 | 134,3 | +2,9% | +2,1% | -0,8% |
| Inédita 512 | 5 | 127,2 | 129,4 | 130,1 | +1,7% | +2,3% | +0,5% |
| Inédita 2.048 | 5 | 145,3 | 143,9 | 142,8 | -1,0% | -1,7% | -0,8% |
| Respostas verificáveis | 8 | 58,2 | 63,1 | 76,2 | +8,5% | +30,8% | +20,6% |
| JSON 60, agregado | 15 | 205,9 | 203,1 | 204,3 | -1,4% | -0,8% | +0,6% |
| JSON geral | 5 | 200,8 | 203,1 | 204,3 | +1,1% | +1,7% | +0,6% |
| JSON papelaria | 5 | 210,5 | 211,2 | 211,0 | +0,3% | +0,2% | -0,1% |
| JSON ferramentas | 5 | 205,4 | 200,0 | 202,0 | -2,6% | -1,7% | +1,0% |

Ganho combinado de B contra A de +14,6%. C contra A teve +14,9% e C contra B teve +0,2%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A1 | 43,42 | 8,46 | 10,30 | 10,55 | 7,20 | 4406 | 96,1% | 0 | 0 |
| B1 | 47,45 | 10,56 | 7,53 | 10,58 | 9,15 | 4416 | 96,5% | 0 | 0 |
| C1 | 43,39 | 10,56 | 7,67 | 10,57 | 9,16 | 4413 | 96,6% | 0 | 18573943 |

### Rodada 2

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 5 | 120,5 | 116,8 | 127,6 | -3,1% | +5,9% | +9,2% |
| Longa | 5 | 143,2 | 128,0 | 134,8 | -10,6% | -5,9% | +5,3% |
| Repetida | 5 | 135,5 | 109,2 | 174,3 | -19,4% | +28,6% | +59,6% |
| Código | 5 | 147,1 | 153,1 | 154,6 | +4,1% | +5,1% | +1,0% |
| Português | 5 | 130,2 | 134,6 | 134,3 | +3,4% | +3,1% | -0,2% |
| Inédita 512 | 5 | 127,8 | 130,2 | 132,5 | +1,9% | +3,7% | +1,8% |
| Inédita 2.048 | 5 | 142,0 | 143,5 | 144,0 | +1,1% | +1,4% | +0,3% |
| Respostas verificáveis | 8 | 53,8 | 65,1 | 60,9 | +21,1% | +13,3% | -6,5% |
| JSON 60, agregado | 15 | 200,3 | 204,1 | 201,5 | +1,9% | +0,6% | -1,3% |
| JSON geral | 5 | 200,3 | 202,6 | 201,3 | +1,1% | +0,5% | -0,6% |
| JSON papelaria | 5 | 207,1 | 206,1 | 204,2 | -0,5% | -1,4% | -0,9% |
| JSON ferramentas | 5 | 200,1 | 203,4 | 200,1 | +1,6% | 0,0% | -1,6% |

Ganho combinado de B contra A de -6,9%. C contra A teve -0,2% e C contra B teve +7,3%.

| Rodada | Partida s | RAM RSS GiB | RAM livre mín. GiB | VRAM GiB | Especialistas na RAM GiB | Slots GPU | Acertos GPU | Leituras de blocos | Entradas CUDA |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A2 | 45,00 | 8,46 | 9,50 | 10,55 | 7,20 | 4406 | 95,7% | 0 | 0 |
| B2 | 46,48 | 10,59 | 8,13 | 10,55 | 9,18 | 4391 | 96,4% | 0 | 0 |
| C2 | 41,87 | 10,58 | 8,25 | 10,57 | 9,16 | 4413 | 96,4% | 0 | 18716776 |

### Amostras combinadas

| Cenário | n por motor | A tok/s | B tok/s | C tok/s | B / A | C / A | C / B |
|---|---:|---:|---:|---:|---:|---:|---:|
| Curta | 10 | 107,7 | 119,3 | 127,5 | +10,8% | +18,4% | +6,9% |
| Longa | 10 | 140,9 | 130,2 | 136,9 | -7,6% | -2,9% | +5,1% |
| Repetida | 10 | 144,4 | 124,7 | 164,4 | -13,7% | +13,8% | +31,8% |
| Código | 10 | 146,1 | 152,8 | 154,5 | +4,6% | +5,7% | +1,1% |
| Português | 10 | 130,9 | 135,0 | 134,3 | +3,2% | +2,6% | -0,5% |
| Inédita 512 | 10 | 127,2 | 129,9 | 131,3 | +2,1% | +3,2% | +1,1% |
| Inédita 2.048 | 10 | 143,8 | 143,7 | 143,4 | -0,1% | -0,3% | -0,2% |
| Respostas verificáveis | 16 | 54,4 | 64,0 | 67,3 | +17,8% | +23,8% | +5,1% |
| JSON 60, agregado | 30 | 202,4 | 203,8 | 203,3 | +0,7% | +0,4% | -0,2% |
| JSON geral | 10 | 200,6 | 202,6 | 201,4 | +1,0% | +0,4% | -0,6% |
| JSON papelaria | 10 | 210,3 | 208,2 | 207,7 | -1,0% | -1,2% | -0,3% |
| JSON ferramentas | 10 | 200,8 | 200,3 | 200,3 | -0,2% | -0,2% | 0,0% |

Ganho combinado de B contra A de +1,2%. C contra A teve +7,2% e C contra B teve +6,0%.

| Motor | Cenário | Prefill tok/s | TTFT ms | Tempo ms | P95 ms | Ponta a ponta tok/s | Aceitação MTP | Acertos |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A | Curta | 258,9 | 235 | 1422 | 2163 | 90,4 | 45,8% | — |
| B | Curta | 245,8 | 252 | 1331 | 2352 | 96,2 | 46,0% | — |
| C | Curta | 252,9 | 242 | 1245 | 1816 | 102,8 | 46,3% | — |
| A | Longa | 675,1 | 4192 | 5086 | 6819 | 25,2 | 57,5% | — |
| B | Longa | 1379,1 | 2062 | 3040 | 3551 | 42,1 | 55,7% | — |
| C | Longa | 1358,2 | 2064 | 3000 | 3527 | 42,7 | 54,9% | — |
| A | Repetida | 190,9 | 38 | 474 | 593 | 135,3 | 67,3% | — |
| B | Repetida | 185,9 | 40 | 546 | 808 | 117,9 | 73,2% | — |
| C | Repetida | 175,8 | 40 | 422 | 702 | 151,8 | 72,0% | — |
| A | Código | 182,6 | 317 | 7309 | 7574 | 140,1 | 81,8% | — |
| B | Código | 172,9 | 334 | 7024 | 8393 | 145,8 | 82,1% | — |
| C | Código | 173,9 | 332 | 6942 | 7023 | 147,5 | 82,9% | — |
| A | Português | 152,8 | 392 | 8092 | 10930 | 124,0 | 49,5% | — |
| B | Português | 154,2 | 389 | 7652 | 8946 | 128,5 | 51,2% | — |
| C | Português | 156,9 | 381 | 7851 | 7968 | 127,6 | 50,8% | — |
| A | Inédita 512 | 187,1 | 289 | 4300 | 5214 | 119,1 | 47,9% | — |
| B | Inédita 512 | 182,9 | 295 | 4221 | 4486 | 121,3 | 47,8% | — |
| C | Inédita 512 | 186,0 | 292 | 4177 | 4293 | 122,6 | 48,0% | — |
| A | Inédita 2.048 | 223,6 | 239 | 14469 | 15992 | 141,5 | 51,9% | — |
| B | Inédita 2.048 | 211,4 | 251 | 14485 | 14962 | 141,4 | 51,1% | — |
| C | Inédita 2.048 | 213,6 | 252 | 14519 | 16220 | 141,1 | 51,8% | — |
| A | Respostas verificáveis | 232,6 | 240 | 289 | 342 | 11,1 | 36,4% | 14/16 |
| B | Respostas verificáveis | 226,4 | 250 | 291 | 338 | 11,4 | 41,9% | 14/16 |
| C | Respostas verificáveis | 238,4 | 250 | 291 | 628 | 11,6 | 45,9% | 14/16 |
| A | JSON 60, agregado | 219,0 | 270 | 12528 | 13950 | 197,5 | 85,3% | 30/30 |
| B | JSON 60, agregado | 204,3 | 284 | 12554 | 13537 | 199,3 | 84,8% | 30/30 |
| C | JSON 60, agregado | 209,8 | 279 | 12584 | 14148 | 198,7 | 85,1% | 30/30 |
| A | JSON geral | 175,4 | 320 | 12254 | 12624 | 195,7 | 86,5% | 10/10 |
| B | JSON geral | 171,4 | 329 | 12482 | 12729 | 197,5 | 86,6% | 10/10 |
| C | JSON geral | 172,4 | 327 | 12312 | 14148 | 196,5 | 86,8% | 10/10 |
| A | JSON papelaria | 227,3 | 262 | 12410 | 13962 | 205,2 | 85,9% | 10/10 |
| B | JSON papelaria | 213,9 | 277 | 12402 | 12775 | 203,8 | 85,4% | 10/10 |
| C | JSON papelaria | 213,7 | 276 | 12134 | 12765 | 203,3 | 86,0% | 10/10 |
| A | JSON ferramentas | 219,0 | 269 | 13020 | 13950 | 197,0 | 83,7% | 10/10 |
| B | JSON ferramentas | 203,8 | 285 | 13196 | 15232 | 196,1 | 82,6% | 10/10 |
| C | JSON ferramentas | 209,8 | 276 | 13130 | 15475 | 196,4 | 82,6% | 10/10 |



## Pacote e testes

O ZIP local do Windows x64 (`MLX-Pilot-0.1.7-Windows-x64-Motores-local.zip`) contém 518.775.590 bytes. A verificação CRC de todas as entradas passou. O arquivo inclui o executor Strata especializado, cinco DLLs e seis avisos de licenças em `engine-kit`. O pacote não leva GGUF, banco de dados, configurações pessoais ou `node.exe`. A distribuição continua com os utilitários de diagnóstico legados em JavaScript. A construção usada pela tela é nativa. Não houve publicação, push ou substituição do aplicativo instalado.

| Artefato | SHA-256 |
|---|---|
| ZIP | `ffa174f6e09aa9baee49c23314ce3520da23024fbee5676602b570e28ae30700` |
| Executável Tauri de release, dentro do ZIP e na pasta extraída | `be5f7861b4ddfd7db93ebbdc613205aca6d5de24f427efc5887fe821a683c0fb` |
| Evidências locais (`evidencias-motores.zip`) | `103f6ea8802aa3f65fc783b9520d97c8ea0eed79f87b46428e9d41d772da532e` |

Para uma instalação separada, extraia o ZIP inteiro em uma pasta gravável e abra `mlx-ollama-desktop.exe` com o WebView2 disponível. Por padrão o portátil cria sua própria pasta `MLX-Pilot-Data`. Para construir um motor, o Strata compatível e o Q3_K com os derivados preparados precisam estar disponíveis naquela raiz de dados. O ZIP por si só não inclui o modelo.

Para acessar a instalação de referência com o executável local já extraído, feche antes o desktop anterior e encerre sessões Strata. Adapte os caminhos do exemplo à instalação original e à pasta nova antes de usar o PowerShell. Não são necessários para usar o ZIP com dados separados. O aplicativo poderá salvar alterações normais nessa raiz. O ensaio do pacote usou uma raiz isolada.

```powershell
$env:APP_SETTINGS_PATH = 'C:\MLX-Pilot\MLX-Pilot-Data\settings.json'
$env:APP_MODELS_DIR = 'C:\MLX-Pilot\MLX-Pilot-Data\models'
& 'C:\MLX-Pilot-Novo\mlx-ollama-desktop.exe'
```

### Verificação da entrega

| Verificação | Resultado |
|---|---|
| `cargo fmt --all -- --check` e fmt do manifesto Tauri | Passaram |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` e Clippy do Tauri em release | Passaram |
| `cargo test --workspace --locked --no-fail-fast -j3` com o kit | 719 passaram, zero falhas, 4 ignorados por padrão |
| Testes físicos executados individualmente | 3 dos 4 acima passaram. Identificação da GPU, ciclo de uso pelo Chat e pelo provedor do Agente, repetição dos finalistas. Ficou de fora o teste de OCR que requer imagem rotulada e download |
| Tauri em release | 1 teste do limite de acesso ao IPC passou |
| Interface e regressão em `apps/desktop-ui/e2e` | 132 passaram, zero falhas. Inclui DOM e Edge automatizado com IPC de teste |
| Empacotador `test_package_portable.py` | 7 passaram |
| `cargo tauri build --no-bundle` e montagem portátil Windows | Build release concluído. Sem instalador MSI ou NSIS |
| Aplicativo extraído, com Tauri, WebView2 e daemon reais | Campanhas de 4K e 8K pelo painel, saída limpa e nova abertura sem erros. Janela visível em 2,539 s e 2,222 s. As duas campanhas apareceram no histórico na reabertura. Nenhum trabalho automático |
| Preservação | Hash final do perfil igual ao inicial. Zero vínculos ativos nos bancos do original e do teste |

Para conferir o resultado sem carregar a GPU, extraia o ZIP de evidências e execute `py -3 -B verificar.py`. A conferência local passou para os hashes dos arquivos e para as nove partidas de cada condição. O script reconta as entradas no log, confronta os prompts, tamanhos e caches entre os três braços e entre os dois ambientes e refaz as medianas. Consulte `portatil-4k/report.json`, `C1.log`, `C2.log`, `auditoria-256.json` e `desktop/full-end.png` dentro do arquivo. O pacote é local e contém dados técnicos de hardware. Os dois módulos CUDA permanecem no cache local. O ZIP de evidências não instala código CUDA nem valida uma nova recomendação.

### Reprodução do build

As instruções de compilação do [kit nativo](../crates/engine-builder/native/README.pt-BR.md) especificam a origem, a revisão do Strata, as ferramentas e as licenças. Na máquina testada, `output/engine-lab/kit-v2` é o kit completo. O build do Rust fixa seus hashes. A pasta de preparação do portátil contém os arquivos auxiliares e o llama.cpp da distribuição Windows. Para repetir usando a mesma pasta, a partir da raiz do repositório, com o kit verificado e os pré-requisitos normais do desktop instalados, use um nome novo para o arquivo de saída.

```powershell
$env:MLX_ENGINE_KIT = (Resolve-Path 'output/engine-lab/kit-v2').Path
Push-Location apps/desktop-ui
try {
    cargo tauri build --no-bundle
    if ($LASTEXITCODE) { throw 'Falha na compilação Tauri' }
} finally { Pop-Location }
Copy-Item -LiteralPath apps/desktop-ui/src-tauri/target/release/mlx-ollama-desktop.exe -Destination output/engine-lab/staging-portable
py -3 -B scripts/release-gate/package-portable.py windows output/engine-lab/staging-portable output/MLX-Pilot-rebuild.zip --engine-kit "$env:MLX_ENGINE_KIT"
```

O kit é opcional para builds comuns. Um build sem os hashes ou sem os arquivos válidos ao lado do executável não disponibiliza a especialização. A aplicação continua usando os backends instalados.


### Espaço de teste e repetição em hardware

Após a validação, quatro arquivos de pesos derivados criados exclusivamente para o laboratório foram conferidos por SHA-256 contra os originais e removidos da cópia de teste. São 18.517.362.496 bytes em arquivos duplicados. O marcador do perfil foi arquivado. O diretório `output/engine-lab/portable-test/state` serve de registro e não deve ser tratado como instalação pronta. Para uma nova comparação, use o painel com uma instalação preparada ou crie outra cópia privada com o Strata, o perfil e os derivados completos. Os pesos de origem foram preservados.

O teste físico `replay_desktop_finalists_without_webview` requer um relatório completo de 4K obtido nessa cópia. As variáveis `MLX_ENGINE_TEST_DATA`, `MLX_ENGINE_TEST_MODELS` e `MLX_ENGINE_TEST_RUN` identificam respectivamente a raiz isolada com `prepared.sha256`, o catálogo e o UUID da campanha. Use o binário de testes release de `mlx-ollama-daemon` com o mesmo `engine-kit` ao lado. O teste privado de ativação também precisa de `MLX_ENGINE_TEST_MODEL` e deve usar apenas dados descartáveis. Ele altera e corrompe deliberadamente um objeto nessa raiz para exercitar o fallback.

## Arquivos modificados

| Área | Arquivos relativos à raiz | Responsabilidade |
|---|---|---|
| Workspace | `Cargo.toml`, `Cargo.lock` | Registro do crate e resolução das dependências |
| Leitor de modelos | `crates/core/src/lib.rs`, `crates/core/src/gguf.rs`, `crates/providers/llamacpp/src/metadata.rs` | Leitura compartilhada de GGUF e reuso no provedor anterior |
| Construtor | `crates/engine-builder/Cargo.toml`, `build.rs` e `src/{lib,compiler,inventory,bench,bench_tests}.rs` dentro desse crate | Contratos, hashes do kit, compilação, corpus e avaliação |
| Inventário | `crates/engine-builder/src/inventory/{gguf,windows,tests}.rs` | Inspeção do modelo, dispositivos, memória e testes |
| Fonte CUDA e integração nativa | `crates/engine-builder/native/{q3_down.cu,mlx_pilot.hpp,mlx_pilot.cpp,strata.patch,test_q3.cpp,README.md}` | Implementação do kernel, carregamento, despacho, auditoria, teste de GPU e instruções |
| Convenções e entrada do daemon | `crates/daemon/Cargo.toml`, `crates/daemon/src/{lib,strata,strata_runtime}.rs`, `crates/daemon/examples/engine_lab.rs` | Serviço compartilhado, sessão privada, integração de texto, exclusão mútua, fallback e cliente de laboratório |
| Campanhas | `crates/daemon/src/engines/{mod,campaign,trial,selection,store,store_tests,lifecycle_tests}.rs` | Comandos, medição, estados, proteção de objetos, aplicação, restauração e testes físicos |
| Tauri | `apps/desktop-ui/src-tauri/Cargo.lock`, `apps/desktop-ui/src-tauri/src/main.rs` | IPC local e entrada do processo de compilação |
| Interface | `apps/desktop-ui/ui/{app.js,index.html,locale-catalog.js,engines.js,engines.css}` | Navegação, painel independente, progresso, resultados, histórico, ações e traduções |
| Testes de interface | `apps/desktop-ui/e2e/{engines.test.js,agent-workspace-ui.test.js}` | Fluxos do painel e regressão de navegação |
| Distribuição | `scripts/release-gate/package-portable.py`, `scripts/release-gate/test_package_portable.py` | Validação e inclusão opcional do kit Windows no portátil |
| Relatório | `docs/resultado-motores-de-inferencia.md` | Configuração, medições, decisão, limites e reprodução |

Os arquivos de compilação, binários locais e resultados gerados em `output` estão separados das fontes. O plano anterior permaneceu intacto. A especialização não foi habilitada como padrão. Para uma próxima investigação do desempenho, o primeiro controle útil seria manter idêntica a residência dos especialistas e repetir A, B, C e D no mesmo regime de memória antes de testar outra projeção.
