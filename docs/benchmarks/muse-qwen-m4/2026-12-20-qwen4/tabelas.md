# Medições do Qwen4 no Mac mini M4

Cada linha representa uma partida independente. A ordem é cronológica. Os nomes correspondem aos argumentos de [reprodução](reproducao.md) antes de `-q53-a` ou `-q53-b`. O [relatório](README.md) identifica cada motor e peso.

## Finalistas com duas partidas

Média simples das duas partidas. As velocidades são médias das medianas de cinco entradas por tamanho. O tempo é a média das medianas dos 49 pedidos novos. A última coluna conta respostas idênticas, incluindo aquecimento.

| Série | Conteúdo /36 | Estrito /36 | Curta tok/s | Longa tok/s | Tempo ms | Iguais /53 |
|---|---:|---:|---:|---:|---:|---:|
| `strata-gsq-mtp-c64` | 21 | 10 | 21,65 | 21,35 | 5222,18 | 53 |
| `qwen-gsq-b1024-kv8-d3-p5` | 19 | 8 | 23,53 | 26,89 | 3101,39 | 53 |
| `mxq-hc3` | 14 | 8 | 46,28 | 44,12 | 3078,21 | 49 |
| `mxq-bit4-experts` | 21 | 13 | 23,68 | 21,86 | 2264,89 | 53 |
| `qwen-wide-d3` | 20 | 13 | 26,31 | 28,17 | 3676,13 | 53 |

## Conteúdo, formato e velocidade

Medianas em tokens/s, com três repetições e cinco pares. Q e R são os acertos por conteúdo em qualidade e rotina. PP mede o processamento de entradas longas.

| Série | Q /24 | R /12 | Conteúdo /36 | Estrito /36 | Repetição | Curta | Longa | PP |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `strata-gsq-mtp-c64 · a` | 11 | 10 | 21 | 10 | 29,30 | 23,60 | 23,30 | 278,60 |
| `strata-gsq-c64 · a` | 11 | 10 | 21 | 10 | 23,30 | 22,50 | 21,50 | 303,30 |
| `strata-xxs-mtp-c64 · a` | 9 | 10 | 19 | 11 | 29,00 | 24,20 | 23,70 | 301,50 |
| `strata-xxs-c64 · a` | 9 | 10 | 19 | 11 | 24,40 | 23,40 | 22,30 | 325,70 |
| `qwen-gsq-b1024-kv8 · a` | 8 | 10 | 18 | 8 | 26,83 | 26,21 | 25,35 | 267,35 |
| `qwen-gsq-b1024-kv8-d3-p5 · a` | 9 | 10 | 19 | 8 | 32,30 | 25,78 | 29,44 | 248,00 |
| `qwen-xxs-b1024-kv8 · a` | 6 | 10 | 16 | 9 | 28,75 | 27,87 | 27,04 | 275,33 |
| `qwen-xxs-b1024-kv8-d3-p5 · a` | 6 | 10 | 16 | 9 | 38,53 | 29,24 | 31,63 | 255,55 |
| `mxq-base · a` | 3 | 8 | 11 | 8 | 48,57 | 46,57 | 44,09 | 294,62 |
| `mxq-hc3 · a` | 4 | 10 | 14 | 8 | 52,96 | 51,11 | 48,44 | 320,29 |
| `mxq-kv8 · a` | 4 | 10 | 14 | 9 | 48,45 | 46,32 | 40,66 | 279,88 |
| `mxq-kv4 · a` | 4 | 10 | 14 | 9 | 48,15 | 46,34 | 42,12 | 288,21 |
| `mxq-mtp · a` | 3 | 8 | 11 | 8 | 43,81 | 27,81 | 30,37 | 279,52 |
| `mxq-heads · a` | 5 | 11 | 16 | 9 | 37,85 | 33,57 | 31,49 | 342,84 |
| `mxq-staged · a` | 5 | 11 | 16 | 9 | 37,69 | 34,43 | 31,36 | 340,73 |
| `mxq-chunks-hc3-dflash · a` | 4 | 10 | 14 | 8 | 47,70 | 46,96 | 44,79 | 314,06 |
| `mxq-chunks-dflash · a` | 3 | 8 | 11 | 8 | 50,16 | 43,05 | 41,37 | 296,27 |
| `mxq-experts · a` | 3 | 8 | 11 | 8 | 29,03 | 26,51 | 25,15 | 279,63 |
| `mxq-bit4-experts · a` | 10 | 11 | 21 | 13 | 28,11 | 26,27 | 24,20 | 288,52 |
| `mxq-bit4-experts-r204 · a` | 10 | 11 | 21 | 13 | 27,75 | 25,84 | 22,46 | 247,45 |
| `mxq-experts-r232 · a` | 3 | 8 | 11 | 8 | 28,92 | 27,13 | 25,22 | 255,41 |
| `qwen-wide · a` | 10 | 10 | 20 | 13 | 26,79 | 26,31 | 25,53 | 292,98 |
| `qwen-wide-d3 · a` | 10 | 10 | 20 | 13 | 41,81 | 27,86 | 29,99 | 265,92 |
| `mxq-bit4-experts-r160 · a` | 10 | 11 | 21 | 13 | 18,09 | 14,73 | 13,05 | 209,52 |
| `strata-gsq-mtp-c64-mmap · a` | 11 | 10 | 21 | 10 | 12,40 | 12,80 | 12,10 | 214,30 |
| `qwen-wide-d3 · b` | 10 | 10 | 20 | 13 | 36,96 | 24,76 | 26,34 | 245,85 |
| `mxq-bit4-experts · b` | 10 | 11 | 21 | 13 | 22,35 | 21,09 | 19,52 | 252,25 |
| `mxq-hc3 · b` | 4 | 10 | 14 | 8 | 43,36 | 41,45 | 39,80 | 265,83 |
| `qwen-gsq-b1024-kv8-d3-p5 · b` | 9 | 10 | 19 | 8 | 27,29 | 21,28 | 24,33 | 216,97 |
| `strata-gsq-mtp-c64 · b` | 11 | 10 | 21 | 10 | 24,80 | 19,70 | 19,40 | 248,40 |

