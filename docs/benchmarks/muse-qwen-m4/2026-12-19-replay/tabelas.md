# Medições por execução

Cada linha representa uma carga. A ordem é a do relógio local. Médias não foram usadas para combinar rodadas. As taxas estão em tokens/s e os tempos em segundos. PP é o processamento da entrada. A dispersão da geração é o desvio absoluto mediano. A mediana de texto visível só usa pedidos que mostraram conteúdo. Um traço significa que não há valor disponível. O aquecimento ficou fora dos cálculos.

Consulte [os números completos](resumo.json) para limites, tokens, contadores de propostas, parâmetros e dispersão das demais métricas. As tentativas interrompidas constam na tabela de memória. Os contadores do oMLX podem vir só do log.

## Totais da série principal

| Execução | Tokens | Duração somada | Texto | Questões | Listas | Propostas aceitas | Aceitação |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-main-a | 5042 | 955,0 | 21/24 | 9/9 | 3/3 | — | — |
| iq-d7-p4-main-a | 5250 | 641,4 | 22/24 | 9/9 | 3/3 | 3752/6684 | 56,1% |
| iq-d7-p4-main-b | 5250 | 641,5 | 22/24 | 9/9 | 3/3 | 3752/6684 | 56,1% |
| iq-main-b | 5042 | 953,6 | 21/24 | 9/9 | 3/3 | — | — |
| mx4-baseline-main-a | 4913 | 1015,8 | 16/24 | 9/9 | 3/3 | — | — |
| mx4-fused-ssd-dflash2-main-a | 5116 | 551,4 | 17/24 | 9/9 | 3/3 | 3716/6455 | 57,6% |
| mx4-fused-ssd-dflash2-main-b | 5116 | 553,5 | 17/24 | 9/9 | 3/3 | 3716/6455 | 57,6% |
| mx4-baseline-main-b | 4913 | 1014,3 | 16/24 | 9/9 | 3/3 | — | — |
| mx4-native-fused-ssd-main-a | 5007 | 1031,9 | 17/24 | 9/9 | 3/3 | — | — |
| mx4-native-fused-ssd-dflash2-main-a | 5116 | 551,4 | 17/24 | 9/9 | 3/3 | 3719/6474 | 57,4% |
| mx4-native-fused-ssd-dflash2-main-b | 5116 | 549,9 | 17/24 | 9/9 | 3/3 | 3719/6474 | 57,4% |
| mx4-native-fused-ssd-main-b | 5007 | 1032,8 | 17/24 | 9/9 | 3/3 | — | — |
| q4-main-a | 4965 | 1028,4 | 20/24 | 9/9 | 3/3 | — | — |
| q4-d7-p4-main-a | 4965 | 650,4 | 20/24 | 9/9 | 3/3 | 3601/6376 | 56,5% |
| q4-d7-p4-main-b | 4965 | 651,5 | 20/24 | 9/9 | 3/3 | 3601/6376 | 56,5% |
| q4-main-b | 4965 | 1027,0 | 20/24 | 9/9 | 3/3 | — | — |
| meta-19-wide-main-a | 4965 | 1021,5 | 20/24 | 9/9 | 3/3 | — | — |
| meta-19-wide-d3-main-a | 4965 | 745,3 | 20/24 | 9/9 | 3/3 | 3188/5236 | 60,9% |
| meta-19-wide-d3-main-b | 4965 | 743,0 | 20/24 | 9/9 | 3/3 | 3188/5236 | 60,9% |
| meta-19-wide-main-b | 4965 | 1026,8 | 20/24 | 9/9 | 3/3 | — | — |
| iq-patch-copy-main | 5042 | 955,5 | 21/24 | 9/9 | 3/3 | — | — |
| student-patch-copy-main | 5178 | 983,7 | 18/24 | 9/9 | 3/3 | — | — |
| mx3-native-fused-ssd-main-a | 5402 | 909,7 | 23/24 | 9/9 | 3/3 | — | — |
| mx3-native-fused-ssd-dflash2-main-a | 5240 | 576,9 | 24/24 | 9/9 | 3/3 | 3624/6718 | 53,9% |
| mx3-native-fused-ssd-dflash2-main-b | 5240 | 573,9 | 24/24 | 9/9 | 3/3 | 3624/6718 | 53,9% |
| mx3-native-fused-ssd-main-b | 5402 | 912,5 | 23/24 | 9/9 | 3/3 | — | — |

## Curtas de 128

