# Qwen4 no Mac mini M4 de 24 GB

[English](m4-paired-benchmarks.md) · Português (Brasil)

## Conferência local sem inferência

Execute da raiz do repositório. O histórico lê apenas os dados públicos. O plano compara o SHA-256 do [roteiro original](../../scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md) e os dois blocos JSON com as entradas do cliente Rust. Nenhuma dessas operações baixa pesos, grava o histórico ou inicia um servidor.

```sh
Q53="$PWD/scripts/muse-rtx5070/mac/q53"
RUNNER="$PWD/scripts/muse-rtx5070/runner"
python3 -B "$Q53/test_paired.py"
python3 -B "$Q53/paired.py" history
python3 -B "$Q53/paired.py" plan hc3 m4
python3 -B "$Q53/paired.py" plan hc3-high m4
python3 -B "$Q53/paired.py" plan hc3-effort m4
python3 -B "$Q53/paired.py" plan bit4 m4
python3 -B "$Q53/paired.py" plan strata m4
cargo build --offline --locked --manifest-path "$RUNNER/Cargo.toml" --bins
"$RUNNER/target/debug/compare-muse" --validate-replay \
  docs/benchmarks/muse-qwen-m4/2026-12-20-hc3-high/resultados.jsonl
```

Em [20/12/2026](../benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md), 9 das 12 tentativas HC3 terminaram, com 477 linhas incluindo aquecimentos. Três chegaram a pressão crítica. Restringindo aos limites originais do q53, terminaram 4 de 6. As duas séries completas sem raciocínio tiveram 14/36 em conteúdo, 8/36 em formato e 0/52 vazias. Em `high` foram 9/36, 5/36 e 34/52. Faltam um braço automático pareado, a identificação por campanha e a validade do JSON bruto. O relatório marca o histórico como não verificado para promoção. As variantes `room` e `wide` permanecem fora da decisão.

## Nova campanha no Mac

Use o [laboratório isolado](../benchmarks/muse-qwen-m4/2026-12-20-qwen4/reproducao.md) já preparado em `$LAB`, fora do Git, com o ambiente `oenv` e os pesos completos do par escolhido. O tokenizador vem da própria pasta de pesos, `qmlx`, `qmlx4` ou do pacote Strata. O exemplo executa inferência. Use etiquetas novas. Faça uma campanha por vez, sem downloads simultâneos. Interrompa em caso de alerta crítico. O orquestrador para na primeira falha. Preserve a pasta e execute a avaliação mesmo nesse caso.

```sh
cd "$LAB"
umask 077
oenv/bin/python -B "$Q53/paired.py" stamp hc3 m4 . > m4-stamp.json &&
caffeinate -i python3 -B "$Q53/../replay.py" \
  mxq-chunks-hc3:q53:m41 mxq-auto-hc3:q53:m42 \
  mxq-auto-hc3:q53:m43 mxq-chunks-hc3:q53:m44
oenv/bin/python -B "$Q53/paired.py" evaluate hc3 m4 . m4-stamp.json > m4-result.json
```

Em cada campanha use as quatro entradas `spec` de `plan` em ordem. Troque o nome e a etiqueta em todos os comandos. São processos novos em duas rodadas AB e BA. Cada comparação mantém os mesmos pesos, uma sequência, temperatura zero, contexto de 4.096 e MTP desligado.

| Plano | A | B | Controle |
|---|---|---|---|
| `hc3` | blocos de 256 MiB | memória automática | MLX 3 bits e HC3 sem raciocínio |
| `hc3-high` | blocos de 256 MiB | memória automática | MLX 3 bits e HC3 com raciocínio alto |
| `hc3-effort` | raciocínio desligado | raciocínio alto | MLX 3 bits, HC3, blocos de 256 MiB e todos os especialistas residentes |
| `bit4` | perfil histórico de 75%, 192 de 256 especialistas | memória automática | MLX 4 bits nativo sem raciocínio, KV original |
| `strata` | 64 unidades iniciais | `guarded` | GSQ Q3_K, margem de 10 GB, prefill 1.024 e PLE direta |

