# Validação do Strata no M4 de 24 GiB

Execute em um worktree limpo da branch `fix/strata-m4-portability` no SHA informado. A branch já contém os dois commits sobre a v0.2.0 e a correção de memória. Dispense os ZIPs e mantenha o patch local `strata-metal-admission.patch` fora deste teste. As 16 gerações de 29/12 e o resultado KEEP8 pertencem ao ensaio anterior em árvores diferentes. Esta revisão precisa de evidências próprias.

## Resultado de 30/12 e retomada em 8K

O relatório do M4 de 24 GiB com macOS 27.3.1 (26C91) confirmou a migração **em 4K** na revisão `acfea8a`. As três sessões confirmaram `profile/off/off`, com seis gerações e 288 tokens de hashes idênticos. A origem ficou intacta, B foi normalizado automaticamente e a reabertura preservou os arquivos. A pressão permaneceu em 1 e o swap em 2,06 MiB. As taxas após aquecimento reutilizaram 36 dos 41 tokens de entrada. Não use esses dados para comparar prefill frio.

| Sessão 4K | Mach inicial, GB | KEEP, GB | Carga, ms | Primeiro token, ms | Arena, GB |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 13,42 | 14 | 36.846 | 301 | 4,76 |
| B | 16,52 | 10 | 9.027 | 137 | 7,32 |
| B reaberto | 17,07 | 9 | 6.020 | 134 | 8,29 |

O preflight ABBA admitiu 4/4 com reserva automática de 8 GB e pareada de 10 GB, sem executar a campanha. Em B 8K a pressão atingiu 2 aos 5,66 s, antes de `ready`. A memória wired do sistema passou de 10,05 para 19,19 GB após o plano de arena de 9,1 GB. A partida foi interrompida sem gerações ou registro portátil 8K. A coincidência temporal não identifica sozinha o responsável pelo aumento.

**Para retomar apenas o controle negativo**, siga a preparação e a montagem de QA abaixo. Compile o daemon deste checkout. Rode os filtros Rust `metal`, `strata_runtime::portable` e `physical_profile_move`. O último agora verifica a reabertura e a seleção 8K sem carregar o motor. Dispense o runner e o ABBA nesta retomada.

1. Recrie A e B 4K com o daemon novo para ter uma origem registrada e um destino migrado. Confira a integridade e a ausência de perfil em B 8K. Pode pular a segunda abertura em 4K. Aguarde a recuperação da memória em repouso entre as partidas. Mantenha a supervisão externa desde antes de cada carga.
2. Com a sessão 4K encerrada e pressão normal, faça **uma** partida de B 8K. Mantenha a preparação de QA, as proteções e o modo automático.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "B/$Q3" --context 8192 --drafting auto --repeats 1 --max-tokens 48
```

3. Se houver recusa, guarde a resposta de início e o estado de `GET /runtime/strata` antes de limpar QA. Informe a última fase observada, pressão e tempo. Se for preciso parar por segurança, pare imediatamente. Não repita para obter um resultado favorável.
4. Confira no plano `context_tokens=8192`, `available_bytes`, `arena_keep_free_gb` e `window_limit_bytes`. Com os mesmos 18,06 GB disponíveis, a [nova projeção](../strata-metal-cache.md) dá KEEP10 e teto de 15.769.803.776 bytes, em lugar de KEEP8 e 17.769.803.776 bytes. A reserva varia com a amostra real. Registre separadamente a arena planejada e a observada, o máximo de wired, pressão, swap, estado térmico e eventuais lacunas da sonda.
5. Para aprovar a inferência, exija contexto efetivo 8192, respostas não vazias, pressão sempre 1, sem degradação, sem importação do perfil de 4K e sem modificação dos dois perfis e registros de 4K. Confira `source`, modo e fingerprint. O modo `off` isolado não comprova migração. Diferencie o JSON gerado pelo próprio Control em pasta limpa de um registro portátil importado. Se não chegar a `ready`, separe o resultado da seleção sem inferência do resultado de memória.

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

Confira que cada filtro executou testes. Anote os bytes de `real_metal_host_reports_bounded_memory` e repita esse filtro após a compilação. Mach e sysinfo são amostras próximas. O limite recomendado pelo Metal é independente. A [sonda](../../crates/hardware-fit/src/memory.rs) usa `HOST_VM_INFO64` em macOS arm64. Como [o XNU inclui páginas especulativas nas livres](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/vm_statistics.h#L149-L168), a estimativa é `(livres − especulativas + min(inativas + especulativas, páginas de arquivo)) × tamanho da página`. O cache recuperável é uma estimativa. Mantenha as proteções de [memória Metal](../strata-metal-cache.md).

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

Com o motor parado, use o laboratório Strata já preparado e o Python que contém a versão verificada de `tokenizers`. Defina `STRATA_LAB` e `OENV` como caminhos absolutos. [O roteiro do laboratório](m4-engine-memory-handoff.md) descreve o ambiente. Não execute a campanha completa.

```sh
(cd "${STRATA_LAB:?}" && "${OENV:?}" -B "$Q53/paired.py" preflight strata "m4$(date +%s)" .)
```

Registre o código de saída e as quatro decisões. O código 0 indica prontidão para a reserva pareada de 10 GB, 75 indica adiamento e 1 indica falha. O preflight não inicia o motor, mantém `verified=false` e `measured=0`. A regra KEEP10 é exclusiva desta comparação. Se o planejador adiar por `arena_floor`, guarde o mínimo, o teto, o piso e a diferença em bytes.

## Resposta para colar no Windows

Envie um único bloco em português de até 24 linhas. Use APROVADO, FALHOU, BLOQUEADO ou NÃO EXECUTADO por etapa e N/D para valores ausentes. Omita caminhos pessoais, UUIDs, credenciais e logs brutos.

- Data, chip, RAM, macOS/build, versões do runtime, SHA e árvore testados.
- Contagens por filtro, build, fingerprint local e resultado de `physical_profile_move`.
- Mach, sysinfo, limite Metal, pressão, variação de swap e estado térmico.
- Uma linha por abertura A, B e B reaberto com admissão, gerações, contexto, source/mode/effective, fingerprint presente, carga e primeiro token em ms, slots e alertas.
- Integridade dos dois perfis, registros, reabertura e controle 8K.
- ABBA, quatro decisões, reserva automática, motivo e código de saída.
- Primeira divergência, comando e erro sanitizados, conclusão e pendências. Um adiamento antes da carga comprova zero gerações nessa etapa e deixa a inferência pendente.