| Execução | PP | Geração | MAD | 1º trecho | 1º texto | Total | Visíveis | Aceitação |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-main-a | 46,4 | 7,56 | 0,07 | 4,39 | 14,98 | 20,80 | 5/5 | — |
| iq-d7-p4-main-a | 45,6 | 15,42 | 2,96 | 4,29 | 8,02 | 12,28 | 4/5 | 57,7% |
| iq-d7-p4-main-b | 45,8 | 15,42 | 2,96 | 4,28 | 8,00 | 12,29 | 4/5 | 57,7% |
| iq-main-b | 46,8 | 7,62 | 0,01 | 4,35 | 14,82 | 20,61 | 5/5 | — |
| mx4-baseline-main-a | 54,5 | 6,60 | 0,03 | 3,83 | 20,15 | 22,57 | 2/5 | — |
| mx4-fused-ssd-dflash2-main-a | 55,5 | 18,05 | 1,25 | 3,57 | 9,16 | 10,30 | 3/5 | 55,0% |
| mx4-fused-ssd-dflash2-main-b | 56,2 | 18,58 | 1,41 | 3,53 | 9,11 | 9,94 | 3/5 | 55,0% |
| mx4-baseline-main-b | 54,4 | 6,64 | 0,02 | 3,84 | 20,07 | 22,57 | 2/5 | — |
| mx4-native-fused-ssd-main-a | 56,7 | 6,62 | 0,02 | 3,70 | 20,56 | 22,48 | 3/5 | — |
| mx4-native-fused-ssd-dflash2-main-a | 55,9 | 18,53 | 1,41 | 3,55 | 8,98 | 10,18 | 3/5 | 55,0% |
| mx4-native-fused-ssd-dflash2-main-b | 55,8 | 18,69 | 1,53 | 3,55 | 9,05 | 9,90 | 3/5 | 55,0% |
| mx4-native-fused-ssd-main-b | 56,1 | 6,60 | 0,01 | 3,73 | 20,69 | 22,51 | 3/5 | — |
| q4-main-a | 45,3 | 6,78 | 0,02 | 4,52 | 16,03 | 22,81 | 5/5 | — |
| q4-d7-p4-main-a | 44,5 | 14,44 | 0,22 | 4,43 | 8,13 | 12,95 | 5/5 | 56,7% |
| q4-d7-p4-main-b | 44,5 | 14,44 | 0,28 | 4,42 | 8,12 | 12,95 | 5/5 | 56,7% |
| q4-main-b | 45,4 | 6,79 | 0,00 | 4,51 | 16,21 | 22,76 | 5/5 | — |
| meta-19-wide-main-a | 45,8 | 6,80 | 0,02 | 4,47 | 15,93 | 22,70 | 5/5 | — |
| meta-19-wide-d3-main-a | 45,1 | 11,09 | 0,35 | 4,36 | 10,26 | 15,59 | 5/5 | 62,5% |
| meta-19-wide-d3-main-b | 45,3 | 11,08 | 0,10 | 4,35 | 10,21 | 15,54 | 5/5 | 62,5% |
| meta-19-wide-main-b | 45,8 | 6,73 | 0,03 | 4,48 | 16,01 | 22,82 | 5/5 | — |
| iq-patch-copy-main | 46,3 | 7,50 | 0,01 | 4,38 | 15,05 | 20,92 | 5/5 | — |
| student-patch-copy-main | 45,7 | 7,48 | 0,02 | 4,45 | 14,90 | 21,03 | 4/5 | — |
| mx3-native-fused-ssd-main-a | 56,4 | 8,47 | 0,07 | 3,62 | 16,11 | 18,27 | 4/5 | — |
| mx3-native-fused-ssd-dflash2-main-a | 56,2 | 15,16 | 1,21 | 3,50 | 10,50 | 11,67 | 5/5 | 49,5% |
| mx3-native-fused-ssd-dflash2-main-b | 57,2 | 15,43 | 1,50 | 3,46 | 10,32 | 11,46 | 5/5 | 49,5% |
| mx3-native-fused-ssd-main-b | 56,5 | 8,44 | 0,01 | 3,62 | 16,07 | 18,32 | 4/5 | — |

## Longas de 128

