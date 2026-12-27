# Controles de desempenho no M4

O [resumo](summary.json) preserva as medianas sem o aquecimento e o [diretório de amostras](runs) contém uma linha por pedido, incluindo o aquecimento. As tabelas de geração usam tokens/s informados pelos motores. TTFT é a espera pelo primeiro texto e total é o tempo até o final da transmissão, ambos em segundos. As comparações entre bibliotecas envolvem implementações e versões distintas. Aplique o [protocolo de reprodução](reproducao.md) para comparar em outra máquina.

## Agrupamento das leituras PLE no MLX-LM

Controle por cabeça A, candidato agrupado B. Cada execução inicia um processo novo e usa os mesmos pesos Qwen4 de 3 bits. Foram cinco entradas curtas e três longas por rodada. As três repetições têm teto de 64 tokens. Todos os pedidos de velocidade atingiram o teto. Os downloads de pesos e compilações do laboratório ficaram pausados durante as quatro rodadas. A memória de arquivos e o swap do macOS não foram reinicializados.

| Ordem | Curta | TTFT | Total | Longa | TTFT | Total | Repetição | Acertos |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [A1](runs/mlx-a1.jsonl) | 32,38 | 0,394 | 4,35 | 29,76 | 8,41 | 12,72 | 37,07 | 6/8 |
| [B1](runs/mlx-b1.jsonl) | 36,49 | 0,388 | 3,89 | 33,08 | 8,17 | 12,04 | 37,32 | 6/8 |
| [B2](runs/mlx-b2.jsonl) | 36,09 | 0,388 | 3,94 | 33,26 | 8,40 | 12,28 | 37,54 | 6/8 |
| [A2](runs/mlx-a2.jsonl) | 35,40 | 0,395 | 4,02 | 31,91 | 8,24 | 12,33 | 37,05 | 6/8 |

Os 20 hashes de resposta coincidiram em cada par, incluindo o aquecimento. Os erros foram nas perguntas de Python e JavaScript. Os testes de unidade compararam também os bits BF16 do embedding com o caminho nativo em um modelo reduzido, incluindo EOS no meio da sequência e uma etapa com cache. O pico MLX foi de **15,22 GiB** nas quatro rodadas, com 8,34 GiB de tabelas mapeadas no SSD. A PLE está na camada de índice 2 deste checkpoint e possui 16 cabeças. A mudança reduz as sincronizações para reunir índices e o número de chamadas de desquantização, mantendo o mesmo conjunto de pesos.

| Par | Geração curta | Geração longa | Média geométrica do ganho | Hashes iguais |
|---|---:|---:|---:|---:|
| B1/A1 | +12,69% | +11,18% | +11,93% | 20/20 |
| B2/A2 | +1,95% | +4,20% | +3,07% | 20/20 |

**Decisão.** Preservar o modo por cabeça como padrão. O candidato ficou acima em ambas as rodadas, mas o segundo par falhou o critério de +5% do [protocolo de calibração](../../strata-calibracao-qwen4.md). A própria referência curta passou de 32,38 para 35,40. A diferença entre as duas partidas A alerta para efeitos de aquecimento e carga. O critério é uma regra de engenharia, sem teste de significância.

## Qwen4 no oMLX com e sem DFlash2

Mesmos pesos do MLX-LM, com o motor VLM de texto do oMLX e paginação PLE. O log confirmou fusão das projeções gate e up das 40 camadas e ativação de operações Metal de GDN e especialistas. O caminho fundido de hiperconexões recusou a projeção em 3 bits e manteve a implementação convencional. As versões dos motores estão no [manifesto](manifest.json).

| Grupo | Pedidos por configuração | [Base](runs/omlx-base.jsonl) | [DFlash2](runs/omlx-draft.jsonl) | Diferença | Total base | Total DFlash2 | Aceitos/propostos |
|---|---:|---:|---:|---:|---:|---:|---:|
| Repetição | 3 | 46,04 | 49,10 | +6,65% | 1,69 | 1,59 | 70/120 |
| Curta | 5 | 44,89 | 41,28 | −8,04% | 3,23 | 3,48 | 142/303 |
| Longa | 3 | 43,32 | 40,36 | −6,83% | 12,30 | 12,92 | 96/172 |
| Listas | 3 | 43,98 | 52,61 | +19,62% | 55,36 | 46,43 | 3.659/4.338 |

