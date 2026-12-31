# Validating Strata on the 24 GiB M4

English · [Português (Brasil)](strata-m4-retomada.pt-BR.md)

Run these checks in a clean worktree of the `fix/strata-m4-portability` branch at the specified SHA. The branch already includes the two commits on top of v0.2.0 and the memory fix. Skip the ZIP archives and leave the local `strata-metal-admission.patch` out of this test. The 16 generations from December 29 and the KEEP8 result came from an earlier trial on different trees. This revision needs its own evidence.

## December 30 results and resuming at 8K

The report from the 24 GiB M4 running macOS 27.3.1 (26C91) confirmed migration **at 4K** on revision `acfea8a`. All three sessions confirmed `profile/off/off`, with matching hashes across six generations totaling 288 tokens. The source stayed intact, B was normalized automatically and reopening preserved the files. Memory pressure stayed at 1 and swap at 2.06 MiB. The throughput measurements after warm-up reused 36 of the 41 input tokens. Do not use these rates to compare cold prefill.

| 4K session | Initial Mach, GB | KEEP, GB | Load, ms | First token, ms | Arena, GB |
| --- | ---: | ---: | ---: | ---: | ---: |
| A | 13.42 | 14 | 36,846 | 301 | 4.76 |
| B | 16.52 | 10 | 9,027 | 137 | 7.32 |
| B reopened | 17.07 | 9 | 6,020 | 134 | 8.29 |

The ABBA preflight admitted 4/4 runs with an automatic reserve of 8 GB and a paired reserve of 10 GB. The campaign did not run. In B at 8K, pressure reached 2 at 5.66 s, before `ready`. System wired memory rose from 10.05 to 19.19 GB after the planner selected a 9.1 GB arena. Startup stopped with zero generations and no portable 8K record. Timing alone cannot identify what caused the increase.

On revision `7680825`, the monitor stopped A at 4K before `ready`, with HTTP 503, `last_observed=arena_planned`, pressure 2 and 19,039 ms elapsed. The daemon collected 20 samples with no gaps. Wired memory rose from 5.88 to 12.67 GB during planning for a 6.8 GB arena. The session produced zero generations and published no portable record. The no-load probe selected the correct reserve for 8K. The 8K startup remained pending because the procedure required the 4K session first.

## Resume with 8K first

Use the daemon from the new revision. Follow the preparation and A/B clone setup below. Run the Rust test filters `metal`, `strata_runtime::portable` and `physical_profile_move`, plus the Q53 Python tests. The physical file test already covers reopening and selection at 8K without loading the engine. Skip the runner, the ABBA campaign and the full 4K A → B → B sequence when resuming.

The [planner](../strata-metal-cache.md) now accounts for the 2 GB margin up front at 4K as well. The table shows **regression calculations** for the earlier samples. Check each run against the new daemon's admission reading.

| Context | Available, bytes | Previous → current reserve, GB | Current window limit, bytes |
| --- | ---: | ---: | ---: |
| 4,096 | 14,538,866,688 | 12 → 14 | 11,769,803,776 |
| 8,192 | 16,030,924,800 | 12 → 12 | 13,769,803,776 |
| 8,192 | 18,060,000,000 | 10 → 10 | 15,769,803,776 |

Run one session at a time. Wait until the previous session has ended, pressure is normal, temperature is safe and memory has stabilized. Maintain external monitoring. Stop the sequence if pressure is elevated or unknown, performance degrades or admission is denied. Save the startup response and, if possible, the state from `GET /runtime/strata` before cleaning up QA. Never delay a safety stop or retry a rejected session.

1. **A at 8K, no profile.** Start the isolated daemon described below. Do not create any JSON files manually yet. Confirm that the profile directories are empty and run the first command. This tests 8K loading and generation independently of migration.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "A/$Q3" --context 8192 --drafting auto --repeats 1 --max-tokens 48
```

2. **A at 4K, manual preference.** Check that the clean session did not register a portable 8K preference. In A, create only the 4K profile using the Python snippet in the inference section. Run that section's 4K command once with `d=A`. Require `profile/off/off`, an intact original JSON file and a valid `.mlx-pilot-profile-v1.json` record. Note the hashes and timestamps of both files.
3. **B at 8K, negative control.** Confirm that B is empty and no other portable 8K sources exist. Preserve A's 4K record. Run the command below. Require context 8192, a `source` value other than `profile`, no imported portable record and no changes to the 4K files. Mode `off` alone cannot prove migration. Control may generate its own JSON file at the destination.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "B/$Q3" --context 8192 --drafting auto --repeats 1 --max-tokens 48
```

For each session, check the effective context, two nonempty responses, `source/mode/effective`, the presence of a fingerprint, pressure at 1 throughout, and the absence of degradation or monitoring gaps. Record `context_tokens`, `available_bytes`, `arena_keep_free_gb`, `window_limit_bytes`, the planned and observed arena sizes, peak wired memory, pressure, swap and temperature. If blocked, report the last observed phase and elapsed time. Report separate verdicts for 8K loading, 4K registration and isolation between contexts.

## Preparation

Confirm an Apple M4, 24 GiB, macOS arm64, Node 22+ and Rust. Use a dedicated terminal session, a new directory on the same APFS volume as the weights and an available loopback port. Preserve the personal installation, user processes and production data. Do not download weights, publish commits or lower limits.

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

