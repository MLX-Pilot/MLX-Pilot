# MLX-Pilot · entrega do Mac para o Windows

[English](m4-engine-memory-handoff.md) · Português (Brasil)

**26/12/2026 · [integration/m4-engine-memory-next](https://github.com/MLX-Pilot/MLX-Pilot/tree/integration/m4-engine-memory-next) · aplicativo 0.1.8**

A base está disponível para combinar o trabalho local da RTX 5070. A política do oMLX continua experimental e os perfis calibrados continuam vigentes. As quatro tentativas do Strata foram adiadas antes de gerar. Ainda faltam medições pareadas com os modelos completos. [Evidência sanitizada](m4-validation-2026-12-26.json) · [protocolo e avaliação](m4-paired-benchmarks.pt-BR.md).

## Identidade da entrega

O SHA final do código compilado e testado é [`5bccd312f51aa48a45ece29fccacef7157d8df11`](https://github.com/MLX-Pilot/MLX-Pilot/commit/5bccd312f51aa48a45ece29fccacef7157d8df11). O [commit que adicionou este documento](https://github.com/MLX-Pilot/MLX-Pilot/commits/integration/m4-engine-memory-next/docs/integration/m4-engine-memory-handoff.pt-BR.md) encerra a etapa com este texto e o JSON. Para obter o SHA exato da entrega mesmo após novos commits do Windows, use a inclusão do arquivo no histórico completo. A última linha consulta o HEAD atual do GitHub.

```powershell
git fetch --no-tags origin
git log -1 --first-parent --diff-filter=A --format=%H origin/integration/m4-engine-memory-next -- docs/integration/m4-engine-memory-handoff.md
git ls-remote origin refs/heads/integration/m4-engine-memory-next
```

A integração partiu da main remota em worktree separada. A [PR 84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) era a única aberta, como rascunho. Nenhuma ação de publicação ou merge na main foi executada.

| Referência | SHA incorporado | Revisão |
|---|---|---|
| `main` | `e283f62d6f81cd8286cab6bc251579d930079ee2` | Correção de segurança preexistente |
| `feat/muse-qwen-m4` | `2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869` | Seis commits exclusivos frente à main, inclusive o cliente Rust |
| `fix/strata-metal-cache` | `50465ab613b3c6cbdb092dcc8aecc65aff3a523f` | Três commits adicionais |
| `fix/adaptive-engine-memory` | `e1e1723dc94d9adbb1a4714df3f9b9d94d440e05` | Mais três, incorporando os dois ancestrais |
| `docs/prompt-qwen4-mac-m4` | `562b5541abce1064e287e8ee189ae8c129bf4782` | Roteiro independente de 53 pedidos |

Base comum `c1f3f7065289d666a86a6f930dd970746ef1d392`. O merge `6c3bbef5229e202d1f4c2bbb226faecb7ba3ffff` trouxe a cadeia inteira. A diferença para a ponta adaptativa ficou restrita a versão e checksum do ammonia nos dois lockfiles que o contêm. O merge `b81da83a8461e9b5717ce93f929440e56a2dd325` acrescentou o roteiro. Não houve conflitos textuais. A revisão preservou dependências Metal, runners, daemon e resultados. O [roteiro original](../../scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md) manteve o SHA-256 `ba4b0bfb076f5926aad94b2b5ee7b7987b5ab59fc675df786ba996080f3c6904`. O guia agora lê a cópia integrada.

## Mudanças para revisar

| Commit | Escopo e contrato |
|---|---|
| `63650f2` | [Strata Metal](../strata-metal-cache.pt-BR.md). Separa orçamento inicial, piso da arena, alocação informada pelo motor, estimativa de KV e métricas globais. Recalcula antes de cada partida automática elegível. A leitura ausente, ambígua ou incompleta fica sem confirmação. |
| `e316d06` | A sonda local do Engine Builder e o monitor Rust compartilham o planejador. A prévia aceita preferências tipadas. Somente o monitor privado do laboratório pode sinalizar o PID conferido em pressão crítica. |
| `a94ede0` | [oMLX](../omlx-adaptive-memory.pt-BR.md). O worker confere pesos, contexto efetivo, revisão de nove módulos e o KV configurado pelo agendador. Revalida antes do primeiro bloco, pode diminuir blocos automáticos e conserva os fixos. Cancelamento interrompe novas submissões, inclusive com aquisição protegida pelo EnginePool. |
| `f31bc5b` | Prévia opcional no desktop Apple Silicon. Mostra a referência de pesos, pico, orçamento, contexto, KV, blocos, residência e motivo do adiamento. Quando cabe, fornece o comando para o worker privado. O cliente HTTP externo continua independente. |
| `bd831a6` | Comparações ABBA e verificação explícita de contexto no cliente Rust. Mantém ordenação, orçamento e hashes do protocolo. A entrada pós-template mais a saída máxima, incluindo raciocínio, precisa caber sem descontar tokens em cache. |
| `5bccd31` | Smoke offline com cópia isolada de um runtime instalado e modelo local, sem instalação nem pull. Verifica as duas gerações e a reutilização do manifesto. |

No Strata, a arena vem após a liberação de cópias do cache inicial. No Q3_K, quatro classes de 576 posições impõem 3.010.461.696 bytes. A alocação real do KV não é exposta pelo motor e permanece `unverified`. Sobrecusto de cache, arena ou memória residente, três avisos seguidos ou crescimento de swap de pelo menos 512 MiB sinalizam degradação. Pressão 4 é crítica. O monitor do daemon sinaliza o estado e a próxima admissão exige pressão normal e espaço. Não há reinício automático, troca de perfil ou garantia rígida sobre o alocador upstream. Uma redução do cache inicial não quantifica a variação da RAM total nem da velocidade.

## O que foi medido no M4

Mac mini Apple M4, 24 GiB unificados, macOS 26.7.3 build 25G342 arm64, Rust 1.100.1, Node 22.22.0, Python 3.14.3 e ambiente existente 3.12.12. Os totais abaixo não somam reexecuções como testes independentes.

| Validação local | Resultado |
|---|---|
| Rust, formatação e Clippy | `--locked` em testes, builds e Clippy com `-D warnings`. 750 aprovados no workspace, incluindo os dois de hardware. Runner 30, Tauri 1, inventário Metal 3. Laboratório nativo em quatro configurações com 4, 4, 6 e 6 aprovações. |
| Desktop, API e perfis | 137 testes de interface, 55 de perfis e drafting, 49 de inferência e 6 do daemon real. Smoke de workflows locais passou. |
| Python | 53 no adaptador Qwen e 40 no q53 em cada interpretador. Mais 35 no gate de desktop, 24 na política RustSec, 6 de protocolo Muse e 11 de Muse sintético no Metal. |
| App local | Duas compilações com o mesmo SHA-256 do executável no JSON. Arquitetura ARM64, licença e assinatura ad hoc verificadas. Dois ciclos independentes de abertura e reabertura com WebView, daemon e geração não vazia pelo Ollama 0.30.7 com `qwen3:0.6b`. Quatro respostas em quatro aberturas. Nenhum processo da validação permaneceu ativo. |
| Metal sintético | Cargas de 96 MiB nos hooks reais com 256, 232 e 192 slots, dois blocos de pesos, maior grupo de 64 MiB, monitor com saída 0 nos três casos. HC3 passou 128 testes de códigos e 32 combinações, com erro relativo L2 máximo de 0,00545. |
| Histórico | 1.590 linhas q53, 72 sondas e 477 linhas HC3 validadas em Rust com janela 4.096. Os relatórios Strata de 24/12 foram recompostos dos registros locais e coincidiram byte a byte com os dois JSON publicados. Foram 232 pedidos históricos incluindo aquecimentos. |

A descoberta conjunta dos testes Python revelou uma colisão entre dois módulos `tables`. O import específico de q53 corrigiu a falha. O primeiro build nativo não encontrou `MLX_ROOT` e a execução seguinte não localizou `libmlx.dylib`. Os testes passaram após apontar os dois caminhos para a mesma instalação local. Não houve reinstalação nem troca de versão.

## Campanha de modelos completos

As duas séries de três amostras em repouso registraram pressão 1 e estado térmico nominal. O macOS forneceu estado térmico, sem temperatura em °C. Os tetos de janela do Strata foram 3.769.803.776 e 1.769.803.776 bytes, ambos abaixo da estimativa mínima de 8.924.062.272. As sondagens prévias estão separadas das tentativas no JSON.

| Comparação | Situação em 26/12 |
|---|---|
| oMLX 3 bits manual e automático, frio e quente | Faltam os shards MLX completos. As seis simulações com o inventário histórico e telemetria atual retornaram `insufficient_headroom`. Nenhuma geração. |
| HC3 3 bits off e high | Mesma indisponibilidade. O plano pareado fixa o orçamento de saída por caso e controla a diferença de um token do template. |
| oMLX 4 bits, 192/256 contra automático | Faltam os shards MLX completos e as seis simulações adiaram. O controle de 75% usa oMLX nativo, sem o kernel HC3 de 3 bits. |
| Strata GSQ Q3_K | Pesos, PLE, tronco, perfil, índice, executável e template conferidos. O BPE do pack reproduziu 53/53 comprimentos de prompt, com 23 tokens de template. Execução serial A/B/B/A via `replay.py`, A com 64 unidades, B com `guarded`, ambos com contexto 4.096, prefill 1.024, PLE direta, margem 10 GB e MTP desligado. As quatro admissões retornaram `deferred/arena_floor` antes do worker. Nenhuma estratégia de drafting pôde ser observada. |
| MTP e DFlash2 | Não havia pares completos compatíveis de modelo e auxiliares no laboratório. Os testes de contrato e simulados não estabelecem ganho físico. |

No ABBA real do Strata, houve dois adiamentos em cada braço, 212 pedidos previstos com aquecimento, 208 previstos para medição e zero executados. O swap do sistema ficou em 3.431,75 MiB durante as tentativas, pico de pressão 1 e estado térmico nominal. Resultado `retain`, `verified=false`, bloqueio `incomplete-ABBA`. Não há taxa de vazios, TTFT ou ganho de velocidade mensurável nesta rodada. Nenhuma proteção foi relaxada. Não houve downloads de modelos.

Em [20/12](../benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md) houve três partidas críticas em 12. Usando só os limites originais, ocorreram duas em seis. Em cada uma das duas séries completas por esforço, off entregou 14/36 acertos de conteúdo e 8/36 de formato estrito, com 0/52 vazias e 21/52 truncadas. High entregou 9/36 e 5/36, com 34/52 vazias e 38/52 truncadas. A recontagem não fornece prova causal do novo carregador. Os [dados de 24/12](../benchmarks/muse-qwen-m4/2026-12-24-strata-cache/README.md) preservam as rodadas com pressão e crescimento de swap.

Na retomada, use [os cinco planos seriados](m4-paired-benchmarks.pt-BR.md). Registre a revisão exata, hardware, motor, template, cache, auxiliares e comandos efetivos. Mantenha falhas, adiamentos, respostas vazias e truncamentos no relatório. Compare TTFT, primeiro texto final, tokens úteis, tempo total, qualidade, JSON válido, partida, swap, pressão e residência. Distinga o processo recém-iniciado, repetições e entradas novas. O cache de arquivos do SO pode estar quente. Uma candidatura exige repetibilidade sem perda de qualidade e revisão manual. O avaliador não grava perfis.

## Versões mantidas e segurança

Releases oficiais conferidas em 26/12. As versões de referência abaixo não foram instaladas nem usadas como candidatas de desempenho.

| Componente | Base nesta integração | Última release consultada e decisão |
|---|---|---|
| Strata | 0.2.32, Control 0.1.82, Metal q4-lite 0.1.81 | [0.2.44, engine 0.1.96](https://github.com/Niko1221/Strata/releases/tag/v0.2.44). As mudanças em outros modelos e GPUs exigem revalidar argumentos, logs, piso e perfis no PC. |
| llama.cpp | b9601 | [v1.2.0](https://github.com/ggml-org/llama.cpp/releases/tag/v1.2.0). Revalidar artefatos por plataforma, aliases e contratos HTTP antes de atualizar. |
| Ollama | 0.30.7, faixa `>=0.30.0 <0.31.0` | [0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26). Fora da faixa de compatibilidade. |
| MLX do laboratório | 0.32.5 | [0.33.0](https://github.com/ml-explore/mlx/releases/tag/v0.33.0). Preservar a combinação de bindings, Metal e hooks até comparação isolada. |
| oMLX do laboratório | 0.8.7, `70b48f6a02321430db2276d0fd7d0454724db2a0` | [0.8.9](https://github.com/jundot/omlx/releases/tag/v0.8.9). O worker recusa módulos divergentes. Portar e testar os hooks separadamente. |

A política [RustSec](../rustsec-audit.md) verificou os sete `Cargo.lock` com cargo-audit 0.23.0, base `bc59f0e1a3b483937cc168f612e1fee83e0216ec`. Zero bloqueios, zero exceções. Avisos informativos de manutenção do `chrono` e `ttf-parser`. [RUSTSEC-2026-0716](https://rustsec.org/advisories/RUSTSEC-2026-0716.html) já estava corrigido em main. O ammonia 4.2.7 aparece somente na raiz e em `apps/desktop-ui/src-tauri`. Os demais cinco lockfiles não o incluem. A [release v0.1.8](https://github.com/MLX-Pilot/MLX-Pilot/releases/tag/v0.1.8) permanece com os artefatos originais. Os dois lockfiles da tag `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` registram 4.2.6. O [sanitizador de pesquisa](../../crates/research/src/lib.rs) usa diretamente o builder do ammonia. A correção na branch não modifica os instaladores distribuídos. Trate o build anterior como potencialmente afetado onde HTML não confiável alcance o sanitizador. Os lockfiles da tag por si só não comprovam explorabilidade em cada binário.

### Prefill Accelerator V2

O [guia do oMLX 0.8.9](https://github.com/jundot/omlx/blob/v0.8.9/docs/experimental/prefill-accelerator.md) lista Qwen4 35B `qwen4_moe`. O auxiliar processa camadas iniciais de prompts longos e devolve estados e linhas de KV. O Mac continua responsável pelo modelo, decode, cache e API. V2 transfere camadas da RAM ou SSD do PC para a GPU. A capacidade de 12 GB sozinha não determina a viabilidade. Medir PCIe, memória de host, armazenamento e rede. O modelo precisa primeiro caber com segurança no Mac.

O [helper CUDA](https://github.com/jundot/omlx/blob/v0.8.9/apps/omlx-cuda-helper/README.md) descreve RTX 50, driver 580 ou posterior para a imagem Docker, contêiner Linux amd64 com acesso à GPU e Docker Desktop com WSL 2 no Windows. O pareamento precisa de um endereço alcançável do Mac. O guia do helper registra falta de validação no Windows e a tabela do helper não identifica explicitamente `qwen4_moe`. Confirmar o adaptador de ponta a ponta. Manter o canal em rede privada confiável, sem expor o serviço nem registrar códigos de pareamento.

Na etapa Windows, separar o candidato do oMLX 0.8.7 atual. Fixar imagem por digest, versões, hashes de pesos e template. Comparar o mesmo oMLX candidato com helper desligado e ligado em ABBA, primeiro sem drafting, monitorando camadas realmente delegadas, bytes, TTFT, prefill, texto final, memória dos dois hosts e recuperação da desconexão. Repetir com prompts inéditos longos e cache controlado. Arredondamento CUDA/Metal pode mudar roteamento e respostas. Nenhum ganho observado em outros equipamentos foi extrapolado.

## Reproduzir a validação

Executar da raiz com dependências de desenvolvimento já preparadas e cargo-audit 0.23.0 no PATH. Os diretórios de trabalho, o laboratório e a fixture de QA ficam fora do repositório. No Mac, defina `LAB` para o ambiente oMLX existente e `QA_OLLAMA` para a raiz isolada que contém `active.json`, `versions` e `models` com o Qwen3 local. Preserve as demais instalações. O gate de reabertura precisa de sessão gráfica.

```sh
set -eu
umask 077
unset MLX_ENGINE_KIT CARGO_TARGET_DIR
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
export HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1
MAC="$PWD/scripts/muse-rtx5070/mac"
RUNNER="$PWD/scripts/muse-rtx5070/runner"
Q53="$MAC/q53"
APPLE="$MAC/apple-qwen"
QA="$(mktemp -d)"
OENV="${LAB:?}/oenv/bin/python"

cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked -- --include-ignored --test-threads=1
cargo build --locked -p mlx-ollama-daemon --bins --example engine_lab
for dir in "$RUNNER" apps/desktop-ui/src-tauri "$MAC/metal"
do
  f="$dir/Cargo.toml"
  cargo fmt --manifest-path "$f" -- --check
  cargo clippy --locked --manifest-path "$f" --all-targets -- -D warnings
  cargo test --locked --manifest-path "$f" -- --test-threads=1
done
cargo build --locked --manifest-path "$RUNNER/Cargo.toml" --bins
python3 -B -m unittest discover -s scripts/security
python3 -B scripts/security/rustsec_audit.py --output "$QA/audit"
python3 -B -m unittest discover -s scripts/release-gate
for py in python3 "$OENV"
do
  "$py" -B -m unittest discover -s "$APPLE"
  "$py" -B -m unittest discover -s "$Q53"
done
python3 -B -m unittest discover -s "$MAC/mlx-lab" -p test_protocol.py
"$OENV" -B -m unittest discover -s "$MAC/mlx-lab" -p test_metal.py
node --test --test-concurrency=1 apps/desktop-ui/e2e/*.test.js
node --test --test-concurrency=1 scripts/strata-drafting-score.test.mjs scripts/strata-profile-*.test.mjs scripts/inference-*.test.mjs
export APP_OLLAMA_AUTO_INSTALL=false APP_LLAMACPP_AUTO_INSTALL=false
node scripts/smoke-native-workflows.mjs target/debug/mlx-ollama-daemon
node --test --test-concurrency=1 scripts/tests/strata-daemon.test.mjs scripts/tests/local-organization.test.mjs

(
  export MLX_ROOT="$LAB/oenv/lib/python3.12/site-packages/mlx"
  export DYLD_FALLBACK_LIBRARY_PATH="$MLX_ROOT/lib"
  f="$MAC/apple-native/Cargo.toml"
  cargo fmt --manifest-path "$f" -- --check
  for flags in '' fixture dflash normalized
  do
    cargo clippy --locked --manifest-path "$f" --features "$flags" --all-targets -- -D warnings
    cargo test --locked --manifest-path "$f" --features "$flags" -- --test-threads=1
  done
)
(
  cd apps/desktop-ui
  CI=true APPLE_SIGNING_IDENTITY=- cargo tauri build --bundles app -- --locked
)
app="apps/desktop-ui/src-tauri/target/release/bundle/macos/MLX Pilot.app"
bin="$app/Contents/MacOS/mlx-ollama-desktop"
test "$(lipo -archs "$bin")" = arm64
cmp LICENSE "$app/Contents/Resources/LICENSE"
codesign --verify --deep --strict "$app"
python3 -B scripts/release-gate/runtime-reopen.py "$bin" "$QA/reopen" --offline-runtime "${QA_OLLAMA:?}"
```

Para a parte experimental, com as demais cargas paradas, use o mesmo shell. O código 75 do planejador indica adiamento. Não transforme um adiamento em repetição automática.

```sh
printf '%s\n' '{"action":"omlx_plan","options":{"bits":3,"context":4096,"kv_bits":16}}' > "$QA/input.json"
mkdir -p "$QA/preview"
target/debug/examples/engine_lab "$QA/preview" "$QA/input.json"
"$OENV" -B "$APPLE/check_memory.py"
"$OENV" -B "$APPLE/check_hc3.py"
python3 -B "$Q53/memory_replay.py"
python3 -B "$Q53/paired.py" history > "$QA/history.json"
for table in qwen4/resultados qwen4/sondas hc3-high/resultados
do
  "$RUNNER/target/debug/compare-muse" --validate-replay "docs/benchmarks/muse-qwen-m4/2026-12-20-$table.jsonl" --context 4096
done
python3 -B docs/benchmarks/muse-qwen-m4/2026-12-24-strata-cache/verify.py
pmset -g therm
sysctl -n kern.memorystatus_vm_pressure_level vm.swapusage
for bits in 3 4
do
  python3 -B "$Q53/memory_replay.py" --live "$bits" || test "$?" = 75
done
```

Para repetir a campanha Strata, use `STRATA_LAB` apontando para a cópia privada já preparada e uma etiqueta inédita. Confira energia, estado térmico, pressão e swap entre partidas e durante a geração. Execute a próxima apenas se houver condições seguras. A avaliação inclui todos os lugares previstos e sai com código 1 diante de bloqueios.

```sh
cd "${STRATA_LAB:?}"
"$OENV" -B "$Q53/paired.py" strata-tokenizer .
tag="m4$(date +%s)"
python3 -B "$Q53/paired.py" plan strata "$tag" > "$QA/plan.json"
"$OENV" -B "$Q53/paired.py" stamp strata "$tag" . > "$QA/stamp.json"
# Leia os quatro comandos, executando um por vez sob supervisão.
python3 - "$QA/plan.json" <<'SPECS'
import json, sys
for run in json.load(open(sys.argv[1]))["runs"]:
    print('caffeinate -i python3 -B "$MAC/replay.py"', run["spec"])
SPECS
# Volte a esta etapa somente após registrar as tentativas.
"$OENV" -B "$Q53/paired.py" evaluate strata "$tag" . "$QA/stamp.json" > "$QA/result.json"
```

## Próxima etapa no Windows

Preserve o diretório atual e os resultados locais. Inspecione o diff antes de transportar mudanças para outra worktree. Os comandos abaixo criam uma nova branch local de trabalho, sem push, se o nome e a pasta estiverem livres.

```powershell
git status --short --branch
git fetch --no-tags origin
git diff --stat HEAD...origin/integration/m4-engine-memory-next
git worktree add -b integration/rtx5070-local-next ../mlx-rtx-next origin/integration/m4-engine-memory-next
Set-Location ../mlx-rtx-next
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked -- --test-threads=1
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
cargo test --locked -p mlx-ollama-daemon local_hardware_fingerprint -- --ignored
cargo build --release --locked --manifest-path apps/desktop-ui/src-tauri/Cargo.toml
```

Em uma nova worktree, as dependências da interface precisam estar disponíveis antes de compilar o desktop. Quando houver sobreposição, transportar os commits ou trechos do PC por subsistema e repetir os testes. Os caminhos que merecem revisão conjunta são os seguintes.

- `crates/daemon/src/strata_runtime.rs`, `strata_runtime/strata_drafting.rs`, `strata_runtime/metal.rs` e `engines/drafting.rs`. Preservar recuperação de pinagem, encerramento dos filhos no Windows, prefill calibrado, seleção explícita de MTP/DFlash2 e validação do auxiliar realmente usado.
- `crates/engine-builder/src/{strata_metal,metal_memory,omlx_memory,omlx_probe}.rs`, `crates/daemon/src/engines/mod.rs` e `apps/desktop-ui/ui/engines.js`. A memória unificada do Mac e a VRAM dedicada da RTX têm limites distintos. Testar que a opção Apple permanece oculta fora do Apple Silicon e que as escolhas do usuário sobrevivem a reinício e atualização.
- `scripts/strata-profile-*.mjs`, `scripts/strata-drafting-*.mjs`, `scripts/inference-*.mjs` e `scripts/muse-rtx5070/runner`. Separar combinações por pesos, contexto, prefill, backend, driver, auxiliares, template e hardware. Não usar a classificação de um chip para outro.

**Bloqueadores para release.** Faltam a integração do trabalho local do PC, regressão Windows/CUDA e reabertura WebView2, validação dos demais alvos, instalação e atualização dos pacotes finais, nova auditoria e evidência dos binários efetivamente distribuídos. Para promover a política adaptativa também faltam partidas e gerações repetíveis dos modelos completos no M4 com qualidade e consumo aceitáveis. O teste Mac + NVIDIA permanece independente e experimental. Não houve mudança de versão, tag, publicação ou alteração dos perfis do PC.
