# Cache inicial do Strata no Apple Silicon

[English](strata-metal-cache.md) · Português (Brasil)

## Diagnóstico de 20/12

A [PR #84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) executou o Control diretamente. Na [sonda do Q3_K sem MTP](https://github.com/MLX-Pilot/MLX-Pilot/blob/2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869/docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4/strata.md), o engine Metal 0.1.81 anunciou 1.500 posições. O [planejamento](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10710-L10724) aplicou o teto. O [empacotamento por perfil](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10984-L11018) reutilizou todos os bytes livres no modo automático. Os 40 × 256 especialistas couberam nesse segundo orçamento.

| Pedido histórico | Cache efetivo | Arena posterior | Até API pronta | Curtas | Pico de swap acima do início |
|---|---|---|---|---|---|
| auto | 10.240 posições, 11,77 GiB | 11,31 GB | 67,029 s | 22,85 tok/s | 5.278,56 MiB |
| 64 | 94 posições, 0,11 GiB | 9,95 GB | 8,510 s | 22,50 tok/s | 0 MiB |

O preenchimento inicial levou 32,4 s no automático. O aquecimento interno também variou, de 17,763 para 3,548 s, e a ocupação inicial de swap era diferente. Há uma partida por perfil. Os hashes das três respostas medidas coincidiram. Esses tempos pertencem ao motor original.

## Decisão do MLX-Pilot

O [planejador Rust](../crates/engine-builder/src/strata_metal.rs) atende o daemon e a sonda opcional da PR. Atua em macOS arm64 com memória unificada, backend Metal e arquitetura `qwen4exp_q4_lite`, com perfil ranqueado e uma única opção `--expert-cache auto`. O [daemon](../crates/daemon/src/strata_runtime.rs) decide o drafting primeiro, recalcula em cada tentativa e altera apenas a cópia temporária enviada ao servidor. Mantém o feed, os hashes e os executáveis oficiais do Strata v0.2.32.

- Valores numéricos, inclusive o 64 original de alguns perfis `.strata`, prevalecem. O valor manual 0 também é preservado. Com perfil ranqueado, o motor interpreta 0 como automático. Para fixar um orçamento use um inteiro positivo.
- O planejador deixa intactos `user_args` personalizados, edição divergente de `args_written`, `memory_guard=false`, opções ambíguas de cache, ajustes de arena e reservas manuais. Os 512 MiB gerados pelo Control para GGUF entram no cálculo. A recuperação de falha de pinagem em CUDA/Windows continua separada.
- O índice v3 `pack/native_experts.txt` do tronco único fornece os bytes por especialista em cada camada. O leitor limita o índice a 64 KiB, verifica offsets cumulativos, total, 40 camadas e 256 especialistas por camada. Os pesos entram apenas pelo tamanho de arquivo. A verificação de integridade normal do Control continua valendo. Uma falha no índice ou na sonda de um perfil elegível interrompe a partida com erro.
- O [motor libera cópias antes de criar a arena](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2040-L2075). O cache inicial e a arena são fases distintas. A estimativa usa a RAM física, a [disponibilidade estimada via Mach](../crates/hardware-fit/src/memory.rs) e o `recommendedMaxWorkingSetSize` real da GPU como limites da mesma memória. Aplica o menor teto entre o Metal, a RAM com margem do sistema e o disponível menos 2.560 MiB. A margem segue a base do [planejador da arena](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L80-L123), com pelo menos 7 GB, 15% da RAM ou 40% a partir de 64 GB.
- A projeção desconta a parte densa do tronco, 512 + 256 MiB de reservas, 512 MiB para MTP e 1 GiB para visão quando ativos. Para a janela, estima 2 GiB adicionais de buffers, KV int8 de 10.240 bytes por token de contexto e cerca de 1 MiB por token de prefill. Mantém 1 GB de margem no limite da GPU. A PLE em `direct` custa 0,5 GB na projeção. Em `mmap` ou `ram` conta o maior entre o arquivo e 192 × 160.003.584 bytes. Em `ram`, exige ainda que o arquivo caiba na partida. A política preserva o modo escolhido.
- A [regra de residência](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L37-L51) compara o tronco mais 12 GiB ao teto residente. Em streaming, o cálculo limita o espaço de especialistas pela arena estimada. A arena real continua sob o motor, que mede de novo a memória e pode ajustar o preenchimento. O daemon desconhece o futuro conjunto residente e o piso de cache de arquivos usado pelo motor em Macs grandes.
- Em Macs abaixo de 64 GB, o [motor dimensiona a arena de streaming sem consultar a RAM disponível naquele momento](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L113-L125). Se a disponibilidade para a janela for menor que o teto de residência, o daemon eleva a margem do sistema via `STRATA_METAL_KEEP_FREE_GB` na cópia de lançamento. Usa a RAM física menos a disponível para a janela, arredondada para cima em GB decimais. Valores explícitos de cache ou de margem continuam sob controle do usuário.
- Em máquinas de até 24 GiB, a janela automática de streaming em qualquer contexto desconta 2 GB decimais da disponibilidade Mach antes de calcular a reserva. O [motor pode comprometer páginas antes de consultar o piso de crescimento](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L144-L155). Antecipamos a parcela de 2 GB desse piso. A PLE já entra na conta. A margem de 2.560 MiB do cache inicial é independente. O [ensaio de 30/12](integration/strata-m4-retomada.pt-BR.md) motivou a mudança. No M4 de 24 GiB, com o Q3_K e PLE direta, o arredondamento da reserva eleva o limiar da janela mínima em 4K de 9.769.803.776 para 11.769.803.776 bytes disponíveis. Uma amostra histórica de 11.601.870.848 bytes que admitia a partida agora resulta em adiamento. A margem precisa de confirmação física em 4K e 8K.
- A arena observada pode superar a estimativa. Com a matriz de prompt ligada, a [janela exige pelo menos 576 posições por classe](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2107-L2117) e o [alocador aplica esse piso por classe](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L445-L460). No Q3_K observado, as quatro classes exigiram pelo menos 2.304 posições, cerca de 3,01 GB. A checagem `over_budget` diz respeito apenas ao cache inicial. Agora o plano lê as classes, inclui o piso na projeção e adia a partida automática se a janela mínima não couber. Para o Q3_K do ensaio com PLE direta, prefill 1.024, contexto 4.096 e KV estimado em 40 MiB, o piso é de 3.010.461.696 bytes e a janela mínima estimada é de 8.924.062.272 bytes. O teto desconta a reserva já arredondada em GB decimais. O teste da janela mínima usa até 1.024 tokens do prefill. Esse teste pode subestimar buffers de um prefill maior e a carga dinâmica posterior.
- Como heurística inicial, destina metade da fração roteada (8 de 256) do espaço projetado, até o tráfego lógico de um token. Divide pelo maior bloco alinhado a 256 bytes e arredonda para baixo. O piso equivale a uma camada de oito especialistas, sujeito a caber na partida. O teto adicional é de 1.500 unidades. Se nem o piso couber na partida, retorna erro. Os coeficientes precisam de calibração física.

Com 24 GiB físicos, 17,3 GiB disponíveis, limite Metal de 19,1 GB, contexto 4.096, prefill 1.024, PLE direta e sem MTP, os testes simulam **68 unidades no Q3_K** (121.438.208 bytes) e **91 no XXS** (123.002.880 bytes). Um pedido numérico compra `N × maior bloco alinhado`. O motor pode encaixar mais de N especialistas menores. O Control gera prefill 4.096 no daemon, enquanto o roteiro da PR usa 1.024. Mantenha esse parâmetro constante em cada comparação.

## Observação e reação

A [telemetria do daemon](../crates/daemon/src/strata_runtime/metal.rs) só começa em partidas elegíveis, com pressão normal confirmada. O servidor possui a assinatura do monitor. Ao sair, o monitor deixa de coletar. A cada segundo registra pressão do sistema, maior nível observado, avisos consecutivos, swap inicial, atual, pico e crescimento. Outras aplicações afetam esses números. A observação do motor usa apenas o trecho da partida mais recente com o cache solicitado. O log informa o cache inicial em GiB, o plano e a alocação da arena em GB decimais, além da memória residente e seu limite. A alocação de KV real continua `unverified`.

Durante `starting`, o daemon interrompe a partida automática se observar pressão 2 ou 4, perder a confirmação de pressão normal ou medir crescimento de swap de pelo menos 512 MiB. Ele verifica novamente antes de publicar o perfil. A recusa de memória encerra o processo de QA ou do aplicativo que o daemon acabou de iniciar, sem repetir a partida. A mensagem em `failed` preserva contexto, última etapa observada, pico de pressão e tempo decorrido. `last_observed` identifica a última evidência do log, sem atribuir a causa da falha. Um cancelamento externo usa o fluxo normal de parada.

Depois de `ready`, o estado `sampled` indica cobertura dos dados observáveis. A ausência de evidência suficiente produz `unverified`. O daemon sinaliza `degraded` para excesso confirmado de cache, arena ou memória residente, três avisos sucessivos ou crescimento de swap de pelo menos 512 MiB. Pressão 4 sinaliza `critical`. O alerta permanece no status daquela execução. Não encerra o servidor nem altera o perfil. Uma nova partida elegível exige novo cálculo e pressão normal. O motor ainda controla o piso, a arena e o KV.

Veja a [validação desta integração](integration/m4-engine-memory-handoff.pt-BR.md) e os [pares ABBA](integration/m4-paired-benchmarks.pt-BR.md).

## Testes sem inferência

Execute na raiz do MLX-Pilot. O teste ignorado por padrão de identidade do hardware pode ser incluído em um Mac com Metal.

```sh
cargo fmt --all -- --check
cargo clippy --locked -p mlx-engine-builder -p mlx-ollama-daemon --all-targets -- -D warnings
cargo test --locked -p mlx-engine-builder -p mlx-ollama-daemon
cargo test --locked -p mlx-ollama-daemon local_hardware_fingerprint -- --ignored
cargo build --locked -p mlx-ollama-daemon
node --test scripts/tests/strata-daemon.test.mjs scripts/strata-*.test.mjs
```

## Validação pelo daemon no M4

Na primeira janela de terminal, aponte `APP_MODELS_DIR` para o catálogo com a primeira parte e a PLE lado a lado. Use um diretório de configurações isolado e uma porta livre. O primeiro uso pode baixar o Control e o motor e preparar o tronco.

```sh
export APP_MODELS_DIR="/caminho/do/catalogo"
export APP_SETTINGS_PATH="$(mktemp -d)/settings.json"
APP_BIND_ADDR=127.0.0.1:11436 target/debug/mlx-ollama-daemon
```

Na segunda janela, com o Strata parado, rode a partir da mesma árvore. Use o nome relativo ao catálogo. O script pede modo sem MTP e encerra o servidor ao terminar.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11436 \
  --model Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf \
  --context 4096 --drafting off --repeats 5 --max-tokens 96 > m4-guard.json
python3 - <<'PY'
import json
start = json.load(open("m4-guard.json"))["results"][0]["strata_start"]
p = start["launch_profile"]
print(start["profile_prepare_duration_ms"], start["model_load_duration_ms"])
print(p["metal_expert_cache"], p.get("metal_observed"))
observed = p.get("metal_observed") or {}
assert observed.get("state") == "sampled", "conferir pressão, swap e cobertura"
assert observed.get("over_budget") is False
assert observed.get("arena_over_plan") is False
assert observed.get("footprint_over_cap") is False
assert observed.get("kv_status") == "unverified"
PY
```

O plano contém `requested_slots`, `budget_bytes`, `arena_keep_free_gb` e as estimativas em bytes. A margem fica nula quando a regra original da janela prevalece. `footprint_cap_bytes` limita a projeção inicial e `window_limit_bytes` é o teto usado para admitir a janela de streaming inteira, incluindo a arena. `metal_observed` traz posições efetivas, GiB iniciais e GB da arena, com tolerância de 0,005 GiB para o arredondamento do log. Se faltar o registro da partida atual, a observação fica sem confirmação e a checagem exige inspeção. O tempo `model_load_duration_ms` vai do lançamento do servidor até a API autenticada. `elapsed_ms` inclui também análise, instalação e preparo. Em perfis manuais, confira no log que o valor escolhido chegou ao motor.

## Repetição da PR no M4

Esta etapa usa a branch de integração com a PR #84 incorporada. Siga a [preparação isolada e os hashes](https://github.com/MLX-Pilot/MLX-Pilot/blob/2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869/docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4/strata.md#reprodução-isolada). O laboratório espera a PLE em `ngram/`. Ele verifica o binário original. Execute uma série por vez em uma pasta sem rótulos anteriores iguais.

Em 24/12, duas tentativas de controle manual com a margem padrão chegaram a pressão crítica antes da API ficar pronta. Para isolar o efeito do cache inicial, o laboratório permite impor a mesma margem do sistema aos dois perfis com o sufixo `keepN`. O exemplo usa os 10 GB decimais da comparação nesse M4. Na comparação GSQ de 64 unidades contra `guarded`, com prefill 1.024, PLE direta e sem MTP, os dois braços exigem pressão normal, reserva automática de até 10 GB e capacidade para a janela pareada de 15.769.803.776 bytes com a folga adicional de 2 GB. Isso requer ao menos 17.769.803.776 bytes disponíveis no M4 de 24 GiB. Se for necessária uma reserva maior, o laboratório adia a carga com código 75. Não reduza a margem para completar uma série. A primeira sonda abaixo mede o perfil automático completo separadamente. A pressão depende dos demais processos e deve ser monitorada a cada execução.

```sh
export Q53="$PWD/scripts/muse-rtx5070/mac/q53"
cargo test --locked --manifest-path "$Q53/../../runner/Cargo.toml"
cargo build --locked --manifest-path "$Q53/../../runner/Cargo.toml" --bins
python3 -B -m unittest discover -s "$Q53"
cd "/caminho/do/laboratorio"
python3 -B "$Q53/strata_m4.py" prepare gsq
caffeinate -i python3 -B "$Q53/../replay.py" strata-gsq-guarded:probe:native
python3 -B "$Q53/strata_cache_report.py" . --native-probe > automatico.json
caffeinate -i python3 -B "$Q53/../replay.py" \
  strata-gsq-c64-keep10:probe:a strata-gsq-guarded-keep10:probe:a \
  strata-gsq-guarded-keep10:probe:b strata-gsq-c64-keep10:probe:b
python3 -B "$Q53/strata_cache_report.py" . --keep-free-gb 10 --probe-only > sondas-cache.json
```

O perfil `guarded` chama o mesmo planejador do daemon. `c64` e `c1500` enviam valores explícitos. `auto` e o perfil histórico sem sufixo usam o comportamento original de alto risco de swap. O sufixo `adaptive` modifica somente o prefill. O monitor segue o processo Metal com `--serve` e interrompe em pressão crítica. Verifique cada execução antes de ampliar a bateria.

```sh
caffeinate -i python3 -B "$Q53/../replay.py" \
  strata-gsq-guarded-keep10:q53:a strata-gsq-c64-keep10:q53:a \
  strata-gsq-c64-keep10:q53:b strata-gsq-guarded-keep10:q53:b
python3 -B "$Q53/strata_cache_report.py" . --keep-free-gb 10 > comparacao-cache.json
```

O relatório confere cada identificador, prompt, limite e hash de resposta, inclusive o aquecimento. Ele cruza métricas do cliente, do Control e do motor, confere o modo da PLE, a ausência de MTP e o orçamento em bytes. A saída 1 indica respostas divergentes e a saída 2 sinaliza dados inválidos ou ausentes. Os tempos de geração excluem o primeiro pedido de cada partida. Compare também o tempo até o primeiro texto, aquecimento, leituras, pressão e variação de swap. Guarde os arquivos brutos fora do Git. Para testar XXS, MTP ou `mmap`, use séries separadas e seus próprios controles. O verificador acima é específico para Q3_K sem MTP, em `direct`.