## Latência

TTFT e primeiro texto visível em ms para curtas (C) e longas (L). Mediana do tempo total por pedido novo e soma desses tempos, sem a carga do servidor. A soma depende também do número de tokens gerados.

| Série | TTFT C | Texto C | TTFT L | Texto L | Total mediano ms | Soma s | Tokens |
|---|---:|---:|---:|---:|---:|---:|---:|
| `strata-gsq-mtp-c64 · a` | 1381,61 | 1381,61 | 10180,80 | 10180,80 | 4963,77 | 317,08 | 5987 |
| `strata-gsq-c64 · a` | 1355,91 | 1355,91 | 9208,76 | 9208,76 | 5497,73 | 341,06 | 5987 |
| `strata-xxs-mtp-c64 · a` | 1208,96 | 1208,96 | 9319,06 | 9319,06 | 1981,96 | 246,92 | 4625 |
| `strata-xxs-c64 · a` | 1265,53 | 1265,53 | 8567,80 | 8567,80 | 2436,99 | 274,08 | 4625 |
| `qwen-gsq-b1024-kv8 · a` | 467,67 | 467,67 | 10373,57 | 10373,57 | 3414,96 | 294,89 | 5713 |
| `qwen-gsq-b1024-kv8-d3-p5 · a` | 501,75 | 501,75 | 11186,65 | 11186,65 | 2891,75 | 247,18 | 5824 |
| `qwen-xxs-b1024-kv8 · a` | 421,83 | 421,83 | 10073,45 | 10073,45 | 2010,99 | 226,24 | 4243 |
| `qwen-xxs-b1024-kv8-d3-p5 · a` | 445,86 | 445,86 | 10856,80 | 10856,80 | 1404,25 | 187,72 | 4156 |
| `mxq-base · a` | 379,75 | 379,75 | 9416,82 | 9416,82 | 2027,72 | 203,23 | 5909 |
| `mxq-hc3 · a` | 360,11 | 360,11 | 8663,06 | 8663,06 | 2847,80 | 216,45 | 7444 |
| `mxq-kv8 · a` | 377,94 | 377,94 | 9912,59 | 9912,59 | 2693,94 | 236,13 | 7247 |
| `mxq-kv4 · a` | 376,58 | 376,58 | 9625,86 | 9625,86 | 2532,24 | 214,83 | 6343 |
| `mxq-mtp · a` | 370,74 | 370,74 | 9925,12 | 9925,12 | 2111,21 | 213,43 | 5909 |
| `mxq-heads · a` | 383,18 | 383,18 | 8101,83 | 8101,83 | 2345,12 | 274,51 | 6993 |
| `mxq-staged · a` | 381,22 | 381,22 | 8237,03 | 8237,03 | 2300,56 | 272,87 | 6993 |
| `mxq-chunks-hc3-dflash · a` | 358,23 | 358,23 | 8834,23 | 8834,23 | 3026,54 | 210,39 | 7444 |
| `mxq-chunks-dflash · a` | 355,53 | 355,53 | 9364,33 | 9364,33 | 2038,83 | 187,32 | 5909 |
| `mxq-experts · a` | 542,10 | 542,10 | 9927,87 | 9927,87 | 3395,47 | 309,17 | 5909 |
| `mxq-bit4-experts · a` | 598,13 | 598,13 | 9638,46 | 9638,46 | 2152,79 | 291,38 | 5089 |
| `mxq-bit4-experts-r204 · a` | 688,35 | 688,35 | 15682,26 | 15682,26 | 2144,04 | 310,36 | 5089 |
| `mxq-experts-r232 · a` | 541,98 | 541,98 | 10868,16 | 10868,16 | 3063,69 | 302,05 | 5909 |
| `qwen-wide · a` | 416,59 | 416,59 | 9465,52 | 9465,52 | 3887,93 | 287,40 | 5621 |
| `qwen-wide-d3 · a` | 456,28 | 456,28 | 10432,89 | 10432,89 | 3371,40 | 221,59 | 5609 |
| `mxq-bit4-experts-r160 · a` | 1035,27 | 1035,27 | 13259,88 | 13259,88 | 3110,93 | 452,06 | 5089 |
| `strata-gsq-mtp-c64-mmap · a` | 3104,97 | 3104,97 | 13097,73 | 13097,73 | 10280,51 | 630,18 | 5987 |
| `qwen-wide-d3 · b` | 489,62 | 489,62 | 11285,21 | 11285,21 | 3980,86 | 251,95 | 5609 |
| `mxq-bit4-experts · b` | 709,12 | 709,12 | 11007,07 | 11007,07 | 2377,00 | 350,18 | 5089 |
| `mxq-hc3 · b` | 428,55 | 428,55 | 10441,71 | 10441,71 | 3308,61 | 255,63 | 7444 |
| `qwen-gsq-b1024-kv8-d3-p5 · b` | 571,05 | 571,05 | 12787,54 | 12787,54 | 3311,03 | 287,02 | 5824 |
| `strata-gsq-mtp-c64 · b` | 1659,83 | 1659,83 | 11232,03 | 11232,03 | 5480,59 | 361,36 | 5987 |

