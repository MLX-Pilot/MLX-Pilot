# Qwen4 de 3 bits com HC3 e raciocínio alto no oMLX

**No Mac mini M4 de 24 GiB, eu manteria o HC3 em `off` para respostas rápidas.** Com o mesmo teto de 1.024 tokens, `high` e `off` geraram cerca de 51 tok/s nas entradas curtas e 48 nas longas. Mas a primeira palavra da resposta curta levou 4,10 s em `high` e 0,37 s em `off`. Com raciocínio alto, 18 dos 52 pedidos medidos gastaram todo o orçamento sem mostrar a resposta.

Aumentar a saída até 3.072 recuperou três acertos de conteúdo e levou o `high` ao mesmo 14/36 do controle. O formato exato ficou em 5/36. Para o uso diário com prioridade à qualidade, a [rodada anterior de 4 bits, 75% dos especialistas residentes](../2026-12-20-qwen4/README.md) segue à frente com 21/36 e 13/36. Essa última referência é histórica. Nesta rodada de 20/12/2026 só foi executado o Qwen4 de 3 bits.

## O que chegou ao usuário

| Limite de saída | Esforço | Conteúdo /36 | Estrito /36 | Com texto /52 | Texto e parada normal /52 | Texto nos itens avaliados /36 | Tempo dos 49 novos | Texto final tok/s |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Original | off | 14 | 8 | 52 | 31 | 36 | 218 s | 34,18 |
| Original | high | 9 | 5 | 18 | 14 | 16 | 406 s | 1,00 |
| 1.024 | off | 14 | 8 | 52 | 41 | 36 | 429 s | 42,12 |
| 1.024 | high | 11 | 5 | 34 | 28 | 21 | 758 s | 9,31 |
| 3.072 ou 1.200 nas longas | high | 14 | 5 | 37 | 32 | 24 | 1.455 s | 9,81 |

- Cada série tem um aquecimento, três repetições e 49 pedidos novos. Os 52 medidos incluem as repetições. As 36 questões com gabarito são 24 de qualidade e 12 de rotina. As cinco curtas, cinco longas e três abertas medem desempenho e comportamento. A parada normal é `finish_reason=stop` com texto. Não garante correção.
- O plano original `q53` conserva [os textos e os limites da RTX](../2026-12-20-qwen4/prompts.json), com 64 no aquecimento e repetições, 128 nas curtas, longas e rotina, 512 em qualidade e 256 nas abertas. `q53-room` usa 1.024 em todos. O teste exploratório `q53-wide` usa 3.072, com 1.200 nas cinco entradas longas. O maior total reservado foi 4.067 de 4.096. Os planos adicionais só mudam os limites.
- A última coluna divide os tokens do texto final recontados depois do ensaio pelo tempo total dos 49 pedidos novos, incluindo prefill, raciocínio, respostas cortadas e pedidos sem texto. A recontagem usa `tokenizers` 0.23.3 e o arquivo do modelo sem tokens especiais. É uma estimativa de texto entregue. Repetição e texto errado também contam. Os tokens de raciocínio estimados pelo oMLX nos 49 novos de `high` foram cerca de 14.218 em 14.643 no original, 27.944 em 35.044 com 1.024 e 55.610 em 69.921 no exploratório. As duas recontagens podem divergir da soma gerada.
- As quatro configurações pareadas tiveram duas séries em processos novos, com **53/53 hashes do texto final idênticos** dentro de cada par, inclusive respostas vazias. O ensaio de 3.072 foi único e não teve controle próprio nesse limite. Um empate numérico nessa amostra pequena não estabelece equivalência.
- O corretor estrito exige a resposta no formato solicitado e sem corte. No conteúdo, revisei os 75 pares distintos de questão e hash entre as 267 reprovações estritas, reaproveitando os julgamentos anteriores quando idênticos. Uma conclusão inequívoca com explicação pode valer. Respostas contraditórias e ausência de texto valem zero. Em 3.072 aceitei a sequência certa das cinco frutas por extenso, além dos casos de horário e fila de programação com explicação. Exigir as iniciais nesse caso daria 13/36. A [revisão](revisao.json) registra o critério por hash. Reavaliar semanticamente exige as saídas privadas ou uma nova execução.
- Em 1.024, `high` ganhou probabilidade e crase em relação a `off`, mas perdeu depoimentos, SQL, fila de programação, visita e correção. Os acertos de qualidade e rotina foram 3/24 e 8/12 em `high`, 4/24 e 10/12 em `off`. Em 3.072 passaram a 6/24 e 8/12 em `high`. Os quinze pedidos sem texto incluíram duas longas, dez de qualidade, dois de rotina e uma aberta.