Cada um dos 23 hashes coincidiu com o controle. Ambos acertaram **4/8**, com erros nas duas questões de código, na concordância verbal e na cor da sala. O oMLX registrou pausas adaptativas para recuperar margem de memória no prefill longo. Com DFlash2, houve suspensão do auxiliar em quatro entradas curtas e duas longas. Os [contadores por segmento](omlx-drafting.json) incluem os períodos em que o auxiliar fez propostas. A taxa de geração cobre o pedido inteiro. O log de carga indicou 14,63 GiB sem e 15,52 GiB com auxiliar. O [formatador do oMLX](https://github.com/jundot/omlx/blob/v0.8.7/omlx/model_discovery.py#L2248-L2254) divide por 1.024 a cada unidade e mostra o rótulo GB. A estimativa de pico de outro alocador não é diretamente comparável.

| Pedido de 60 produtos | Tokens de saída | Término | Base | DFlash2 | Válido nos dois |
|---|---:|---|---:|---:|---|
| Geral | 3.072 | Limite | 43,77 | 47,82 | Não |
| Papelaria | 2.423 | Natural | 44,07 | 52,61 | Não |
| Ferramentas | 2.329 | Natural | 43,98 | 54,96 | Não |

A taxa de aceitação de 84,35% nas listas ajuda a explicar a aceleração nesse tipo de geração. Os hashes não permitem inferir qual campo ou regra invalidou cada lista. Aumentar o orçamento de saída sozinho não corrige as duas respostas que encerraram naturalmente. A próxima verificação útil é exigir esquema e validar unicidade com o mesmo corretor, em uma série separada.

**Limite desta comparação.** Houve downloads do laboratório durante o controle e parte da rodada DFlash2. Os downloads terminaram às 13h54min11s no horário local, durante a primeira lista com auxiliar. As duas séries usam a ordem base e depois DFlash2. Não há repetição invertida completa para atribuir os ganhos somente ao auxiliar.

## Muse Glimmer 1.5 no llama.cpp

Cada triagem contém uma repetição, uma curta, uma longa e as oito perguntas objetivas depois do aquecimento. Cada taxa ou tempo por entrada é uma observação. Não estime dispersão com esses números. O texto do usuário é o mesmo do Qwen4. O tokenizer e o sistema Muse geraram outra quantidade de tokens de entrada.

| Pesos e auxiliar | Repetição | Curta | TTFT | Total | Longa | TTFT | Total | Acertos | RSS máx. amostrado, GiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [UD-Q2_K_XL](runs/muse2-base.jsonl) | 7,08 | 7,00 | 3,54 | 21,69 | 7,03 | 40,24 | 58,32 | 7/8 | 11,92 |
| [UD-Q3_K_XL](runs/muse3-base.jsonl) | 6,82 | 6,88 | 3,50 | 21,95 | 6,79 | 38,22 | 56,93 | 7/8 | 13,42 |
| [Meta INT4 Q4_K](runs/muse4-base.jsonl) | 6,47 | 6,48 | 3,52 | 23,11 | 6,34 | 39,69 | 59,71 | 7/8 | 14,84 |
| [Q4_K, novo controle](runs/muse4-control.jsonl) | 6,62 | 6,77 | 3,51 | 22,26 | 6,71 | 39,40 | 58,33 | 7/8 | 14,82 |
| [Q4_K e DFlash2 até 7](runs/muse4-pilot.jsonl) | 10,32 | 8,09 | 4,01 | 19,71 | 7,46 | 42,83 | 59,85 | 7/8 | 15,30 |
| [Q4_K e DFlash2 até 3](runs/muse4-draft3.jsonl) | 9,95 | 8,01 | 3,55 | 19,41 | 7,67 | 38,74 | 55,30 | 7/8 | 16,41 |

O Q2 economizou 3,25 GB decimais de arquivo em relação ao Q4. As versões UD usam precisão mista. O Q4 oficial vem do caminho INT4 da Meta. A diferença observada reúne quantizador, pesos e momento da medição. Em especial, os dois primeiros ensaios cronológicos, DFlash2 com 7 e controle Q4, coincidiram com downloads. Seguiram-se Q2, Q3 e DFlash2 com 3 sem downloads. O controle final repetiu o Q4 sem downloads. Todas as sessões erraram a questão de Python. O gabarito tem alcance limitado para escolher uma quantização para código.

As duas janelas de DFlash2 conservaram os 12 hashes do Q4. Na curta, foram aceitas 65 de 181 propostas com 3 contra 73 de 358 com 7. Na longa, 64 de 186 contra 69 de 392. A janela maior fez quase o dobro de propostas por poucos tokens aceitos a mais. Na longa com 7, o ganho de 17,62% na geração veio acompanhado de TTFT 7,92% maior. O tempo total subiu 0,15 s. Em relação ao novo controle sem transferências de pesos, a janela de 3 preservou os 12 hashes e aumentou a taxa de geração em 18,22% na curta e 14,37% na longa. O **tempo total caiu 12,78% e 5,20%**, respectivamente. O controle foi posterior e houve testes de outros motores entre os dois. Falta uma sequência com a ordem invertida e mais entradas para generalizar o ganho.

O log das três quantizações confirmou 53/53 camadas no M4. Com DFlash2 de 3, foram mais 6/6 do auxiliar no Metal. O alvo Q4 mapeou 14.225,66 MiB no Metal e o auxiliar 1.784,23 MiB. O KV do alvo reservou 52 MiB globais e 87,75 MiB locais para 2.304 células. O auxiliar reservou 45 MiB. Os 139,75 MiB do alvo excedem os 130 MiB de conteúdo útil calculados na [pesquisa](pesquisa.md) porque a reserva de janela incluiu mais 256 posições. O log e o RSS descrevem perspectivas diferentes dos mesmos recursos.

## Qwen4 Q2_K no llama.cpp

Três sessões sequenciais sem downloads. O llama.cpp leu sob demanda o tensor `per_layer_token_embd.weight` de **10.986,57 MiB** a partir de três arquivos GGUF que totalizam 27,9 GB. O log confirmou 41/41 camadas no Metal, 42/42 com a cabeça MTP e 6/6 adicionais no DFlash2. A memória KV do alvo somou 100 MiB em duas reservas de 80 e 20. O MTP é um arquivo Q4_0 separado. Ambos os auxiliares usaram no máximo três propostas e probabilidade mínima zero. Para cada sessão, cinco entradas curtas e três longas.

| Modo | Repetição | Curta | TTFT | Total | Longa | TTFT | Total | Acertos | RSS máx. amostrado, GiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [Base](runs/qwen2-base.jsonl) | 25,92 | 26,50 | 0,41 | 5,21 | 25,81 | 9,12 | 14,04 | 7/8 | 15,61 |
| [MTP](runs/qwen2-mtp.jsonl) | 42,68 | 28,30 | 0,46 | 4,94 | 30,27 | 10,37 | 14,51 | 7/8 | 16,55 |
| [DFlash2](runs/qwen2-draft.jsonl) | 31,67 | 23,46 | 0,45 | 5,86 | 24,16 | 10,05 | 15,30 | 7/8 | 16,45 |

Todos erraram a pergunta de Python. O MTP aceitou 320/937 propostas nas curtas e 227/459 nas longas, contra 238/1.179 e 173/620 no DFlash2. O MTP elevou a geração curta em 6,79% e longa em 17,29%, mas a espera até texto aumentou 10,38% e 13,78%. O tempo total das longas piorou em 3,40%. A repetição reutiliza a mesma frase de aquecimento, sem cache de prompt. Só ela teve ganho alto com ambos os auxiliares.

Os 20 hashes dos dois métodos especulativos coincidiram entre si. Houve 15/20 iguais ao controle. Divergiram o aquecimento, as três repetições do mesmo texto e `short-4`. Portanto, são dois prompts distintos com divergência. As oito respostas objetivas permaneceram iguais. Não há evidência de equivalência bit a bit com o controle. Repetir com logging numérico antes de atribuir a causa a qualquer componente. O ganho de velocidade sozinho não autoriza promover um perfil.

## Muse Glimmer 1.5 no ExecuTorch da Meta

A instância local de `muse-inference 0.1.0rc7` abriu o mesmo arquivo Metal INT4 de texto nas duas sessões. O log confirmou o backend MLX com 15 cadeias de kernels para o M4. Com `--dflash`, o executor registrou DFlash2 com bloco de 16 e até sete propostas por rodada. O stream não expôs a taxa de decodificação nem a contagem de propostas. Abaixo, as taxas de ponta a ponta incluem a entrada, com **uma observação por célula**.

| Configuração | Repetição, s | TTFT curta, s | Total curto, s | Curta, tok/s | TTFT longa, s | Total longo, s | Longa, tok/s | Acertos |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [Sem auxiliar](runs/helion-base.jsonl) | 12,55 | 3,43 | 21,69 | 5,90 | 40,26 | 59,44 | 2,15 | 7/8 |
| [DFlash2](runs/helion-draft.jsonl) | 8,27 | 3,83 | 17,11 | 7,48 | 44,58 | 61,04 | 2,10 | 7/8 |

A ordem foi DFlash2 e depois controle, durante a transferência dos pesos MLX. As durações totais caíram 34,05% na repetição e 21,12% na curta, mas subiram 2,70% na longa. Os oito textos objetivos foram idênticos pelo hash e o erro foi Python. Divergiram os quatro hashes de velocidade, incluindo aquecimento. O servidor contou um token a menos nas respostas objetivas que o llama.cpp mesmo com textos iguais em sete questões. No ExecuTorch, o PID amostrado é do servidor HTTP. O RSS desse processo omite o trabalhador que executa a inferência.

## Limite de memória do Qwen4 em quatro bits

Inspecionamos o primeiro MiB do segundo fragmento oficial Q4_K_M na [mesma revisão do ggml-org](https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF/tree/3491e7cd686ae33d406931faf76db98fc6cb9c06). A distância entre os offsets de `per_layer_token_embd.weight` e do tensor seguinte é 11.520.258.048 bytes. As três partes somam 32.897.838.496 bytes. Restam **19,91 GiB** fora da tabela, incluindo cabeçalhos, antes de KV, buffers do motor e páginas de PLE em uso. O log local informou 19.069,67 MB como conjunto de trabalho recomendado, aproximadamente 17,76 GiB. Por essa margem, o ensaio de Qwen4 Q4_K_M ficou na análise de metadados. Esse limiar é uma recomendação de desempenho. O cálculo não demonstra impossibilidade de execução com paginação adicional. Os offsets e o hash do intervalo lido estão no manifesto.

## Qwen4 em listas de 60 produtos

Uma lista só foi aceita após encerramento natural e aprovação das regras de estrutura, tipos e unicidade. As taxas são medianas das três solicitações, incluindo tentativas inválidas. A coluna de duração também usa as três tentativas. Uma lista encerrada naturalmente ainda pode ser inválida.

| Motor e pesos | Geração, tok/s | Ponta a ponta, tok/s | Total, s | Geral | Papelaria | Ferramentas |
|---|---:|---:|---:|---|---|---|
| [MLX-LM 3 bits, agrupado](runs/mlx-b-lists.jsonl) | 34,67 | 34,47 | 86,17 | Limite | Válida | Inválida |
| [oMLX 3 bits](runs/omlx-base.jsonl) | 43,98 | 43,67 | 55,36 | Limite | Inválida | Inválida |
| [oMLX 3 bits com DFlash2](runs/omlx-draft.jsonl) | 52,61 | 52,19 | 46,43 | Limite | Inválida | Inválida |
| [llama.cpp Q2_K com MTP](runs/qwen2-mtp-lists.jsonl) | 41,61 | 41,38 | 69,38 | Limite | Válida | Válida |

O Q2_K com MTP entregou papelaria em 51,99 s e ferramentas em 69,38 s. Aceitou 5.625 das 7.563 propostas nas três listas. Os pesos e o motor mudaram juntos. Não há controle Q2_K sem MTP para listas, portanto não é possível atribuir os acertos ao MTP. No MLX-LM, a lista de papelaria usou 2.987 tokens, contra 2.325 no Q2_K. Parte da diferença de latência vem do tamanho da resposta. Ambas as rodadas dedicadas a listas coincidiram parcialmente com downloads. Nenhum candidato passou nas três solicitações.

## Muse Glimmer 1.5 com os pesos MLX

O checkpoint afim de 4 bits, com grupos de 64, contém 19.514.005.504 bytes de tensores. Somando os intervalos `data_offsets` dos quatro arquivos Safetensors, 15.670.313.984 bytes pertencem a `language_model`. Carregar apenas a linguagem deixa de fora 3,58 GiB de visão. O pico do alocador em MLX-LM foi de 15,06 GiB na entrada longa. Os oito hashes das respostas objetivas coincidiram com os do Q4_K do llama.cpp. Os quatro de velocidade divergiram. Mesmo número de bits e mesma família de modelo não garantem os mesmos pesos e operações.

| Configuração | Geração curta, tok/s | TTFT curta, s | Total curto, s | Geração longa, tok/s | TTFT longa, s | Total longo, s | Acertos |
|---|---:|---:|---:|---:|---:|---:|---:|
| [MLX-LM](runs/muse-mlx.jsonl) | 6,33 | 3,45 | 23,69 | 6,53 | 38,44 | 58,07 | 7/8 |
| [oMLX, somente linguagem](runs/omlx-muse.jsonl) | 6,73 | 6,36 | 22,23 | 6,57 | 40,20 | 55,87 | 7/8 |

As duas séries MLX usaram os mesmos arquivos, sem downloads. O oMLX registrou 14,82 GiB na carga e reduziu o bloco de leitura da entrada longa de 2.048 para 1.024 tokens. Registrou um token a mais na entrada de cada pedido e um a menos na saída de cada questão objetiva. As oito respostas objetivas tiveram o mesmo hash entre MLX-LM e oMLX. As quatro de velocidade divergiram. A medição de TTFT inclui o tempo que o servidor leva para liberar o primeiro texto visível ao cliente. O [parser de canais do Muse no oMLX](https://github.com/jundot/omlx/blob/v0.8.7/omlx/adapter/muse_glimmer.py) pode reter texto enquanto procura o cabeçalho de uma mensagem. A espera do usuário pode assim diferir do tempo até o primeiro token interno.

## Dividir o Muse denso em grupos

Em um [experimento numérico com os pesos MLX de 4 bits](../../../scripts/mlx-comparison/muse_groups.py), usamos 89 posições em três textos puros do plano. Em cada uma das camadas 0, 25 e 51, separamos as 19.968 ativações da rede feed-forward em oito grupos contíguos de 2.496. As camadas seguintes sempre receberam o caminho denso original. Projetamos cada grupo separadamente, somamos em FP32 e comparamos com a saída densa antes da normalização posterior. Para cada token, escolhemos a melhor soma de dois entre oito grupos, examinando todas as 28 combinações, e de quatro entre oito, todas as 70. Essa escolha conhece a saída correta e seria cara demais para usar como roteador em produção.

Cada célula abaixo é a mediana por posição do erro relativo `||saída parcial − saída densa||₂ / ||saída densa||₂`, em porcentagem. O [JSONL numérico](groups.jsonl) guarda também o percentil 90 e o máximo. A soma de todos os grupos tem pequeno erro de arredondamento porque muda a ordem das operações.

| Entrada | Camada | Posições | Todos os grupos | Melhor 2/8 | Melhor 4/8 |
|---|---:|---:|---:|---:|---:|
| short-0 | 0 | 33 | 0,20% | 69,86% | 45,75% |
| short-0 | 25 | 33 | 0,20% | 76,84% | 55,60% |
| short-0 | 51 | 33 | 0,20% | 72,68% | 52,38% |
| quality-2 | 0 | 29 | 0,17% | 68,54% | 43,92% |
| quality-2 | 25 | 29 | 0,20% | 77,18% | 56,97% |
| quality-2 | 51 | 29 | 0,21% | 74,24% | 53,46% |
| json-0 | 0 | 27 | 0,19% | 70,30% | 46,01% |
| json-0 | 25 | 27 | 0,20% | 76,99% | 56,14% |
| json-0 | 51 | 27 | 0,20% | 74,09% | 53,89% |

O resultado desfavorece o corte direto em grupos contíguos sem reponderação ou novo treinamento. O erro da camada não mede a queda de acerto do modelo completo. Uma partição aprendida, um roteador treinado e a recalibração das matrizes podem mudar o resultado. Não foram treinados novos especialistas, não foi salvo um modelo convertido e este teste não estima aceleração. Veja as [alternativas de pesquisa](pesquisa.md#vale-transformar-o-muse-em-moe).