## Cache e especulação

Tokens de entrada reutilizados nas repetições e nos 49 pedidos novos. Propostas e aceites após aquecimento, excluindo os sufixos do Strata. No oMLX foram somados os segmentos, inclusive os suspensos. Traço indica indisponibilidade ou inaplicabilidade.

| Série | Reuso rep. | Reuso novos | Propostas | Aceites | Taxa % | Suspensões |
|---|---:|---:|---:|---:|---:|---:|
| `strata-gsq-mtp-c64 · a` | 108 | 0 | 4496 | 3219 | 71,60 | — |
| `strata-gsq-c64 · a` | 108 | 0 | — | — | — | — |
| `strata-xxs-mtp-c64 · a` | 108 | 0 | 3560 | 2509 | 70,48 | — |
| `strata-xxs-c64 · a` | 108 | 0 | — | — | — | — |
| `qwen-gsq-b1024-kv8 · a` | 0 | 0 | — | — | — | — |
| `qwen-gsq-b1024-kv8-d3-p5 · a` | 0 | 0 | 5283 | 3823 | 72,36 | — |
| `qwen-xxs-b1024-kv8 · a` | 0 | 0 | — | — | — | — |
| `qwen-xxs-b1024-kv8-d3-p5 · a` | 0 | 0 | 3837 | 2669 | 69,56 | — |
| `mxq-base · a` | 0 | 0 | — | — | — | — |
| `mxq-hc3 · a` | 0 | 0 | — | — | — | — |
| `mxq-kv8 · a` | 0 | 0 | — | — | — | — |
| `mxq-kv4 · a` | 0 | 0 | — | — | — | — |
| `mxq-mtp · a` | 0 | 0 | 4703 | 3131 | 66,57 | 0 |
| `mxq-heads · a` | 0 | 0 | — | — | — | — |
| `mxq-staged · a` | 0 | 0 | — | — | — | — |
| `mxq-chunks-hc3-dflash · a` | 0 | 0 | 4495 | 3260 | 72,53 | 11 |
| `mxq-chunks-dflash · a` | 0 | 0 | 3733 | 2653 | 71,07 | 7 |
| `mxq-experts · a` | 0 | 0 | — | — | — | — |
| `mxq-bit4-experts · a` | 0 | 0 | — | — | — | — |
| `mxq-bit4-experts-r204 · a` | 0 | 0 | — | — | — | — |
| `mxq-experts-r232 · a` | 0 | 0 | — | — | — | — |
| `qwen-wide · a` | 0 | 0 | — | — | — | — |
| `qwen-wide-d3 · a` | 0 | 0 | 6025 | 3742 | 62,11 | — |
| `mxq-bit4-experts-r160 · a` | 0 | 0 | — | — | — | — |
| `strata-gsq-mtp-c64-mmap · a` | 108 | 0 | 4468 | 3187 | 71,33 | — |
| `qwen-wide-d3 · b` | 0 | 0 | 6025 | 3742 | 62,11 | — |
| `mxq-bit4-experts · b` | 0 | 0 | — | — | — | — |
| `mxq-hc3 · b` | 0 | 0 | — | — | — | — |
| `qwen-gsq-b1024-kv8-d3-p5 · b` | 0 | 0 | 5283 | 3823 | 72,36 | — |
| `strata-gsq-mtp-c64 · b` | 108 | 0 | 4544 | 3270 | 71,96 | — |

