# Qwen4 e Muse nos mesmos pedidos

Na RTX 5070, a taxa de geração do **Qwen4 GSQ-RCO Q3_K com MTP 3 e raciocínio desligado** foi 2,52 vezes a do Muse UD-IQ2_XXS sem auxiliar nas entradas curtas e 2,63 vezes nas longas. O Qwen4 exibiu texto nas dez entradas. O Muse passou em todas as nove questões de formato estrito, frente a duas do Qwen4. As três listas JSON de dez produtos foram válidas nos dois modelos.

No Mac mini M4, o **Muse MLX de 3 bits com DFlash2** exibiu texto em 24 de 24 pedidos em cada rodada. Manteve os nove acertos e as três listas. O de 4 bits gerou mais tokens por segundo, mas nenhum dos cinco pedidos longos mostrou texto em 128 tokens. A variante de 3 bits perdeu fidelidade no [corpus de 2.040 previsões](mlx-lab/README.md). A coincidência em nove respostas curtas não garante qualidade equivalente para outros textos.

## Quanto se espera pela resposta

Cada par de números mostra **curtas / longas**, cinco pedidos por grupo. Geração em tokens/s, primeiro texto e duração em segundos. São medianas por execução. A primeira saída do motor pode conter só raciocínio. O tempo até texto considera apenas os pedidos que exibiram conteúdo e deve ser lido com a coluna seguinte. O traço indica que nenhum exibiu texto. A duração inclui processamento da entrada e todas as saídas. A última coluna soma os tempos de cliente dos 24 pedidos, sem aquecimento nem carga do servidor.

| Máquina e perfil | Geração | Primeiro texto | Com texto por grupo | Duração | Com texto em 24 | Soma em s |
|---|---:|---:|---:|---:|---:|---:|
| RTX · Qwen4 off | 119,80 / 121,90 | 0,24 / 3,76 | 5 / 5 | 1,29 / 4,77 | 24 | 63,75 |
| RTX · Qwen4 low | 130,60 / 152,80 | 0,98 / — | 5 / 0 | 1,23 / 4,53 | 17 | 69,60 |
| RTX · Muse IQ2_XXS | 47,63 / 46,30 | 2,01 / 3,00 | 5 / 2 | 2,93 / 4,52 | 21 | 122,13 |
| M4 · Muse IQ2_XXS A | 7,56 / 7,50 | 14,98 / 45,38 | 5 / 2 | 20,80 / 55,25 | 21 | 955,04 |
| M4 · Muse IQ2_XXS B | 7,62 / 7,53 | 14,82 / 45,29 | 5 / 2 | 20,61 / 54,85 | 21 | 953,60 |
| M4 · Muse IQ2_XXS + DFlash2 A | 15,42 / 11,26 | 8,02 / 42,40 | 4 / 4 | 12,28 / 49,89 | 22 | 641,39 |
| M4 · Muse IQ2_XXS + DFlash2 B | 15,42 / 11,24 | 8,00 / 42,28 | 4 / 4 | 12,29 / 49,84 | 22 | 641,50 |
| M4 · Muse MLX 3 bits + DFlash2 A | 15,16 / 12,19 | 10,50 / 45,08 | 5 / 5 | 11,67 / 47,71 | 24 | 576,89 |
| M4 · Muse MLX 3 bits + DFlash2 B | 15,43 / 12,59 | 10,32 / 44,45 | 5 / 5 | 11,46 / 47,24 | 24 | 573,89 |
| M4 · Muse MLX 4 bits + DFlash2 A | 18,53 / 14,83 | 8,98 / — | 3 / 0 | 10,18 / 46,25 | 17 | 551,43 |
| M4 · Muse MLX 4 bits + DFlash2 B | 18,69 / 14,65 | 9,05 / — | 3 / 0 | 9,90 / 45,58 | 17 | 549,91 |

Nas três listas com estrutura válida, a mediana de duração por pedido foi de **2,77 s** com o Qwen4 off e **8,29 s** com o IQ2_XXS na RTX. O Muse MLX 3 bits com DFlash2 no M4 levou **19,49 s** e **19,42 s**. Esse recorte compara pedidos que todos concluíram e que o corretor aceitou.

O Qwen4 em `low` produziu o primeiro trecho em 3,68 s nas longas, porém esgotou o orçamento sem mostrar a resposta. Também ocorreu em código e na questão de Python, ambas de 512 tokens. Em todas as séries da tabela, as dez entradas de velocidade, o código e o manual atingiram o limite de saída. Texto visível nesse recorte pode estar incompleto. Não houve avaliação da correção dos programas ou do manual.

## Cumprimento das instruções