## Velocidade e espera

| Limite e esforço | Geração curta / longa, tok/s | Prefill curto / longo, tok/s | Primeiro fragmento curto / longo, s | Primeiro texto curto / longo, s | Com texto curta / longa | Duração mediana dos novos, s |
|---|---:|---:|---:|---:|---:|---:|
| Original off | 50,98 / 48,04 | 162,57 / 319,45 | 0,36 / 8,69 | 0,36 / 8,69 | 5 / 5 | 2,86 |
| Original high | 44,65 / 43,03 | 148,32 / 292,92 | 0,39 / 9,55 | 2,47 / sem texto | 1 / 0 | 10,64 |
| 1.024 off | 50,60 / 48,19 | 157,04 / 316,56 | 0,37 / 8,77 | 0,37 / 8,77 | 5 / 5 | 3,24 |
| 1.024 high | 50,77 / 48,47 | 158,63 / 317,03 | 0,36 / 8,75 | 4,10 / 12,33 | 5 / 3 | 20,27 |
| 3.072 ou 1.200 high | 50,40 / 48,85 | 154,17 / 316,04 | 0,37 / 8,78 | 4,05 / 12,52 | 5 / 3 | 21,55 |

Cada coluna de tempo ou velocidade acima usa a média das medianas por série. São cinco pedidos por extensão de entrada. Os tempos do lote na primeira tabela são médias das somas. A geração do oMLX inclui raciocínio. O cliente Rust mede até o primeiro fragmento de texto ou raciocínio e, separadamente, até o primeiro conteúdo final não branco. Só pedidos que mostraram texto entram nesta última mediana. Os vazios não são latências zero. Os cinco testes curtos e cinco longos em `high` original chegaram ao teto em ambas as séries.

A primeira série `high` teve 37,70 / 37,44 tok/s, a segunda 51,60 / 48,62. As leituras globais durante essas baterias foram 37,10 e 19,37 GiB. Tampouco houve controle da carga de outros aplicativos ou limpeza do cache do macOS. A diferença de geração do par original não pode ser isolada como efeito do raciocínio. No par com 1.024 as velocidades ficaram próximas. A diferença mais clara é o tempo até o texto final.

## Memória e estabilidade

| Plano e esforço | Pico AGX global em GiB | Pico RSS do processo em GiB | Páginas enviadas ao swap pelo sistema | Leitura global em GiB no teste |
|---|---:|---:|---:|---:|
| Original high A / B | 16,97 / 16,94 | 9,18 / 7,15 | 80.538 / 82.932 | 37,10 / 19,37 |
| Original off A / B | 16,95 / 16,87 | 9,06 / 8,48 | 0 / 73.236 | 19,84 / 17,34 |
| 1.024 off A / B | 16,95 / 16,87 | 7,76 / 8,12 | 83.388 / 0 | 19,82 / 20,26 |
| 1.024 high A / B | 16,92 / 16,82 | 8,61 / 8,40 | 73.755 / 84.594 | 22,56 / 22,44 |
| 3.072 ou 1.200 high | 16,82 | 8,16 | 121.340 | 29,06 |

O oMLX informou 14,55 a 14,59 GiB na carga. A GPU e a CPU compartilham memória. AGX e RSS se sobrepõem e não devem ser somados. O monitor amostra o sistema aproximadamente a cada segundo. As páginas têm 16 KiB. O swap já estava em uso e pode diminuir mesmo com novas páginas enviadas. Leituras incluem outros aplicativos e a carga sob demanda após o servidor ficar pronto.

Das 12 partidas, três atingiram pressão crítica antes de completar qualquer pedido. O monitor enviou SIGTERM e saiu com código 42 na primeira carga convencional em `high` e em duas cargas em blocos de `off`. Registrei essas tentativas em [execucoes.json](execucoes.json) e excluí-as das medianas. As nove séries completas usaram 62 blocos, atingiram no máximo pressão 2 e passaram pelas verificações de HC3 e PLE. A carga em blocos ainda pode falhar. Uma tentativa convencional não permite estimar ganho de confiabilidade.