## Memória e leituras

Picos de RSS do processo e AGX do sistema em GiB, com sobreposição. Pressão máxima amostrada. Excesso máximo de swap acima do início, saldo e volume de páginas enviadas a swap em MiB. Leituras globais em GiB entre a prontidão e o fim do teste, com aquecimento.

| Série | RSS | AGX | Pressão | Pico extra | Saldo | Saída | Leituras |
|---|---:|---:|---:|---:|---:|---:|---:|
| `strata-gsq-mtp-c64 · a` | 14,49 | 16,94 | 2 | 0 | -1450,81 | 247,70 | 280,04 |
| `strata-gsq-c64 · a` | 14,75 | 16,74 | 2 | 136,62 | 22,74 | 166,75 | 195,90 |
| `strata-xxs-mtp-c64 · a` | 12,56 | 15,47 | 2 | 0 | -154,56 | 21,50 | 143,91 |
| `strata-xxs-c64 · a` | 13,94 | 16,77 | 2 | 38,56 | 30,56 | 38,56 | 177,35 |
| `qwen-gsq-b1024-kv8 · a` | 15,50 | 15,04 | 1 | 0 | -16,00 | 0,00 | 2,18 |
| `qwen-gsq-b1024-kv8-d3-p5 · a` | 15,77 | 15,53 | 1 | 0 | -16,00 | 0,00 | 2,24 |
| `qwen-xxs-b1024-kv8 · a` | 14,31 | 12,64 | 1 | 0 | -16,00 | 0,00 | 0,53 |
| `qwen-xxs-b1024-kv8-d3-p5 · a` | 15,20 | 13,15 | 1 | 0 | 0,00 | 0,00 | 0,27 |
| `mxq-base · a` | 8,41 | 16,83 | 2 | 0 | -670,25 | 203,38 | 14,36 |
| `mxq-hc3 · a` | 7,17 | 16,87 | 2 | 1030,87 | 181,06 | 1158,88 | 16,78 |
| `mxq-kv8 · a` | 7,61 | 16,92 | 2 | 887,19 | 23,19 | 911,19 | 16,52 |
| `mxq-kv4 · a` | 7,12 | 16,86 | 2 | 986,06 | -479,44 | 1018,06 | 17,27 |
| `mxq-mtp · a` | 6,02 | 17,05 | 2 | 1733,69 | 168,25 | 1789,69 | 18,79 |
| `mxq-heads · a` | 8,30 | 15,66 | 1 | 0 | -875,93 | 0,00 | 4,99 |
| `mxq-staged · a` | 9,19 | 15,66 | 2 | 0 | -272,18 | 0,00 | 4,53 |
| `mxq-chunks-hc3-dflash · a` | 9,20 | 16,89 | 2 | 0 | -264,06 | 0,00 | 17,65 |
| `mxq-chunks-dflash · a` | 7,88 | 16,89 | 2 | 0 | -481,56 | 518,81 | 18,43 |
| `mxq-experts · a` | 3,00 | 14,92 | 1 | 0 | -80,00 | 0,00 | 38,51 |
| `mxq-bit4-experts · a` | 1,59 | 16,83 | 1 | 0 | -408,25 | 0,00 | 61,18 |
| `mxq-bit4-experts-r204 · a` | 1,18 | 17,03 | 1 | 0 | -24,00 | 0,00 | 71,24 |
| `mxq-experts-r232 · a` | 2,99 | 16,81 | 1 | 0 | -56,00 | 0,00 | 26,29 |
| `qwen-wide · a` | 16,37 | 15,27 | 1 | 0 | -40,00 | 0,00 | 1,50 |
| `qwen-wide-d3 · a` | 17,05 | 16,14 | 2 | 0 | -136,00 | 0,00 | 2,92 |
| `mxq-bit4-experts-r160 · a` | 0,89 | 16,34 | 2 | 1425,13 | 931,19 | 1823,58 | 132,73 |
| `strata-gsq-mtp-c64-mmap · a` | 8,83 | 10,38 | 1 | 0 | -368,13 | 0,00 | 1640,64 |
| `qwen-wide-d3 · b` | 16,93 | 16,24 | 1 | 0 | -288,00 | 0,00 | 2,65 |
| `mxq-bit4-experts · b` | 2,22 | 16,95 | 2 | 0 | -112,19 | 0,00 | 67,07 |
| `mxq-hc3 · b` | 8,42 | 16,96 | 2 | 611,31 | -299,13 | 627,31 | 18,59 |
| `qwen-gsq-b1024-kv8-d3-p5 · b` | 16,11 | 15,73 | 1 | 0 | -1092,25 | 0,00 | 8,23 |
| `strata-gsq-mtp-c64 · b` | 11,73 | 14,35 | 2 | 0 | -511,32 | 472,48 | 293,91 |

## Tentativas sem pontuação

O orquestrador registrou separadamente as sondas e as falhas. As partidas abaixo não produziram resposta completa. Nível 4 encerra a execução.

| Tentativa | Estado | Pico de pressão | Sinal enviado pelo monitor |
|---|---|---:|---|
| `strata-gsq-probe` | failed | — | — |
| `strata-gsq-mtp-probe` | failed | 1 | — |
| `mxq-base-probe` | critical | 4 | Sim |
| `mxq-hc3-probe` | critical | 4 | Sim |
| `mxq-dflash-q53-a` | critical | 4 | Sim |
| `mxq-grouped-q53-a` | critical | 4 | Sim |
| `mxq-chunks-hc3-q53-a` | critical | 4 | Sim |
| `mxq-base-q53-b` | critical | 4 | Sim |
