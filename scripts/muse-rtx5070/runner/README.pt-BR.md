# Cliente Rust da comparação Muse e Qwen4 na RTX 5070 e no M4

[English](README.md) · Português (Brasil)

O programa envia requisições em série a um servidor local já iniciado. Não baixa pesos, não inicia o servidor nem altera o perfil do Pilot. O workspace independente reutiliza os prompts e o SHA-256 de `mlx-engine-builder`. O cliente não requer CUDA nem Node.js. Mantenha `MLX_ENGINE_KIT` sem definir ao compilar fora do ambiente de distribuição do Pilot.

Para avaliar o Qwen4 no Mac mini M4 de 24 GiB, veja a [proteção adaptativa do oMLX](../../../docs/omlx-adaptive-memory.pt-BR.md). O guia inclui simulação sem pesos, sondagem local e comparação com as séries HC3.

## Reproduzir os casos

Execute na raiz do repositório com Rust estável. Os testes rodam sem servidor e comparam os IDs, a ordem, o texto e os limites de **todos** os pedidos de `main` e `probe` com [suite.json](../mac/suite.json). Também conferem os 91 pares de hash e limite dos sete JSONL do Windows.

```sh
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
```

Para testar o Muse, carregue o modelo com o alias `muse` em um servidor compatível com llama.cpp. Configure contexto 4096 e uma sequência. O exemplo usa a porta local 18087 e raciocínio `low`.

```sh
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low probe muse-probe.jsonl
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low main muse-main.jsonl
```

O primeiro registro de cada série é `warmup-0`. Exclua-o das medianas. O plano `probe` tem três pedidos medidos. O `main` tem 24, incluindo três listas de **dez produtos** e nove questões com correção estrita. O plano separado `json60` solicita três listas de 60 produtos. O plano `visible` repete as cinco entradas longas com limite de 512 tokens. O suplemento `visible-short` repete as cinco curtas com o mesmo limite de 512 quando o raciocínio esgota alguma saída curta. As baterias têm limites diferentes. Confira sempre `prompt_hash`, `limit`, template, raciocínio e cache antes de comparar.

## Seleção original de pesos do Qwen4