O [corretor Rust](../../../../scripts/muse-rtx5070/runner/src/quality.rs) avalia a resposta no formato pedido. O placar estrito exige término natural. A interpretação das reprovações do Qwen4 vem da [revisão de conteúdo feita no Windows](../../../muse-glimmer-vs-qwen4-rtx5070.md#qualidade-e-cumprimento-do-pedido). “Extra” identifica conteúdo correto envolto em explicação, Markdown ou estrutura maior que a solicitada. O texto adicional pode impedir o consumo direto por outra aplicação.

| Questão | Qwen4 off · RTX | Qwen4 low · RTX | Muse · todas as linhas acima |
|---|---|---|---|
| Expressão Rust | Extra | Acerto | Acerto |
| Saída de Python | Acerto | Sem texto | Acerto |
| Consultar pedido | Extra | Extra | Acerto |
| Reservar lote | Extra | Extra | Acerto |
| Quantidade de kits | Extra | Acerto | Acerto |
| Ordem das tarefas | Contradição | Extra | Acerto |
| Registros ativos | Desempate incorreto | Extra | Acerto |
| Revisão mais nova | Revisão anterior | Acerto | Acerto |
| Concordância verbal | Acerto | Acerto | Acerto |
| **Placar estrito** | **2/9** | **4/9** | **9/9** |
| **Listas de dez produtos** | **3/3** | **3/3** | **3/3** |

O Qwen4 passa a **6/9 em off** e **8/9 em low** quando a revisão tolera conteúdo extra e mantém a exigência de consistência. Em cada linha do Muse no M4, as nove respostas com gabarito coincidiram byte a byte pelo SHA-256 com as do IQ2_XXS na RTX. Nas listas, os critérios conferem estrutura e restrições de valores, permitindo diferenças no texto. Só uma das três listas do IQ2_XXS com DFlash2 no M4 reproduziu o hash da lista correspondente no Windows. Nenhuma das outras configurações do M4 na tabela reproduziu esses hashes de listas.

## Os oito pedidos também medidos com Qwen4 no Mac

Este recorte usa somente `short-0` a `short-4` e `long-0` a `long-2`, todos de 128 tokens. Na [primeira campanha no M4](../comparacoes.md), as demais questões e listas tinham outro gabarito ou limite. Por isso ficam fora desta comparação. As três linhas da RTX e as do Muse no M4 foram recalculadas para as mesmas três longas. A geração e a duração usam as medianas das cinco curtas e das três longas. O tempo até o primeiro texto considera apenas as respostas visíveis contadas na última coluna.

| Máquina e perfil | Geração em tokens/s | Primeiro texto em s | Duração em s | Com texto por grupo |
|---|---:|---:|---:|---:|
| RTX · Qwen4 GSQ-RCO Q3_K off | 119,80 / 119,10 | 0,24 / 3,76 | 1,29 / 4,83 | 5 / 3 |
| RTX · Qwen4 GSQ-RCO Q3_K low | 130,60 / 145,70 | 0,98 / — | 1,23 / 4,63 | 5 / 0 |
| RTX · Muse IQ2_XXS | 47,63 / 46,34 | 2,01 / 3,02 | 2,93 / 4,53 | 5 / 1 |
| M4 · Qwen4 Q2_K | 26,50 / 25,81 | 0,41 / 9,12 | 5,21 / 14,04 | 5 / 3 |
| M4 · Qwen4 Q2_K + MTP 3 | 28,30 / 30,27 | 0,46 / 10,37 | 4,94 / 14,51 | 5 / 3 |
| M4 · Qwen4 Q2_K + DFlash2 | 23,46 / 24,16 | 0,45 / 10,05 | 5,86 / 15,30 | 5 / 3 |
| M4 · Qwen4 MLX-LM 3 bits, PLE por cabeça A1 | 32,38 / 29,76 | 0,39 / 8,41 | 4,35 / 12,72 | 5 / 3 |
| M4 · Qwen4 MLX-LM 3 bits, PLE agrupada B1 | 36,49 / 33,08 | 0,39 / 8,17 | 3,89 / 12,04 | 5 / 3 |
| M4 · Qwen4 MLX-LM 3 bits, PLE agrupada B2 | 36,09 / 33,26 | 0,39 / 8,40 | 3,94 / 12,28 | 5 / 3 |
| M4 · Qwen4 MLX-LM 3 bits, PLE por cabeça A2 | 35,40 / 31,91 | 0,40 / 8,24 | 4,02 / 12,33 | 5 / 3 |
| M4 · Qwen4 oMLX 3 bits | 44,89 / 43,32 | 0,37 / 9,38 | 3,23 / 12,30 | 5 / 3 |
| M4 · Qwen4 oMLX 3 bits + DFlash2 | 41,28 / 40,36 | 0,38 / 9,76 | 3,48 / 12,92 | 5 / 3 |
| M4 · Muse IQ2_XXS A | 7,56 / 7,40 | 14,98 / 45,80 | 20,80 / 55,29 | 5 / 1 |
| M4 · Muse IQ2_XXS B | 7,62 / 7,55 | 14,82 / 45,58 | 20,61 / 54,89 | 5 / 1 |
| M4 · Muse IQ2_XXS + DFlash2 A | 15,42 / 10,98 | 8,02 / 42,41 | 12,28 / 50,25 | 4 / 3 |
| M4 · Muse IQ2_XXS + DFlash2 B | 15,42 / 10,99 | 8,00 / 42,29 | 12,29 / 50,14 | 4 / 3 |
| M4 · Muse MLX 3 bits + DFlash2 A | 15,16 / 12,19 | 10,50 / 45,08 | 11,67 / 47,71 | 5 / 3 |
| M4 · Muse MLX 3 bits + DFlash2 B | 15,43 / 12,59 | 10,32 / 44,45 | 11,46 / 47,24 | 5 / 3 |
| M4 · Muse MLX 4 bits + DFlash2 A | 18,53 / 13,03 | 8,98 / — | 10,18 / 46,48 | 3 / 0 |
| M4 · Muse MLX 4 bits + DFlash2 B | 18,69 / 13,31 | 9,05 / — | 9,90 / 46,22 | 3 / 0 |

Entre os perfis do Qwen4 no M4, todos exibiram texto nos oito pedidos. O oMLX sem auxiliar foi o mais rápido em geração. No MLX-LM, mesmo a variante por cabeça exibiu o primeiro texto antes nas longas. O menor tempo até esse texto foi de 8,17 s com a PLE agrupada na rodada B1. O histórico relata transferências simultâneas durante parte do teste do oMLX. As linhas de Qwen4 no Mac vêm dos [registros históricos](../runs/), com pesos, templates e motores próprios. Elas não medem a velocidade do arquivo GSQ-RCO da RTX no Mac.

## Rastreabilidade

Os perfis da RTX são [qwen-main](../../muse-rtx5070-2026-12-19/runs/qwen-main.jsonl), [qwen-low](../../muse-rtx5070-2026-12-19/runs/qwen-low.jsonl) e [xxs-main](../../muse-rtx5070-2026-12-19/runs/xxs-main.jsonl). O [manifesto da RTX](../../muse-rtx5070-2026-12-19/profiles.json) identifica o Strata 0.2.32 com MTP 3 e KV INT8 para Qwen4. O IQ2_XXS da tabela é o Muse da Unsloth. O [registro dos pesos da RTX](../../muse-rtx5070-2026-12-19/weights.json) coincide em revisão, tamanho e SHA-256 com o [manifesto do Mac](manifest.json). O controle da RTX usou o llama.cpp b13514 CUDA com o embedding na GPU e cópia dos pesos. O M4 usou o b13514 Metal com arquivo mapeado e consulta do embedding na CPU. Ambos usaram KV F16. Todas as séries do Muse nesta página usaram `low`.

As séries A e B vêm do [JSONL do Mac](resultados.jsonl). O controle IQ2_XXS corresponde a `iq-main` e a variante com DFlash2 a `iq-d7-p4-main`. MLX de 3 e 4 bits corresponde a `mx3-native-fused-ssd-dflash2-main` e `mx4-native-fused-ssd-dflash2-main`, com o [motor Rust e MLX C++](apple-native/dflash2.md). As variantes DFlash2 do Muse usam até sete propostas e limiar 0,4. Hardware, tokenização, template, modelo e modo de raciocínio interferem nos tempos. As taxas contam tokens de raciocínio.

Na raiz, execute `python3 -B scripts/muse-rtx5070/mac/respostas.py`. O [script](../../../../scripts/muse-rtx5070/mac/respostas.py) confere ID, SHA-256 do texto UTF-8 e limite de saída da [suíte](../../../../scripts/muse-rtx5070/mac/suite.json), inclusive o aquecimento que descarta do cálculo. O [resultado estruturado](respostas.json) separa a bateria completa em `runs` e a interseção de oito em `shared`. Inclui tempos até o primeiro trecho e até o primeiro texto, totais, taxas, contagens, acertos e IDs ausentes. O cliente histórico registrava diretamente o primeiro texto. A revisão manual do Windows fica em campos separados. O script não acessa os modelos nem recupera o texto das respostas.