| Execução | PP | Geração | MAD | 1º trecho | 1º texto | Total | Visíveis | Aceitação |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-main-a | 57,6 | 7,50 | 0,03 | 38,49 | 45,38 | 55,25 | 2/5 | — |
| iq-d7-p4-main-a | 56,7 | 11,26 | 0,91 | 38,92 | 42,40 | 49,89 | 4/5 | 45,0% |
| iq-d7-p4-main-b | 56,8 | 11,24 | 0,87 | 38,80 | 42,28 | 49,84 | 4/5 | 45,0% |
| iq-main-b | 57,6 | 7,53 | 0,02 | 38,46 | 45,29 | 54,85 | 2/5 | — |
| mx4-baseline-main-a | 59,4 | 6,54 | 0,02 | 36,95 | — | 55,93 | 0/5 | — |
| mx4-fused-ssd-dflash2-main-a | 59,4 | 13,65 | 0,86 | 37,40 | — | 46,10 | 0/5 | 53,6% |
| mx4-fused-ssd-dflash2-main-b | 59,2 | 13,96 | 0,58 | 37,22 | — | 45,46 | 0/5 | 53,6% |
| mx4-baseline-main-b | 59,5 | 6,55 | 0,02 | 36,90 | — | 55,87 | 0/5 | — |
| mx4-native-fused-ssd-main-a | 59,4 | 6,48 | 0,01 | 36,94 | — | 56,15 | 0/5 | — |
| mx4-native-fused-ssd-dflash2-main-a | 59,4 | 14,83 | 0,47 | 37,16 | — | 46,25 | 0/5 | 52,7% |
| mx4-native-fused-ssd-dflash2-main-b | 59,3 | 14,65 | 0,80 | 37,17 | — | 45,58 | 0/5 | 52,7% |
| mx4-native-fused-ssd-main-b | 59,5 | 6,41 | 0,01 | 36,90 | — | 56,24 | 0/5 | — |
| q4-main-a | 56,7 | 6,70 | 0,02 | 39,14 | 55,68 | 57,65 | 1/5 | — |
| q4-d7-p4-main-a | 55,9 | 12,09 | 0,94 | 39,54 | 47,48 | 49,78 | 1/5 | 48,8% |
| q4-d7-p4-main-b | 55,8 | 12,10 | 0,97 | 39,53 | 47,55 | 49,77 | 1/5 | 48,8% |
| q4-main-b | 56,7 | 6,72 | 0,01 | 39,11 | 55,66 | 57,54 | 1/5 | — |
| meta-19-wide-main-a | 56,6 | 6,71 | 0,01 | 39,20 | 55,56 | 57,66 | 1/5 | — |
| meta-19-wide-d3-main-a | 55,7 | 10,22 | 0,13 | 39,54 | 49,09 | 51,70 | 1/5 | 60,4% |
| meta-19-wide-d3-main-b | 56,0 | 10,31 | 0,20 | 39,42 | 49,16 | 51,41 | 1/5 | 60,4% |
| meta-19-wide-main-b | 56,3 | 6,67 | 0,06 | 40,06 | 55,90 | 58,65 | 1/5 | — |
| iq-patch-copy-main | 57,6 | 7,44 | 0,08 | 38,59 | 46,16 | 55,31 | 2/5 | — |
| student-patch-copy-main | 57,1 | 7,39 | 0,01 | 38,77 | — | 55,46 | 0/5 | — |
| mx3-native-fused-ssd-main-a | 59,5 | 8,27 | 0,04 | 36,74 | 47,45 | 51,71 | 5/5 | — |
| mx3-native-fused-ssd-dflash2-main-a | 59,5 | 12,19 | 0,99 | 37,07 | 45,08 | 47,71 | 5/5 | 43,7% |
| mx3-native-fused-ssd-dflash2-main-b | 60,2 | 12,59 | 0,50 | 37,08 | 44,45 | 47,24 | 5/5 | 43,7% |
| mx3-native-fused-ssd-main-b | 59,6 | 8,21 | 0,00 | 36,71 | 47,07 | 51,79 | 5/5 | — |

## Questões isoladas

| Execução | PP | Geração | MAD | 1º trecho | 1º texto | Total | Visíveis | Acertos |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-kv8-quality | 46,8 | 7,41 | 0,01 | 5,45 | 29,02 | 30,24 | 9/9 | 9/9 |
| q3-quality | 46,7 | 6,85 | 0,02 | 5,42 | 33,01 | 33,45 | 9/9 | 8/9 |
| iq-rows-quality | 47,2 | 7,69 | 0,00 | 5,38 | 27,93 | 29,10 | 9/9 | 9/9 |
| mx3-native-fused-ssd-dflash2-quality | 55,8 | 25,69 | 0,76 | 4,45 | 11,59 | 12,18 | 9/9 | 9/9 |
| mx3-baseline-quality | 55,8 | 8,48 | 0,02 | 4,52 | 25,10 | 29,83 | 8/9 | 8/9 |
| mxmix-baseline-quality | 55,4 | 8,73 | 0,03 | 4,54 | 23,61 | 26,46 | 6/9 | 5/9 |

## Triagem de três pedidos