O plano `q53` incorpora os [53 pedidos](../mac/q53/prompts.json) e o [gabarito separado](../mac/q53/gabarito.json) do [roteiro de dezembro](https://github.com/MLX-Pilot/MLX-Pilot/blob/562b5541abce1064e287e8ee189ae8c129bf4782/scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md). Os testes verificam os dois hashes com finais de linha LF e sem espaços externos ao array, além da ordem, dos IDs, dos limites e dos acertos estritos. Use `category-key` como ID. O conteúdo enviado ao servidor é exclusivamente a string `prompt` como única mensagem de usuário.

1. Descarte o aquecimento de 64 tokens e contabilize à parte as três repetições com o mesmo teto.
2. Compare as cinco curtas e cinco longas de 128 tokens por grupo.
3. Some em `score` as 24 questões `quality` de 512 tokens e as 12 de `routine` de 128. As três respostas abertas de 256 tokens ficam fora da pontuação. O denominador é 36.
4. Para revisar conteúdo, mantenha o arquivo bruto privado, examine o resultado final inequívoco de cada resposta e registre a revisão à parte. O cliente calcula somente o formato estrito. A opção `--redact` elimina o texto necessário à revisão.

A correção estrita requer término `stop`. Em rotina, aceita apenas a letra correta, com variação de caixa, ponto final opcional e negrito. Em qualidade, remove um invólucro Markdown, normaliza caixa e Unicode NFC, compacta espaços e tolera espaços junto de separadores. Preserva distinções como `por que` e `porque`. A comparação JSON normaliza caixa, Unicode e espaços dos textos, ignora a ordem dos campos, rejeita chaves repetidas inclusive após normalização e mantém a ordem das listas e os tipos inteiros. Explicações extras reprovam o formato.

```sh
runner=scripts/muse-rtx5070/runner/target/debug/compare-muse
"$runner" 18087 qwen-llama q53 qwen-metal-a.jsonl --tokenize-visible
"$runner" 18088 qwen-omlx q53 qwen-mlx-a.jsonl
"$runner" 18089 qwen-local q53 qwen-strata-a.jsonl --model qwen4-35b-a3b-gsq-rco-q3_k_xxs
```

### Ensaio separado com raciocínio alto no oMLX

O modo `qwen-omlx-high` solicita `enable_thinking=true` e `reasoning_effort="high"` em `chat_template_kwargs`. Use `q53` para conservar os tetos originais. O plano experimental `q53-room` mantém a ordem, os textos, os IDs e o corretor e eleva a saída máxima para 1.024 tokens nos 53 pedidos, incluindo aquecimento, repetições e entradas longas. O plano adicional `q53-wide` usa 3.072, exceto nas cinco entradas longas, que recebem 1.200. O raciocínio e a resposta compartilham o limite. Confira se `prompt_tokens + limit` cabe no contexto de 4.096. Registre as séries em arquivos distintos e preserve o nome do plano ao validar o replay.

```sh
"$runner" 18088 qwen-omlx-high q53 qwen-high-original.jsonl
"$runner" 18088 qwen-omlx-high q53-room qwen-high-ampliado.jsonl
```

## Modos e cache

O comando padrão continua sendo `compare-muse PORTA MODO PLANO ARQUIVO.jsonl [--model ID] [--redact] [--tokenize-visible] [--until-stop]`. O cliente envia uma conversa nova por pedido a `/v1/chat/completions` em `127.0.0.1`, sem proxy nem redirecionamento, com temperatura zero. A saída precisa ter um nome inédito. Uma interrupção deixa a série parcial no disco.

| Modo | Modelo no servidor | Pedido enviado |
| --- | --- | --- |
| `low` | `muse` | `reasoning_effort=low`, seed 42, `cache_prompt=false`. Outros esforços do Muse podem ser passados diretamente como modo. |
| `muse-omlx-low` | `Muse-Glimmer-1.5-30B` | oMLX, seed 42, cache desligado e esforço baixo solicitado no template |
| `qwen-llama`, `qwen-llama-low` | `qwen` | llama.cpp, seed 42, `cache_prompt=false`, raciocínio desligado ou `low` |
| `qwen-omlx`, `qwen-omlx-low`, `qwen-omlx-high` | `Qwen4-35B-A3B-3bit-text` | oMLX, seed 42, cabeçalho `X-oMLX-Cache: off`, raciocínio desligado, `low` ou `high` |
| `qwen`, `qwen-low`, `qwen-high`, `qwen-xhigh` | `qwen4-35b-a3b-gsq-rco-q3_k` | Strata no Windows, raciocínio desligado, `low`, `high` ou `xhigh`, seed e cache do servidor |
| `qwen-local`, `qwen-local-low` | `qwen4-35b-a3b-gsq-rco-q3_k` | Strata Control isolado em loopback, mesmo pedido sem autenticação |

Para escolher outro ID já servido localmente no mesmo modo Qwen, acrescente `--model ID`. Exemplo com um alias local, `--model qwen4-35b-a3b-gsq-rco-q3_k_xxs`. Use o nome exato anunciado pelo servidor. O ID admite até 128 caracteres ASCII, começa por letra ou dígito e aceita também ponto, hífen e sublinhado. O cliente registra esse valor em `model` e o verificador rejeita trocas durante uma série. Alterar o ID não converte pesos nem inicia servidores.

Apenas `qwen`, `qwen-low`, `qwen-high` e `qwen-xhigh` consultam e enviam a chave de ambiente `STRATA_API_KEY`. Use-os exclusivamente em uma porta Strata de confiança. As variantes `qwen-local` e `qwen-local-low` não consultam a variável nem enviam credenciais. Os modos Strata solicitam o esforço no nível superior e, quando desligado, também enviam `enable_thinking=false` em `chat_template_kwargs`. Os modos Qwen para oMLX e llama.cpp passam `enable_thinking` e `reasoning_effort` em `chat_template_kwargs`. No llama.cpp também enviam o esforço no nível superior. Confira no servidor o template, o raciocínio e o cache efetivamente aplicados. Registre divergências, inclusive `cache_n` positivo.

O [laboratório WSP](../../qwen4-wsp/README.pt-BR.md) usa `@caminho.json` como plano na linha de comando. O arquivo contém uma lista não vazia de triplas `[id, prompt, limite]` com IDs únicos e limites de 1 a 4.096. O cliente não insere aquecimento nem recebe o gabarito. A correção externa confere o hash do prompt e o limite. O validador de replay só aceita planos internos.

Nos quatro modos autenticados do Strata, `--until-stop` envia `max_tokens=-1` e `reasoning_budget_tokens=0`, sem tempo máximo no cliente. Combine com `-UntilStop` em `qwen/session.ps1` para desativar a reserva de resposta no servidor. O JSONL registra `limit=-1`. Se a janela esgotar, o [comparador de níveis](../../qwen4-wsp/README.pt-BR.md#comparar-os-níveis-do-qwen4-original) repete só os pedidos afetados com contexto maior. As variantes de `q53` exigem os limites de cada plano e rejeitam essa opção.

Os exemplos abaixo pressupõem que o servidor correspondente já esteja na porta indicada. Execute uma variante de cada vez.

```sh
runner=scripts/muse-rtx5070/runner/target/debug/compare-muse
"$runner" 18087 low probe m4-muse.jsonl --redact --tokenize-visible
"$runner" 18087 qwen-llama main m4-qwen.jsonl --redact --tokenize-visible
"$runner" 18088 qwen-omlx main m4-omlx.jsonl --redact
```

## Métricas e privacidade

O servidor precisa enviar eventos SSE em linhas `data:`, `finish_reason` igual a `stop` ou `length`, `usage.completion_tokens` positivo e o delimitador `[DONE]`. Métricas opcionais ausentes ficam em `null`. O campo `effort` guarda o modo da linha de comando.

- `ttft` mede até o primeiro trecho, inclusive raciocínio. `visible_ms` mede até o primeiro texto de resposta com algum caractere além de espaços. Uma geração que só raciocina fica sem tempo visível. Os três tempos, incluindo `total_ms`, são em milissegundos.
- `tokens` contabiliza a geração reportada pelo servidor e `e2e` divide esse valor pela duração total em segundos. `prefill` e `decode` são taxas nativas em tokens/s. `prompt_tokens`, `cache_n`, `draft_n` e `draft_n_accepted` são contadores do servidor.
- `reasoning_tokens` e `visible_tokens` dependem de contadores explícitos em `completion_tokens_details`. No llama.cpp, `--tokenize-visible` envia o texto de resposta a `/tokenize`, sem adicionar nem interpretar tokens especiais, depois de fechar o cronômetro. `retokenized_visible_tokens` mede essa nova codificação, que pode diferir da sequência de IDs gerada.
- `reason_chars` e `answer_chars` contam caracteres Unicode. `answer_hash` usa SHA-256 dos bytes UTF-8 da resposta visível sem retirar espaços. A correção `score` exige término `stop` para aprovar, e fica em `null` nos casos sem gabarito.
- Por padrão, o arquivo contém a resposta visível em `answer` e os campos numéricos de `usage` e `timings`. Mantenha-o privado. O cliente descarta o texto de `reasoning` e `reasoning_content`. Verifique se o servidor separa esses campos de `content`. Para publicar, use `--redact` ou remova `answer`, `usage` e `timings` após a revisão local.

## Validar o replay público

Adicione `run` e `plan` a cada linha de `--redact`, preservando a precisão dos números. Use um rótulo público diferente para cada execução, com 1 a 128 caracteres ASCII entre letras, dígitos, `_`, `-`, `.` e `+`. O valor de `plan` é o argumento do cliente, por exemplo `probe`, `main` ou `visible`. Mantenha o aquecimento e a ordem dentro de cada série. Guarde históricos, amostras do monitor e execuções parciais em arquivos separados.

```sh
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- --validate-replay resultados.jsonl
```

A validação é local e exige as chaves previstas, inclusive as de valor nulo. Rejeita campos extras ou repetidos, séries incompletas, troca de modo durante a série, divergências de ID, hash do prompt, limite, contadores, tempos, taxa de ponta a ponta e inconsistências de correção. Sem a resposta original, só é possível conferir o formato do hash da resposta e a coerência do acerto com o tipo de caso e o término.

## Monitor do macOS

Passe exclusivamente o PID do processo de teste que pode ser interrompido. Inicie o monitor logo após lançar o processo e acompanhe seu código de saída em paralelo ao cliente.

```sh
scripts/muse-rtx5070/runner/target/debug/watch-mac "$pid" memoria.jsonl
```

O monitor registra uma linha imediatamente e outra a cada segundo, com `unix_ms`, PID, RSS em KiB e CPU em porcentagem do processo. As demais métricas são globais. Incluem nível de pressão, swap em MiB, páginas livres, inativas, fixadas e ocupadas pelo compressor, tamanho da página em bytes e contadores cumulativos de entrada e saída do swap. Pelo `AGXAccelerator` do `ioreg`, coleta `gpu_pct` e `gpu_used_bytes` quando disponíveis. Não some o RSS ao uso global de memória da GPU. O pico amostrado pode perder oscilações mais curtas que um segundo.

Ao detectar pressão crítica (`pressure >= 4`), o monitor reconfere a hora de início do processo, tenta enviar `SIGTERM`, registra `critical` e `sigterm_sent` e sai com código **42**. Confira se a carga encerrou. O fim normal do PID retorna 0. Erros de leitura da pressão ou de gravação também exigem intervenção do processo que controla a rodada.