O par de raciocínio confere a diferença prevista de um token no template contra os 53 comprimentos registrados. O HC3 exige os kernels de geração e prefill de 3 bits. Em 4 bits o controle histórico usa carregamento convencional. A comparação mede o conjunto de mudanças de carga e residência. Em B o relatório distingue o tamanho de bloco planejado do efetivo após revalidação. O Strata ainda pode propor tokens por sufixo. Os controles auxiliares, como Q2_K com MTP, XXS e GSQ com MTP, ficam em campanhas independentes.

O manifesto confere hardware, sistema, binários, revisão, hashes dos arquivos e template antes e depois. No Strata o hash de renderização cobre executável, código de serviço e tokenizador. Para validar somente o pacote GSQ local, sem pesos MLX nem inferência, execute o comando abaixo a partir da raiz do laboratório.

```sh
oenv/bin/python -B "$Q53/paired.py" strata-tokenizer .
```

O pacote GGUF tem formato próprio. O avaliador recompõe o BPE com a expressão regular do pacote e confere os SHA-256 dos 248.044 tokens comuns e dos 247.587 pares de fusão após restaurar a serialização do manifesto. Verifica também os 33 tokens especiais e os 53 comprimentos observados no Strata com 23 tokens de template. Isso valida a recontagem local nesta bateria. Não estabelece equivalência para todo texto possível.

As leituras de verificação podem aquecer o cache de arquivos. A primeira requisição mede o processo recém-iniciado. O cache do macOS permanece ativo. O cliente mede TTFT e primeiro texto final separadamente. O avaliador separa o aquecimento das 3 repetições e das 49 entradas novas, soma o tempo dos 52 pedidos e reconta apenas texto final visível com `tokenizers` 0.23.3. Tokens entregues podem incluir erros ou cortes.

A avaliação nova lê as respostas localmente para verificar hashes, recontar tokens e analisar JSON bruto nos sete itens de objeto ou array, rejeitando chaves duplicadas e valores não finitos. O critério de formato original permite alguns invólucros Markdown. A revisão de conteúdo reaproveita apenas decisões com mesmo ID e SHA-256. Havendo `pending`, revise localmente a conclusão explícita e inequívoca e repita `evaluate` com `--review revisao-local.json`, um array com `id`, `answer_hash`, `content` booleano e `reason` para cada pendência. Não exporte texto, logs ou arquivos privados.

## Leitura da decisão

`attempts` conserva os quatro lugares previstos em ABBA, dois por braço. `recorded` inclui diretórios de tentativas incompletas e adiadas. `planned_including_warmup` inclui os 53 pedidos de cada lugar, `planned_measured` inclui os 52 sem aquecimento e `measured` conta os pedidos sem aquecimento das séries completas. Esses totais não indicam que o servidor tenha iniciado. Um adiamento do planejador permanece no denominador, com o motivo quando verificável. A saída 1 de `evaluate` indica um bloqueio e exige leitura do relatório.

A conferência portátil aceita `compare-muse --validate-replay ARQUIVO.jsonl --context 4096`. Com essa opção, cada linha precisa informar a entrada renderizada. O teste soma a entrada integral ao limite de saída, inclusive raciocínio, sem descontar acertos de cache.


A saída preserva o perfil manual ou calibrado. Falhas, adiamentos e partidas ausentes permanecem no quadro de quatro posições. Dados inconsistentes, lacunas de telemetria ou revisão incompleta impedem uma recomendação. O resultado separa os vencedores por conteúdo, formato e tempo das entradas novas. Para conteúdo, o desempate usa duração e depois pico de RSS. Empates completos favorecem A.

A pressão crítica, três amostras consecutivas em nível 2 ou crescimento do pico de swap de pelo menos 512 MiB em qualquer execução vetam a recomendação, inclusive se os dois braços degradarem. A triagem conservadora exige que B vença em conteúdo ou no desempate, sem perder itens em conteúdo, formato, JSON, visibilidade ou parada normal em nenhum par. Cada par precisa manter pelo menos 97% das taxas de geração, prefill e texto entregue, com até 10% de aumento nos tempos. Também não admite aumento de RSS, AGX global, pressão máxima, proporção de avisos ou swap. São critérios locais de triagem, sensíveis à atividade do sistema. Duas rodadas não estabelecem significância. `eligible-for-review` vale só para a configuração medida e nunca altera o Engine Builder. Bloqueios retornam código 1. Evidência inválida também encerra com erro.