| Execução | PP | Geração | MAD | 1º trecho | 1º texto | Total | Visíveis | Aceitação |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-probe | 44,9 | 7,45 | 0,04 | 4,39 | 13,83 | 17,22 | 1/3 | — |
| iq-19-probe | 45,6 | 7,45 | 0,01 | 4,47 | 14,03 | 16,87 | 1/3 | — |
| iq-copy-probe | 46,4 | 7,48 | 0,02 | 4,39 | 13,89 | 16,74 | 1/3 | — |
| iq-copy-emb-probe | 46,3 | 7,49 | 0,01 | 4,40 | 13,72 | 16,67 | 1/3 | — |
| iq-partial-probe | 33,7 | 6,33 | 0,02 | 5,96 | 16,88 | 20,55 | 1/3 | — |
| iq-kv8-probe | 46,3 | 7,42 | 0,00 | 4,40 | 13,96 | 16,80 | 1/3 | — |
| iq-t4-probe | 46,3 | 7,47 | 0,00 | 4,39 | 13,90 | 16,74 | 1/3 | — |
| iq-wide-probe | 47,0 | 7,45 | 0,00 | 4,35 | 13,87 | 16,70 | 1/3 | — |
| iq-nofa-probe | 46,1 | 7,37 | 0,00 | 4,42 | 14,04 | 16,91 | 1/3 | — |
| iq-serial-probe | 45,8 | 7,36 | 0,00 | 4,45 | 14,08 | 16,94 | 1/3 | — |
| iq-noopt-probe | 45,8 | 7,40 | 0,01 | 4,45 | 14,07 | 16,91 | 1/3 | — |
| iq-d3-probe | 45,7 | 11,85 | 0,19 | 4,28 | 9,41 | 12,20 | 1/3 | 61,5% |
| iq-patch-probe-a | 46,4 | 7,47 | 0,00 | 4,39 | 13,83 | 16,71 | 1/3 | — |
| iq-rows-probe-a | 46,4 | 7,68 | 0,00 | 4,38 | 13,62 | 16,40 | 1/3 | — |
| iq-rows-probe-b | 46,4 | 7,69 | 0,00 | 4,38 | 13,61 | 16,35 | 1/3 | — |
| iq-patch-probe-b | 46,4 | 7,48 | 0,00 | 4,39 | 13,88 | 16,69 | 1/3 | — |
| iq-d4-p4-probe | 45,7 | 12,67 | 0,79 | 4,29 | 8,85 | 11,55 | 1/3 | 64,3% |
| iq-d7-p4-probe | 45,7 | 14,82 | 1,98 | 4,29 | 8,00 | 10,46 | 1/3 | 54,2% |
| iq-d15-p4-probe | 45,8 | 13,48 | 1,86 | 4,47 | 7,95 | 11,09 | 1/3 | 46,2% |
| q3-probe | 45,5 | 6,90 | 0,03 | 4,49 | 15,49 | 17,90 | 3/3 | — |
| q4-probe | 45,3 | 6,71 | 0,02 | 4,52 | 15,32 | 18,24 | 3/3 | — |
| q4-d4-p4-probe | 44,5 | 14,11 | 1,43 | 4,42 | 9,64 | 10,89 | 3/3 | 75,6% |
| q4-d7-p4-probe | 44,6 | 20,01 | 0,53 | 4,43 | 8,25 | 8,90 | 3/3 | 68,2% |
| q4-d15-p4-probe | 44,7 | 17,01 | 1,09 | 4,55 | 8,82 | 9,73 | 3/3 | 53,4% |
| meta-19-wide-probe | 47,4 | 6,67 | 0,02 | 4,35 | 15,37 | 18,48 | 3/3 | — |
| meta-19-wide-d3-probe | 45,1 | 12,93 | 0,48 | 4,37 | 10,93 | 11,49 | 3/3 | 74,5% |
| mx4-native-ssd-probe | 59,1 | 6,59 | 0,02 | 3,57 | 24,20 | 17,60 | 1/3 | — |
| mx4-baseline-probe | 54,2 | 6,59 | 0,01 | 3,84 | 24,50 | 17,89 | 1/3 | — |
| mx4-fused-probe | 54,0 | 6,61 | 0,03 | 3,86 | 24,84 | 17,84 | 1/3 | — |
| mx4-native-probe | 56,0 | 6,56 | 0,00 | 3,75 | 24,49 | 18,00 | 1/3 | — |
| mx4-native-fused-ssd-probe | 55,5 | 6,49 | 0,05 | 3,79 | 25,06 | 18,11 | 1/3 | — |
| mx4-native-ssd-probe-staged | 55,9 | 6,40 | 0,10 | 3,77 | 25,03 | 18,45 | 1/3 | — |
| mx4-native-fused-probe | 56,0 | 6,38 | 0,00 | 3,76 | 25,38 | 18,19 | 1/3 | — |
| mx4-dflash2-probe-staged | 55,9 | 16,71 | 0,90 | 3,53 | 9,22 | 9,32 | 1/3 | 54,4% |
| mx4-fused-dflash2-probe | 54,1 | 18,17 | 1,00 | 3,55 | 13,49 | 8,54 | 1/3 | 54,3% |
| mx4-kv8-probe | 53,8 | 6,58 | 0,01 | 3,90 | — | 18,00 | 0/3 | — |
| mx4-ring8-probe | 53,6 | 6,56 | 0,00 | 3,91 | — | 18,08 | 0/3 | — |
| mx4-serial-probe | 55,9 | 6,44 | 0,00 | 3,77 | 24,91 | 18,06 | 1/3 | — |
| mx4-lookup-probe | 55,8 | 6,65 | 0,02 | 3,77 | 24,04 | 17,64 | 1/3 | 33,7% |
| mx4-fused-s512-probe | 54,3 | 6,55 | 0,05 | 3,87 | 24,94 | 18,15 | 1/3 | — |
| mx4-baseline-v33-probe | 53,8 | 6,50 | 0,07 | 3,89 | 24,80 | 18,40 | 1/3 | — |
| mx4-omlx-probe | 54,2 | 6,59 | 0,03 | 3,88 | — | 18,06 | 0/3 | — |
| mx4-omlx-d8-probe | 54,4 | 6,56 | 0,07 | 3,87 | — | 18,22 | 0/3 | — |
| mx4-fused-dflash2-w3-probe | 54,1 | 12,39 | 0,06 | 3,55 | 14,93 | 11,14 | 1/3 | 70,5% |
| mx4-fused-dflash2-w15-probe | 55,1 | 13,33 | 0,30 | 3,69 | 14,76 | 10,48 | 1/3 | 39,8% |
| mx4-fused-dflash2-s512-probe | 56,2 | 18,05 | 2,53 | 3,53 | 12,88 | 8,56 | 1/3 | 54,3% |
| mx4-native-fused-ssd-dflash2-probe | 55,7 | 18,15 | 2,22 | 3,56 | 12,88 | 8,52 | 1/3 | 54,3% |
| mx4-fused-ssd-dflash2-probe | 55,4 | 18,16 | 1,20 | 3,58 | 13,26 | 8,57 | 1/3 | 54,3% |
| mx3-baseline-probe | 54,9 | 8,46 | 0,03 | 3,62 | 10,57 | 14,66 | 1/3 | — |
| mx4-latest-probe-fix | 53,8 | 6,57 | 0,00 | 3,88 | 24,59 | 17,93 | 1/3 | — |
| mx3-native-fused-ssd-dflash2-probe | 56,5 | 19,13 | 2,66 | 3,50 | 7,40 | 10,30 | 1/3 | 52,9% |
| mxmix-baseline-probe | 55,0 | 8,73 | 0,01 | 3,71 | 9,27 | 14,46 | 2/3 | — |

