# Como comparar o Qwen4 com os dois controles do M4

Das dez entradas de velocidade da [bateria de 53 pedidos](prompts.json), **oito** têm o mesmo texto UTF-8 e o mesmo teto de 128 tokens nas duas séries de referência preservadas em [a61be88](https://github.com/MLX-Pilot/MLX-Pilot/tree/a61be88/docs/benchmarks/muse-qwen-m4). São `short-0` a `short-4` e `long-0` a `long-2`. As três repetições de 64 tokens também coincidem, sempre na mesma ordem depois do aquecimento. Elas usam uma única frase. O cálculo exclui o aquecimento e separa repetições, curtas e longas. As entradas `long-3` e `long-4` entram apenas na comparação completa da rodada nova.

## Referências medidas em 19/12

Medianas do recorte comum. Cada pedido atingiu o teto e teve zero tokens de prompt reaproveitados, conforme o contador da API. A última coluna inclui o processamento da entrada e a transmissão local.

| Controle anterior | Pedidos | Geração em tok/s | Primeiro texto em s | Total em s |
|---|---:|---:|---:|---:|
| [Q2_K, MTP Q4_0 até 3](../runs/qwen2-mtp.jsonl) | 5 curtas | 28,30 | 0,456 | 4,941 |
| Q2_K, MTP Q4_0 até 3 | 3 longas | 30,27 | 10,374 | 14,515 |
| Q2_K, MTP Q4_0 até 3 | 3 repetições | 42,68 | 0,360 | 1,836 |
| [oMLX 3 bits sem auxiliar](../runs/omlx-base.jsonl) | 5 curtas | 44,89 | 0,373 | 3,227 |
| oMLX 3 bits sem auxiliar | 3 longas | 43,32 | 9,380 | 12,297 |
| oMLX 3 bits sem auxiliar | 3 repetições | 46,04 | 0,299 | 1,690 |

O [replay de 19/12](../2026-12-19-replay/resultados.jsonl) contém dez correspondências no plano `main`. As 918 linhas são de Muse. O aquecimento usou 48 tokens e as curtas de `probe` usaram 96. O [recorte de Qwen4 daquela análise](../2026-12-19-replay/respostas.md#os-oito-pedidos-também-medidos-com-qwen4-no-mac) já utilizava os arquivos históricos acima. Contá-lo outra vez duplicaria as observações.

## Reproduzir as diferenças

Na raiz do projeto, com Python 3.11 ou superior, execute o [comparador](../../../../scripts/muse-rtx5070/mac/q53/control.py) sobre o [JSONL público](resultados.jsonl). Ele escreve somente JSON na saída padrão e aceita outro arquivo como argumento posicional.

```sh
python3 -B scripts/muse-rtx5070/mac/q53/control.py
```

- `history` contém as referências. `comparisons` confronta cada série `qwen-wide-d3-q53-*` com `qwen2-mtp` e cada `mxq-base-q53-*` ou `omlx-q53-*` com `omlx-base`. O campo `excluded` lista as demais configurações da bateria. Cada rodada conserva a própria mediana.
- `delta_pct` é 100 × (mediana nova / mediana antiga − 1). Para `decode`, `prefill` e `e2e` em tok/s, o ganho tem sinal positivo. Para `visible_ms` e `total_ms`, o ganho tem sinal negativo. O cálculo requer observações completas da métrica, saídas no teto e cache declarado zero em todo o grupo. Os valores absolutos e a cobertura permanecem disponíveis quando falta uma dessas condições.
- `cache_unknown` conta pedidos sem informação e `cache_tokens` soma apenas valores declarados. Esses contadores não medem páginas de pesos em RAM nem o cache de arquivos do macOS. `prompt_tokens_equal` conta pares com igual número de tokens na entrada. `visible_hash_equal` exige o mesmo texto visível byte a byte, incluindo espaços. Uma divergência por hash não permite concluir que a resposta piorou.

## Limites da comparação

Os [manifestos históricos](../manifest.json) e [atuais](manifest.json) concordam nas revisões e nos tamanhos e hashes dos quatro arquivos do Q2_K com a cabeça MTP e dos 13 arquivos do MLX de 3 bits. Coincidem também llama.cpp b13519 e oMLX 0.8.7. O comparador verifica esses metadados e recalcula o SHA-256 dos prompts, das mensagens históricas e do plano anterior. O hash do prompt não inclui o template renderizado.

O [cliente antigo](../../../../crates/engine-builder/examples/portable_http.rs) marcava `ttft_s` no primeiro texto visível e rejeitava respostas com raciocínio. O [novo](../../../../scripts/muse-rtx5070/runner/README.md) distingue o primeiro fragmento de geração do primeiro texto visível. A comparação usa `visible_ms`. Ambos solicitam temperatura zero e raciocínio desligado nesses controles. O novo também envia a seed 42 e explicita o esforço no llama.cpp. Houve [downloads concorrentes no controle oMLX anterior](../comparacoes.md#qwen4-no-omlx-com-e-sem-dflash2). As diferenças entre dias são descritivas e não isolam efeitos de uma otimização. A frequência de amostragem do RSS mudou, por isso não se calcula variação de pico entre campanhas.

**Nenhuma das oito questões antigas tem o mesmo prompt das 36 questões pontuadas agora.** O [corretor anterior](../../../../crates/engine-builder/src/bench.rs) aceitava ponto final e marcadores de fim de texto nas questões de até 32 tokens. O Q2_K com MTP acertou 7/8 e o oMLX acertou 4/8. As três listas adicionais do oMLX tinham outro critério. O [corretor atual](../../../../scripts/muse-rtx5070/runner/src/q53.rs) separa qualidade e rotina, exige término normal para o formato estrito e rejeita chaves JSON duplicadas. A revisão de conteúdo é independente. Os acertos antigos não entram no cálculo de diferenças.