Before compiling and again before loading each model, collect three idle samples five seconds apart. Check `sysctl -n kern.memorystatus_vm_pressure_level`, `sysctl vm.swapusage`, `vm_stat` and thermal state. Keep monitoring under load. Start inference only with normal pressure (1), a safe thermal state and admission from the daemon. Stop if pressure is elevated or unknown, performance degrades, the daemon defers admission or a failure occurs. Never automatically retry a rejected session.

## Independent tests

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

Verify that every filter ran tests. Record the byte counts from `real_metal_host_reports_bounded_memory` and repeat that filter after compiling. Mach and sysinfo sample memory close together in time. Metal's recommended limit is independent. The [probe](../../crates/hardware-fit/src/memory.rs) uses `HOST_VM_INFO64` on macOS arm64. Since [XNU counts speculative pages as free](https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/mach/vm_statistics.h#L149-L168), the estimate is `(free − speculative + min(inactive + speculative, file-backed pages)) × page size`. Reclaimable cache is an estimate. Keep the [Metal memory](../strata-metal-cache.md) safeguards in place.

## Files and hardware

Set `PESOS` and `TABELA` to the absolute paths of the two verified lab files. Set `VOLUME_QA` to a writable directory on the same volume. If either file is missing, report the blocker and finish the independent tests.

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

Check for matching hashes within each pair, distinct canonical paths and no symbolic links. The test uses real hardware and files, simulates publication and performs zero inference runs. On Metal, `device_key` may be null. The [portable identity](../../crates/daemon/src/strata_runtime/portable.rs) checks the chip, GPU, unified memory, CPU, architecture and system build separately.

## Daemon and A → B → B inference

Start `target/debug/mlx-ollama-daemon` with the variables above. Confirm that the QA process owns the port before calling `GET /runtime/strata`. If necessary, install the project's verified runtime in QA via `POST /runtime/strata/install`. Check for Strata 0.2.32 and Control 0.1.82. Record the effective Metal version. Do not use the Windows CUDA package.

Create only A's profile. Destination B must be empty.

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

Run the following command three times, first with `d=A`, then with `d=B` and again with `d=B`. Check each step before continuing. The script warms up once, measures once, checks the engine's generation and ends the session. Save each output separately.

```sh
node scripts/strata-hardware-smoke.mjs --daemon "$URL" --model "${d:?}/$Q3" --context 4096 --drafting auto --repeats 1 --max-tokens 48
```

1. Require a nonempty response, context 4096 and `results[0].verified_drafting` with `source=profile`, `mode=off`, `effective=off` and a fingerprint. Check `strata_start`, metrics, alerts and the stopped state after every session.
2. After A, require `.mlx-pilot-profile-v1.json` alongside the profile. Keep this record. Do not copy the JSON file to B. After B, verify `schema=1`, matching `scope` and `weights`, distinct `local_stamp` values and a `profile` matching the SHA-256 of each corresponding JSON file. The original must remain intact. B may be normalized. Verify B's hashes and modification times before and after reopening.
3. Run fingerprints may change. Overrides, benchmarks and caches remain local. If there is enough headroom, run the negative control in B with 8192 and a clean directory. A 4K preference must never appear as `source=profile` at 8K.
4. If an error occurs, check whether the QA engine is still active. Stop only that engine via `POST /runtime/strata/stop` with `{}`. Shut down the QA daemon at the end. Preserve the results and remove only the temporary clones you created.

## Separate ABBA probe

With the engine stopped, use the existing Strata lab setup and the Python interpreter with the verified version of `tokenizers`. Set `STRATA_LAB` and `OENV` to absolute paths. The [lab procedure](m4-engine-memory-handoff.md) describes the environment. Do not run the full campaign.

```sh
(cd "${STRATA_LAB:?}" && "${OENV:?}" -B "$Q53/paired.py" preflight strata "m4$(date +%s)" .)
```

Record the exit code and all four decisions. Code 0 means ready for the paired 10 GB reserve, 75 means deferred and 1 means failed. The preflight leaves the engine stopped and keeps `verified=false` and `measured=0`. The KEEP10 rule applies only to this comparison. With the new margin, admission requires at least 17,769,803,776 available bytes on the 24 GiB M4. Rebuild the runner along with the daemon before repeating this probe. If the planner defers due to `arena_floor`, save the minimum, limit, floor and gap in bytes.

## Report to paste on Windows

Send one block in Portuguese of up to 24 lines. Use APROVADO, FALHOU, BLOQUEADO or NÃO EXECUTADO for each stage and N/D for missing values. Omit personal paths, UUIDs, credentials and raw logs.

- Date, chip, RAM, macOS/build, runtime versions, SHA and tree tested.
- Counts by filter, build, local fingerprint and `physical_profile_move` result.
- Mach, sysinfo, Metal limit, pressure, change in swap and thermal state.
- One line per session (A 8K, A 4K, B 8K when resuming) with admission, KEEP, limit, generations, context, source/mode/effective, fingerprint presence, load and first-token times in ms, slots and alerts.
- Integrity of the 4K profile and record, and result of the negative control in B at 8K.
- Only if you ran the ABBA probe, include the four decisions, automatic reserve, reason and exit code.
- First discrepancy, sanitized command and error, conclusion and outstanding work. A deferral before loading confirms zero generations at that stage and leaves inference pending.