## Controle pareado

| Par | Ordem | Ganho geométrico | Hashes iguais de 24 | Com texto igual | Perda de texto | Perda de acerto | Critérios reprovados |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq → iq-d7-p4 | A | 75,03% | 16 | 15 | short-1 | — | visible |
| iq → iq-d7-p4 | B | 73,80% | 16 | 15 | short-1 | — | visible |
| q4 → q4-d7-p4 | A | 95,98% | 22 | 18 | — | — | nenhum |
| q4 → q4-d7-p4 | B | 95,65% | 22 | 18 | — | — | nenhum |
| meta-19-wide → meta-19-wide-d3 | A | 57,70% | 24 | 20 | — | — | nenhum |
| meta-19-wide → meta-19-wide-d3 | B | 59,55% | 24 | 20 | — | — | nenhum |
| mx4-baseline → mx4-fused-ssd-dflash2 | A | 138,95% | 18 | 11 | — | — | nenhum |
| mx4-baseline → mx4-fused-ssd-dflash2 | B | 144,35% | 18 | 11 | — | — | nenhum |
| mx3-native-fused-ssd → mx3-native-fused-ssd-dflash2 | A | 62,37% | 16 | 16 | — | — | nenhum |
| mx3-native-fused-ssd → mx3-native-fused-ssd-dflash2 | B | 67,41% | 16 | 16 | — | — | nenhum |
| mx4-native-fused-ssd → mx4-native-fused-ssd-dflash2 | A | 153,07% | 17 | 11 | short-3 | — | visible |
| mx4-native-fused-ssd → mx4-native-fused-ssd-dflash2 | B | 154,42% | 17 | 11 | short-3 | — | visible |

Critérios por rodada do [protocolo](../../../../scripts/muse-rtx5070/mac/PROMPT-MAC-MINI.md). Exigi pelo menos 5% no ganho geométrico de geração das curtas e longas, no máximo 3% de queda em cada grupo e 10% de aumento no tempo até o primeiro trecho e na duração. Para evitar que um acerto novo esconda uma perda, comparei acertos e visibilidade pedido a pedido. A aprovação exige duas ordens completas. Nenhuma configuração foi promovida.

A taxa de geração dos motores usa o intervalo após o primeiro token quando o motor o fornece. No MLX-LM mede-se da emissão do primeiro ao último token. O tempo de ponta a ponta do cliente inclui a chamada local. A ausência de um texto impede comparar seu tempo até uma resposta útil.

## Memória e estabilidade

