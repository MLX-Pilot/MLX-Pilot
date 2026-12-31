# Validação do Strata no M4 de 24 GiB

[English](strata-m4-retomada.md) · Português (Brasil)

Execute em um worktree limpo da branch `fix/strata-m4-portability` no SHA informado. A branch já contém os dois commits sobre a v0.2.0 e a correção de memória. Dispense os ZIPs e mantenha o patch local `strata-metal-admission.patch` fora deste teste. As 16 gerações de 29/12 e o resultado KEEP8 pertencem ao ensaio anterior em árvores diferentes. Esta revisão precisa de evidências próprias.

## Resultado de 30/12 e retomada em 8K

O relatório do M4 de 24 GiB com macOS 27.3.1 (26C91) confirmou a migração **em 4K** na revisão `acfea8a`. As três sessões confirmaram `profile/off/off`, com seis gerações e 288 tokens de hashes idênticos. A origem ficou intacta, B foi normalizado automaticamente e a reabertura preservou os arquivos. A pressão permaneceu em 1 e o swap em 2,06 MiB. As taxas após aquecimento reutilizaram 36 dos 41 tokens de entrada. Não use esses dados para comparar prefill frio.

| Sessão 4K | Mach inicial, GB | KEEP, GB | Carga, ms | Primeiro token, ms | Arena, GB |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 13,42 | 14 | 36.846 | 301 | 4,76 |
| B | 16,52 | 10 | 9.027 | 137 | 7,32 |
| B reaberto | 17,07 | 9 | 6.020 | 134 | 8,29 |

O preflight ABBA admitiu 4/4 com reserva automática de 8 GB e pareada de 10 GB, sem executar a campanha. Em B 8K a pressão atingiu 2 aos 5,66 s, antes de `ready`. A memória wired do sistema passou de 10,05 para 19,19 GB após o plano de arena de 9,1 GB. A partida foi interrompida sem gerações ou registro portátil 8K. A coincidência temporal não identifica sozinha o responsável pelo aumento.

Na revisão `7680825`, o monitor interrompeu A 4K antes de `ready` com HTTP 503, `last_observed=arena_planned`, pressão 2 e 19.039 ms. Houve 20 amostras do daemon sem lacunas. A memória wired passou de 5,88 para 12,67 GB durante o plano de arena de 6,8 GB. Foram zero gerações e nenhum registro portátil publicado. A sonda sem carga acertou a reserva de 8K. A partida de 8K ficou pendente porque o roteiro exigia a sessão de 4K primeiro.

## Retomada com 8K primeiro

Use o daemon da revisão nova. Siga a preparação e a montagem dos clones A e B abaixo. Rode os filtros Rust `metal`, `strata_runtime::portable`, `physical_profile_move` e os testes Python Q53. O teste físico dos arquivos já cobre a reabertura e a seleção em 8K sem carregar o motor. Dispense o runner, a campanha ABBA e a sequência completa A → B → B de 4K nesta retomada.

O [planejador](../strata-metal-cache.pt-BR.md) agora antecipa a margem de 2 GB também em 4K. Estes são **cálculos de regressão** para as amostras anteriores. Use a leitura de admissão do novo daemon para conferir cada execução.

| Contexto | Disponível, bytes | Reserva anterior → atual, GB | Teto atual da janela, bytes |
| --- | ---: | ---: | ---: |
| 4.096 | 14.538.866.688 | 12 → 14 | 11.769.803.776 |
| 8.192 | 16.030.924.800 | 12 → 12 | 13.769.803.776 |
| 8.192 | 18.060.000.000 | 10 → 10 | 15.769.803.776 |

Faça uma sessão por vez. Só prossiga com a anterior encerrada, pressão normal, temperatura segura e memória estabilizada. Mantenha a supervisão externa. Diante de pressão elevada ou desconhecida, degradação ou recusa, interrompa a sequência. Preserve a resposta de início e, se possível, o estado de `GET /runtime/strata` antes de limpar QA. Não atrase uma parada de segurança nem repita uma sessão recusada.

1. **A em 8K, sem perfil.** Inicie o daemon isolado descrito abaixo, sem criar nenhum JSON manual ainda. Confirme que as pastas de perfil estão vazias e execute o primeiro comando. Isso testa a carga e a geração em 8K independentemente da migração.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "A/$Q3" --context 8192 --drafting auto --repeats 1 --max-tokens 48
```

2. **A em 4K, com preferência manual.** Confira que a sessão limpa não registrou uma preferência portátil em 8K. Crie em A apenas o perfil de 4K pelo trecho Python da seção de inferência. Execute o comando de 4K dessa seção uma vez com `d=A`. Exija `profile/off/off`, JSON original intacto e registro `.mlx-pilot-profile-v1.json` legítimo. Anote hashes e datas dos dois arquivos.
3. **B em 8K, controle negativo.** Confirme que B está vazio, sem outras fontes portáteis 8K. Preserve o registro de A 4K. Execute o comando abaixo. O contexto precisa ser 8192, com `source` diferente de `profile`, sem registro portátil importado e sem alteração dos arquivos 4K. O modo `off` isolado não comprova migração. O Control pode gerar um JSON próprio no destino.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "B/$Q3" --context 8192 --drafting auto --repeats 1 --max-tokens 48
```