## Como verificar

Mac mini M4, macOS 26.7.3, oMLX 0.8.7, MLX e MLX Metal 0.32.5, MLX-VLM 0.8.1, MLX-LM 0.32.3.dev8+g0d4d3d04f. O [manifesto anterior](../2026-12-20-qwen4/manifest.json) identifica os 13 arquivos do `mlx-community/Qwen4-35B-A3B-3bit-text`, revisão `4516e87f30a760cf71d80a71b3f36fbdd866242a`. Todos foram verificados antes da execução. O motor usou a PLE mapeada no SSD, quantização afim com grupos de 64, HC3 no prefill e decode, KV normal, sem MTP ou DFlash. Um cliente em loopback, temperatura zero, seed 42, sem cache compartilhado, sem downloads simultâneos. A configuração vive em pasta temporária.

O servidor e o cliente solicitaram `enable_thinking=true` e `reasoning_effort=high` no perfil alto. A [auditoria local](../../../../scripts/muse-rtx5070/mac/apple-qwen/effort.py) conferiu o prefixo, a abertura ou fechamento de pensamento no final dos IDs e a detecção do próprio oMLX nos 477 pedidos. Em `high`, a recuperação de pensamento sem fechamento como resposta foi desativada no processo de ensaio. Nenhum pedido precisou desse bloqueio. Os [contadores do motor](motores.json) cruzam com os [dados do cliente](resultados.jsonl). Os logs brutos e o conteúdo gerado ficam fora do Git.

Na raiz de uma cópia isolada, com Python 3.11 ou superior e Rust estável, o bloco abaixo reproduz o [resumo por grupo e por série](resumo.json) sem carregar modelos.

```sh
set -eu
umask 077
export PYTHONDONTWRITEBYTECODE=1
unset CARGO_TARGET_DIR
MAC="$PWD/scripts/muse-rtx5070/mac"
RUNNER="$MAC/../runner"
OUT="$PWD/docs/benchmarks/muse-qwen-m4/2026-12-20-hc3-high"
cargo test --manifest-path "$RUNNER/Cargo.toml" --locked
cargo build --manifest-path "$RUNNER/Cargo.toml" --locked --bins
python3 -m unittest discover -s "$MAC/apple-qwen" -p test_lab.py
python3 "$MAC/q53/test_q53.py"
python3 "$MAC/q53/test_high.py"
python3 "$MAC/q53/high.py"
git diff --exit-code -- "$OUT/resumo.json"
```

Para medir novamente, prepare apenas `oenv` e `qmlx` em um diretório de laboratório novo, conforme [reprodução anterior](../2026-12-20-qwen4/reproducao.md). O grupo de pesos é `mlx3`. A partir desse diretório, mantendo as variáveis do bloco anterior, execute em série. Os comandos mostram a ordem das séries válidas. Houve pausas e novas tentativas na captura original. Se o monitor interromper uma carga, verifique a pressão e use um novo sufixo na retomada.

```sh
python3 "$MAC/q53/files.py" mlx3
for spec in mxq-chunks-hc3-high:q53:a mxq-chunks-hc3:q53:a2 \
            mxq-chunks-hc3:q53:b mxq-chunks-hc3-high:q53:b \
            mxq-chunks-hc3:q53-room:a mxq-chunks-hc3-high:q53-room:a \
            mxq-chunks-hc3-high:q53-room:b mxq-chunks-hc3:q53-room:b2 \
            mxq-chunks-hc3-high:q53-wide:a
do
  caffeinate -i python3 "$MAC/replay.py" "$spec"
  sleep 25
done
oenv/bin/python "$MAC/q53/high.py" --lab "$PWD" --collect-only
```

A coleta sobrescreve os arquivos numéricos na cópia de trabalho. Antes de gerar outro resumo, ajuste `revisao.json` para cobrir exatamente cada par de ID e hash com reprovação estrita na nova captura. Preserve o [gabarito](../2026-12-20-qwen4/gabarito.json). Os testes de captura publicada usam as decisões da rodada arquivada.