| Execução | Estado | Partida | RSS GiB | AGX GiB | MLX GiB | GPU % | Pressão máx. | Δ swap MiB | Páginas para swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| iq-trace | ok | 6,11 | 10,12 | 10,10 | — | 98,0 | 1 | 0,0 | 0 |
| iq-probe | ok | 1,23 | 10,36 | 10,10 | — | 99,0 | 1 | 0,0 | 0 |
| iq-19-probe | ok | 1,23 | 10,37 | 10,09 | — | 99,0 | 1 | -8,0 | 0 |
| iq-copy-probe | ok | 4,10 | 9,70 | 10,11 | — | 99,0 | 1 | 2,0 | 128 |
| iq-copy-emb-probe | ok | 4,07 | 10,28 | 10,64 | — | 99,0 | 1 | 0,0 | 0 |
| iq-partial-probe | ok | 3,85 | 10,92 | 9,33 | — | 94,0 | 1 | -16,0 | 0 |
| iq-kv8-probe | ok | 1,23 | 10,31 | 10,05 | — | 99,0 | 1 | 0,0 | 0 |
| iq-t4-probe | ok | 1,03 | 10,37 | 10,12 | — | 99,0 | 1 | 0,0 | 0 |
| iq-wide-probe | ok | 1,02 | 10,37 | 10,13 | — | 99,0 | 1 | 0,0 | 0 |
| iq-nofa-probe | ok | 1,22 | 10,38 | 10,14 | — | 99,0 | 1 | 0,0 | 0 |
| iq-serial-probe | ok | 1,02 | 10,37 | 10,10 | — | 99,0 | 1 | 0,0 | 0 |
| iq-noopt-probe | ok | 1,02 | 10,37 | 10,11 | — | 99,0 | 1 | -8,0 | 0 |
| iq-d3-probe | ok | 2,25 | 12,24 | 12,00 | — | 99,0 | 1 | 0,0 | 0 |
| iq-copy-emb-trace | ok | 4,31 | 10,27 | 10,63 | — | 98,0 | 1 | 0,0 | 0 |
| iq-partial-trace | ok | 2,86 | 10,95 | 9,32 | — | 96,0 | 1 | -16,0 | 0 |
| iq-patch-probe-a | ok | 7,95 | 10,37 | 10,09 | — | 99,0 | 1 | 0,0 | 0 |
| iq-rows-probe-a | ok | 1,22 | 10,37 | 10,12 | — | 99,0 | 1 | 0,0 | 0 |
| iq-rows-probe-b | ok | 1,02 | 10,37 | 10,11 | — | 99,0 | 1 | 0,0 | 0 |
| iq-patch-probe-b | ok | 1,03 | 10,37 | 10,12 | — | 99,0 | 1 | 0,0 | 0 |
| iq-d4-p4-probe | ok | 2,25 | 12,24 | 11,99 | — | 99,0 | 1 | 0,0 | 0 |
| iq-d7-p4-probe | ok | 1,23 | 12,27 | 11,98 | — | 99,0 | 1 | 0,0 | 0 |
| iq-d15-p4-probe | ok | 1,44 | 12,28 | 11,99 | — | 99,0 | 1 | 0,0 | 0 |
| q3-probe | ok | 8,76 | 13,18 | 13,07 | — | 99,0 | 1 | 0,0 | 0 |
| q4-probe | ok | 9,79 | 14,67 | 14,55 | — | 99,0 | 1 | 0,0 | 0 |
| q4-d4-p4-probe | ok | 2,65 | 16,52 | 16,41 | — | 99,0 | 2 | 58,1 | 10376 |
| q4-d7-p4-probe | ok | 3,05 | 15,99 | 16,43 | — | 99,0 | 2 | -13,8 | 0 |
| q4-d15-p4-probe | ok | 2,63 | 16,34 | 16,33 | — | 99,0 | 2 | 19,6 | 5352 |
| meta-19-wide-probe | ok | 9,78 | 14,66 | 15,29 | — | 99,0 | 1 | -40,0 | 0 |
| meta-19-wide-d3-probe | ok | 2,65 | 16,04 | 17,31 | — | 99,0 | 2 | 408,8 | 38448 |
| iq-main-a | ok | 7,58 | 10,15 | 10,12 | — | 99,0 | 1 | -136,0 | 0 |
| iq-d7-p4-main-a | ok | 2,44 | 12,31 | 12,00 | — | 99,0 | 1 | -40,0 | 0 |
| iq-d7-p4-main-b | ok | 1,44 | 12,42 | 12,00 | — | 99,0 | 1 | -120,0 | 0 |
| iq-main-b | ok | 1,23 | 10,50 | 10,11 | — | 99,0 | 1 | -24,0 | 0 |
| mx4-native-ssd-probe | ok | 5,57 | 7,64 | 14,41 | 14,05 | 99,0 | 2 | 657,7 | 57456 |
| mx4-baseline-probe | ok | 6,82 | 14,77 | 15,13 | 14,74 | 100,0 | 1 | -72,0 | 0 |
| mx4-fused-probe | ok | 7,40 | 13,12 | 15,20 | 14,82 | 100,0 | 1 | -24,0 | 0 |
| mx4-native-probe | ok | 6,73 | 14,62 | 15,22 | 14,75 | 99,0 | 1 | -8,0 | 0 |
| mx4-native-fused-ssd-probe | ok | 6,72 | 5,26 | 14,52 | 14,06 | 99,0 | 1 | 0,0 | 0 |
| mx4-native-ssd-probe-staged | ok | 6,73 | 13,92 | 14,51 | 14,05 | 99,0 | 1 | -8,0 | 0 |
| mx4-native-fused-probe | ok | 6,81 | 5,80 | 15,22 | 14,77 | 99,0 | 1 | 0,0 | 0 |
| mx4-dflash2-probe | critical | 10,09 | 14,81 | 14,95 | — | 4,0 | 4 | 1779,9 | 115496 |
| mx4-dflash2-probe-staged | ok | 7,94 | 16,36 | 16,82 | 16,34 | 98,0 | 1 | -200,0 | 0 |
| mx4-fused-dflash2-probe | ok | 9,04 | 14,61 | 16,87 | 16,42 | 98,5 | 1 | -128,0 | 0 |
| mx4-kv8-probe | ok | 6,81 | 14,86 | 15,17 | 14,75 | 100,0 | 1 | -1100,4 | 8395 |
| mx4-ring8-probe | ok | 6,82 | 14,69 | 15,17 | 14,75 | 100,0 | 1 | -144,0 | 0 |
| mx4-serial-probe | ok | 6,83 | 14,77 | 15,14 | 14,74 | 99,0 | 1 | -64,0 | 0 |
| mx4-lookup-probe | ok | 6,82 | 14,75 | 15,21 | 14,74 | 99,0 | 1 | -16,0 | 0 |
| mx4-fused-s512-probe | ok | 7,40 | 13,07 | 15,38 | 14,91 | 100,0 | 1 | -16,0 | 0 |
| mx4-baseline-v33-probe | ok | 6,82 | 14,74 | 15,13 | 14,74 | 100,0 | 1 | 0,0 | 0 |
| mx4-omlx-probe | ok | 19,20 | 15,15 | 15,18 | — | 100,0 | 1 | -120,0 | 0 |
| mx4-omlx-d8-probe | ok | 5,52 | 15,16 | 15,16 | — | 100,0 | 1 | -8,0 | 0 |
| mx4-fused-dflash2-w3-probe | ok | 9,03 | 14,38 | 16,98 | 16,42 | 99,0 | 1 | -72,0 | 0 |
| mx4-fused-dflash2-w15-probe | ok | 9,04 | 14,40 | 16,93 | 16,42 | 99,0 | 2 | -80,0 | 0 |
| mx4-fused-dflash2-s512-probe | ok | 9,10 | 14,53 | 16,98 | 16,51 | 98,0 | 1 | 0,0 | 0 |
| mx4-latest-probe | failed | — | 0,39 | 0,31 | — | 4,0 | 1 | 0,0 | 0 |
| mx4-baseline-main-a | ok | 6,83 | 14,74 | 15,33 | 14,86 | 100,0 | 2 | -268,9 | 5777 |
| mx4-fused-dflash2-main-a | critical | — | 16,00 | 13,81 | — | 4,0 | 4 | 424,1 | 26916 |
| mx4-native-fused-ssd-dflash2-probe | ok | 9,98 | 6,69 | 16,13 | 15,66 | 99,0 | 2 | -24,0 | 0 |
| mx4-fused-ssd-dflash2-probe | ok | 9,02 | 14,14 | 16,16 | 15,72 | 98,0 | 2 | -48,0 | 0 |
| mx4-fused-ssd-dflash2-main-a | ok | 9,25 | 14,31 | 16,39 | 15,95 | 98,0 | 2 | -113,2 | 2484 |
| mx4-fused-ssd-dflash2-main-b | ok | 9,04 | 14,03 | 16,39 | 15,94 | 98,0 | 2 | 37,6 | 8036 |
| mx4-baseline-main-b | ok | 6,87 | 14,75 | 15,38 | 14,86 | 100,0 | 1 | -32,0 | 0 |
| mx4-native-fused-ssd-main-a | ok | 6,71 | 5,12 | 14,67 | 14,21 | 99,0 | 1 | -72,0 | 0 |
| mx4-native-fused-ssd-dflash2-main-a | ok | 11,14 | 6,68 | 16,35 | 15,96 | 99,0 | 2 | 141,2 | 23888 |
| mx4-native-fused-ssd-dflash2-main-b | ok | 10,07 | 6,69 | 16,35 | 15,94 | 99,0 | 2 | -24,9 | 456 |
| mx4-native-fused-ssd-main-b | ok | 6,72 | 5,26 | 14,69 | 14,21 | 99,0 | 1 | -104,1 | 0 |
| iq-kv8-quality | ok | 6,12 | 10,19 | 10,04 | — | 99,0 | 1 | 0,0 | 0 |
| q3-quality | ok | 8,96 | 13,13 | 13,09 | — | 99,0 | 1 | -24,0 | 0 |
| iq-rows-quality | ok | 6,95 | 10,23 | 10,11 | — | 99,0 | 1 | -8,0 | 0 |
| mx2-baseline-probe | failed | 4,61 | 8,54 | 8,68 | — | 99,0 | 1 | 0,0 | 0 |
| mx3-baseline-probe | ok | 5,67 | 11,44 | 12,00 | 11,54 | 100,0 | 1 | -16,0 | 0 |
| mx4-latest-probe-fix | ok | 6,82 | 14,75 | 15,13 | 14,74 | 100,0 | 1 | -24,0 | 0 |
| mx3-native-fused-ssd-dflash2-probe | ok | 8,93 | 5,57 | 13,18 | 12,71 | 99,0 | 1 | -104,1 | 0 |
| mxmix-baseline-probe | ok | 5,20 | 11,62 | 11,84 | 11,38 | 100,0 | 1 | 0,0 | 0 |
| mxmix-native-fused-ssd-dflash2-probe | failed | 8,93 | 6,01 | 12,65 | — | 98,5 | 1 | -8,0 | 0 |
| mx3-native-fused-ssd-dflash2-quality | ok | 8,92 | 5,57 | 13,27 | 12,84 | 99,0 | 1 | -96,0 | 0 |
| mx3-baseline-quality | ok | 5,71 | 11,51 | 12,03 | 11,60 | 100,0 | 1 | -32,0 | 0 |
| mxmix-baseline-quality | ok | 5,70 | 11,33 | 11,87 | 11,44 | 100,0 | 1 | -56,0 | 0 |
| q4-main-a | ok | 9,60 | 14,27 | 14,55 | — | 99,0 | 1 | -112,0 | 0 |
| q4-d7-p4-main-a | ok | 2,46 | 16,30 | 16,44 | — | 99,0 | 2 | -104,0 | 0 |
| q4-d7-p4-main-b | ok | 2,04 | 16,83 | 16,44 | — | 99,0 | 2 | -96,0 | 0 |
| q4-main-b | ok | 1,83 | 15,10 | 14,56 | — | 99,0 | 1 | -16,0 | 0 |
| meta-19-wide-main-a | ok | 9,61 | 14,76 | 15,30 | — | 99,0 | 1 | -24,0 | 0 |
| meta-19-wide-d3-main-a | ok | 2,46 | 16,11 | 17,60 | — | 99,0 | 2 | 293,8 | 49528 |
| meta-19-wide-d3-main-b | ok | 2,46 | 16,72 | 17,57 | — | 99,0 | 2 | -56,0 | 0 |
| meta-19-wide-main-b | ok | 17,95 | 10,05 | 15,30 | — | 99,0 | 2 | 2531,5 | 181984 |
| student-patch-copy-trace | ok | 4,70 | 9,89 | 9,95 | — | 98,0 | 2 | 0,0 | 0 |
| iq-patch-copy-main | ok | 4,70 | 10,40 | 9,97 | — | 99,0 | 1 | -8,0 | 0 |
| student-patch-copy-main | ok | 4,70 | 10,01 | 10,07 | — | 99,0 | 1 | -56,0 | 0 |
| mx4-native-fused-ssd-normalized-dflash2-main-a | critical | — | 6,73 | 13,67 | — | 7,5 | 4 | 549,5 | 34356 |
| mx3-native-fused-ssd-main-a | ok | 6,72 | 4,07 | 11,64 | 11,21 | 99,0 | 1 | -56,0 | 0 |
| mx3-native-fused-ssd-dflash2-main-a | ok | 8,92 | 5,57 | 13,31 | 12,94 | 99,0 | 1 | -24,0 | 0 |
| mx3-native-fused-ssd-dflash2-main-b | ok | 8,93 | 5,57 | 13,28 | 12,94 | 99,0 | 1 | -16,0 | 0 |
| mx3-native-fused-ssd-main-b | ok | 5,64 | 4,08 | 11,61 | 11,21 | 99,0 | 1 | 0,0 | 0 |

AGX é o máximo observado de memória em uso no acelerador do sistema. MLX é o pico do alocador relatado em uma requisição. RSS é o pico amostrado do processo monitorado. As três medições têm escopos distintos e se sobrepõem. A partida termina em HTTP 200 de saúde. O oMLX carrega os pesos no primeiro pedido. As tentativas sem servidor estão em [processos.json](processos.json).
