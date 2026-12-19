# Cliente Rust da comparação Muse e Qwen4 na RTX 5070

O programa envia requisições em série a um servidor local já iniciado. Não baixa pesos, não inicia o servidor nem altera o perfil do Pilot. O workspace independente reutiliza os prompts e o SHA-256 de `mlx-engine-builder`. O cliente não requer CUDA nem Node.js. Mantenha `MLX_ENGINE_KIT` sem definir ao compilar fora do ambiente de distribuição do Pilot.

## Reproduzir os casos

Execute na raiz do repositório com Rust estável. Os testes rodam sem servidor e comparam os IDs, a ordem, o texto e os limites de **todos** os pedidos de `main` e `probe` com [suite.json](../mac/suite.json).

```sh
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
```

Para testar o Muse, carregue o modelo com o alias `muse` em um servidor compatível com llama.cpp. Configure contexto 4096 e uma sequência. O exemplo usa a porta local 18087 e raciocínio `low`.

```sh
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low probe muse-probe.jsonl
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low main muse-main.jsonl
```

O primeiro registro de cada série é `warmup-0`. Exclua-o das medianas. O plano `probe` tem três pedidos medidos. O `main` tem 24, incluindo três listas de **dez produtos** e nove questões com correção estrita. O plano separado `json60` solicita três listas de 60 produtos. O plano `visible` repete as cinco entradas longas com limite de 512 tokens. As baterias têm limites diferentes. Confira sempre `prompt_hash`, `limit`, template, raciocínio e cache antes de comparar.

## Contrato e limites

- Os quatro argumentos são porta, modo, plano e caminho de saída inédito. O cliente usa apenas `http://127.0.0.1` e `/v1/chat/completions`, sem proxy ou redirecionamento. A temperatura é zero.
- O modo `qwen` pede raciocínio desligado e `qwen-low` pede `low`. Ambos usam o ID fixo `qwen4-35b-a3b-gsq-rco-q3_k` da configuração Strata do Windows e enviam a chave de ambiente `STRATA_API_KEY`. Só use esses modos em uma porta Strata de confiança. Qualquer outro modo é repassado ao Muse como `reasoning_effort`, com seed 42 e `cache_prompt=false`.
- O endpoint precisa enviar eventos SSE com JSON em linhas `data:`, `finish_reason`, `usage.completion_tokens` positivo e o delimitador `[DONE]`. Tempos de prefill e decode só aparecem quando o servidor expõe as respectivas taxas. `ttft` inclui raciocínio e `visible_ms` marca a primeira resposta visível. O JSONL inclui respostas geradas. Confira o conteúdo antes de publicar.
- A execução interrompida deixa uma série parcial. Repita em outro arquivo. Para MLX-LM, oMLX e outros IDs no Mac, use um adaptador separado que preserve a suíte e a correção e documente qualquer opção que o backend ignore. A validação local do cliente foi no Windows.