Para cada sessão, confira contexto efetivo, duas respostas não vazias, `source/mode/effective`, fingerprint presente, pressão sempre 1, ausência de degradação e lacunas. Registre `context_tokens`, `available_bytes`, `arena_keep_free_gb`, `window_limit_bytes`, arena planejada e observada, pico de wired, pressão, swap e temperatura. Em caso de bloqueio, indique a última fase observada e o tempo. Separe os vereditos de carga 8K, registro 4K e isolamento entre contextos.

## Preparação

Confirme Apple M4, 24 GiB, macOS arm64, Node 22+ e Rust. Use uma sessão de terminal exclusiva, um diretório novo no mesmo volume APFS dos pesos e uma porta livre em loopback. Preserve a instalação pessoal, os processos do usuário e os dados de produção. Não baixe pesos, publique commits ou reduza limites.

```sh
git rev-parse HEAD HEAD^{tree}
git status --short
uname -m
sw_vers
sysctl -n machdep.cpu.brand_string hw.memsize
node --version
cargo --version
umask 077
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=3 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target"
RUNNER="$PWD/scripts/muse-rtx5070/runner"
Q53="$PWD/scripts/muse-rtx5070/mac/q53"
```

Antes da compilação e novamente antes de carregar cada modelo, colete três amostras em repouso, separadas por cinco segundos. Confira `sysctl -n kern.memorystatus_vm_pressure_level`, `sysctl vm.swapusage`, `vm_stat` e o estado térmico. Monitore também em carga. Só inicie inferência com pressão normal (1), estado térmico seguro e admissão do daemon. Interrompa com pressão elevada ou desconhecida, degradação, adiamento ou falha. Não transforme uma recusa em tentativa automática.

## Testes independentes

```sh
cargo test --locked -p mlx-hardware-fit --lib memory::
cargo test --locked -p mlx-engine-builder --lib metal -- --nocapture
cargo test --locked -p mlx-ollama-daemon --lib strata_runtime::portable
cargo test --locked -p mlx-ollama-daemon --lib local_hardware_fingerprint -- --ignored --nocapture
cargo test --locked -p mlx-model-fit --lib real_m4_24gb_matches_simulator -- --ignored --nocapture
cargo build --locked -p mlx-ollama-daemon --bin mlx-ollama-daemon
CARGO_TARGET_DIR="$RUNNER/target" cargo build --locked --manifest-path "$RUNNER/Cargo.toml" --bins
python3 -B -m unittest discover -s "$Q53"
```

Confira que cada filtro executou testes. Anote os bytes de `real_metal_host_reports_bounded_memory` e repita esse filtro após a compilação. Mach e sysinfo são amostras próximas. O limite recomendado pelo Metal é independente. A [sonda](../../crates/hardware-fit/src/memory.rs) usa `HOST_VM_INFO64` em macOS arm64. Como [o XNU inclui páginas especulativas nas livres](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/vm_statistics.h#L149-L168), a estimativa é `(livres − especulativas + min(inativas + especulativas, páginas de arquivo)) × tamanho da página`. O cache recuperável é uma estimativa. Mantenha as proteções de [memória Metal](../strata-metal-cache.pt-BR.md).

## Arquivos e hardware

Defina `PESOS` e `TABELA` com os caminhos absolutos dos dois arquivos verificados do laboratório. Defina `VOLUME_QA` com uma pasta gravável no mesmo volume. Se faltar algum arquivo, relate o bloqueio e conclua os testes independentes.

```sh
QA="$(mktemp -d "${VOLUME_QA:?}/strata-m4.XXXXXXXX")" || exit 1
export APP_SETTINGS_PATH="$QA/settings.json" APP_MODELS_DIR="$QA/models"
export APP_REMOTE_DOWNLOADS_DIR="$QA/downloads" APP_BIND_ADDR=127.0.0.1:11436
export APP_OLLAMA_AUTO_INSTALL=false APP_LLAMACPP_AUTO_INSTALL=false
URL="http://$APP_BIND_ADDR"
Q3=Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf
PLE=Qwen4-35B-A3B-ngram-Q8_0.gguf
mkdir "$QA/downloads" "$QA/models" "$QA/models/A" "$QA/models/B" || exit 1
for d in A B
do
  cp -c "${PESOS:?}" "$QA/models/$d/$Q3" || exit 1
  cp -c "${TABELA:?}" "$QA/models/$d/$PLE" || exit 1
done
export MLX_ENGINE_TEST_MODEL="$QA/models/A/$Q3"
shasum -a 256 "$QA"/models/*/*.gguf
cargo test --locked -p mlx-ollama-daemon --lib physical_profile_move -- --ignored --nocapture
```

Confira hashes iguais por par, caminhos canônicos distintos e ausência de links simbólicos. O teste usa hardware e arquivos reais, com publicação simulada e zero inferências. No Metal, `device_key` pode ser nulo. A [identidade portátil](../../crates/daemon/src/strata_runtime/portable.rs) verifica o chip, a GPU, a memória unificada, a CPU, a arquitetura e o build do sistema separadamente.

## Daemon e inferência A → B → B

Inicie `target/debug/mlx-ollama-daemon` com as variáveis acima. Confirme que o processo de QA possui a porta antes de chamar `GET /runtime/strata`. Se necessário, instale o runtime verificado do projeto em QA por `POST /runtime/strata/install`. Confira Strata 0.2.32 e Control 0.1.82. Registre a versão efetiva do Metal. Não use o pacote CUDA do Windows.

Crie somente o perfil de A. O destino B precisa estar vazio.

```sh
python3 - <<'PY'
import hashlib, os
from pathlib import Path
model = Path(os.environ["MLX_ENGINE_TEST_MODEL"]).resolve(strict=True)
key = hashlib.sha256(os.fsencode(model)).hexdigest()
profile = Path(os.environ["APP_SETTINGS_PATH"]).parent / "strata" / "profiles" / (key + "-4096")
profile.mkdir(parents=True, exist_ok=False)
data = b'{"mtp":false}'
(profile / "strata-qwen4-35b-a3b-gsq-rco-q3_k.json").write_bytes(data)
print("SHA-256 A", hashlib.sha256(data).hexdigest())
PY
```

Execute o comando abaixo três vezes, primeiro com `d=A`, depois com `d=B` e novamente com `d=B`. Confira cada etapa antes de prosseguir. O script aquece uma vez, mede uma vez, confere a geração do motor e encerra a sessão. Guarde cada saída separadamente.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "${d:?}/$Q3" --context 4096 --drafting auto --repeats 1 --max-tokens 48
```

1. Exija resposta não vazia, contexto 4096 e `results[0].verified_drafting` com `source=profile`, `mode=off`, `effective=off` e fingerprint presente. Confira `strata_start`, métricas, alertas e estado parado após cada sessão.
2. Após A, exija `.mlx-pilot-profile-v1.json` ao lado do perfil. Mantenha esse registro. Não copie o JSON para B. Após B, compare `schema=1`, `scope` e `weights` iguais, `local_stamp` distintos e `profile` igual ao SHA-256 do JSON respectivo. O original deve permanecer intacto. B pode ser normalizado. Verifique hashes e datas de modificação de B antes e depois da reabertura.
3. Os fingerprints de execução podem mudar. Overrides, benchmarks e caches permanecem locais. Se houver margem, faça o controle negativo em B com 8192 e pasta limpa. Uma preferência 4K não deve aparecer como `source=profile` em 8K.
4. Em caso de erro, confira se o motor de QA ainda está ativo. Pare apenas esse motor via `POST /runtime/strata/stop` com `{}`. Encerre o daemon de QA ao final. Preserve os resultados e remova apenas os clones temporários que criou.

## Sondagem ABBA separada

Com o motor parado, use o laboratório Strata já preparado e o Python que contém a versão verificada de `tokenizers`. Defina `STRATA_LAB` e `OENV` como caminhos absolutos. [O roteiro do laboratório](m4-engine-memory-handoff.pt-BR.md) descreve o ambiente. Não execute a campanha completa.

```sh
(cd "${STRATA_LAB:?}" && "${OENV:?}" -B "$Q53/paired.py" preflight strata "m4$(date +%s)" .)
```

Registre o código de saída e as quatro decisões. O código 0 indica prontidão para a reserva pareada de 10 GB, 75 indica adiamento e 1 indica falha. O preflight não inicia o motor, mantém `verified=false` e `measured=0`. A regra KEEP10 é exclusiva desta comparação. A margem nova exige pelo menos 17.769.803.776 bytes disponíveis no M4 de 24 GiB para admitir a comparação. Recompile o runner junto com o daemon se for repetir essa sondagem. Se o planejador adiar por `arena_floor`, guarde o mínimo, o teto, o piso e a diferença em bytes.

## Resposta para colar no Windows

Envie um único bloco em português de até 24 linhas. Use APROVADO, FALHOU, BLOQUEADO ou NÃO EXECUTADO por etapa e N/D para valores ausentes. Omita caminhos pessoais, UUIDs, credenciais e logs brutos.

- Data, chip, RAM, macOS/build, versões do runtime, SHA e árvore testados.
- Contagens por filtro, build, fingerprint local e resultado de `physical_profile_move`.
- Mach, sysinfo, limite Metal, pressão, variação de swap e estado térmico.
- Uma linha por sessão (A 8K, A 4K, B 8K na retomada) com admissão, KEEP, teto, gerações, contexto, source/mode/effective, fingerprint presente, carga e primeiro token em ms, slots e alertas.
- Integridade do perfil e do registro 4K, resultado do controle negativo em B 8K.
- Somente se houver sondagem ABBA, informe as quatro decisões, reserva automática, motivo e código de saída.
- Primeira divergência, comando e erro sanitizados, conclusão e pendências. Um adiamento antes da carga comprova zero gerações nessa etapa e deixa a inferência pendente.
