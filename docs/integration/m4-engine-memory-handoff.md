# MLX-Pilot · Mac to Windows handoff

English · [Português (Brasil)](m4-engine-memory-handoff.pt-BR.md)

**December 26, 2026 · [integration/m4-engine-memory-next](https://github.com/MLX-Pilot/MLX-Pilot/tree/integration/m4-engine-memory-next) · app 0.1.8**

The base is ready for integration with the local RTX 5070 work. The oMLX policy remains experimental and the calibrated profiles remain in effect. All four Strata attempts were deferred before generation. Paired measurements with the full models are still pending. [Sanitized evidence](m4-validation-2026-12-26.json) · [Protocol and evaluation](m4-paired-benchmarks.md).

## Handoff identity

The final SHA of the code built and tested is [`5bccd312f51aa48a45ece29fccacef7157d8df11`](https://github.com/MLX-Pilot/MLX-Pilot/commit/5bccd312f51aa48a45ece29fccacef7157d8df11). The [commit that added this document](https://github.com/MLX-Pilot/MLX-Pilot/commits/integration/m4-engine-memory-next/docs/integration/m4-engine-memory-handoff.md) closes this stage with the text and JSON file. To find the exact handoff SHA even after further Windows commits, look up the file's addition in the full history. The last line queries the current HEAD on GitHub.

```powershell
git fetch --no-tags origin
git log -1 --first-parent --diff-filter=A --format=%H origin/integration/m4-engine-memory-next -- docs/integration/m4-engine-memory-handoff.md
git ls-remote origin refs/heads/integration/m4-engine-memory-next
```

Integration started from the remote main branch in a separate worktree. [PR 84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) was the only open pull request and was still a draft. Nothing was published or merged into main.

| Reference | Integrated SHA | Review |
|---|---|---|
| `main` | `e283f62d6f81cd8286cab6bc251579d930079ee2` | Existing security fix |
| `feat/muse-qwen-m4` | `2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869` | Six commits unique to this branch relative to main, including the Rust client |
| `fix/strata-metal-cache` | `50465ab613b3c6cbdb092dcc8aecc65aff3a523f` | Three additional commits |
| `fix/adaptive-engine-memory` | `e1e1723dc94d9adbb1a4714df3f9b9d94d440e05` | Three more commits, incorporating both ancestors |
| `docs/prompt-qwen4-mac-m4` | `562b5541abce1064e287e8ee189ae8c129bf4782` | Standalone 53-request procedure |

The common base was `c1f3f7065289d666a86a6f930dd970746ef1d392`. Merge `6c3bbef5229e202d1f4c2bbb226faecb7ba3ffff` brought in the entire chain. The only differences from the tip of the adaptive branch were the ammonia version and checksum in the two lockfiles that include it. Merge `b81da83a8461e9b5717ce93f929440e56a2dd325` added the procedure. There were no textual conflicts. The review preserved the Metal dependencies, runners, daemon and results. The [original procedure](../../scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md) retained SHA-256 `ba4b0bfb076f5926aad94b2b5ee7b7987b5ab59fc675df786ba996080f3c6904`. The guide now reads the integrated copy.

## Changes to review

| Commit | Scope and contract |
|---|---|
| `63650f2` | [Strata Metal](../strata-metal-cache.md). Separates the initial budget, arena floor, engine-reported allocation, KV estimate and system-wide metrics. Recalculates before every eligible automatic startup. Missing, ambiguous or incomplete readings remain unconfirmed. |
| `e316d06` | The local Engine Builder probe and Rust monitor share the planner. The preview accepts typed preferences. Only the private lab monitor may send a signal to the verified PID under critical pressure. |
| `a94ede0` | [oMLX](../omlx-adaptive-memory.md). The worker checks the weights, effective context, revision of nine modules and scheduler-configured KV. It revalidates before the first block, can shrink automatic blocks and preserves fixed sizes. Cancellation stops new submissions, including when EnginePool guards acquisition. |
| `f31bc5b` | Optional preview in the Apple Silicon desktop app. Shows the weights reference, peak, budget, context, KV, blocks, residency and reason for deferral. If the model fits, the preview provides the private worker command. The external HTTP client remains independent. |
| `bd831a6` | ABBA comparisons and explicit context checks in the Rust client. Preserves protocol order, budget and hashes. The input after templating plus the maximum output, including reasoning, must fit without deducting cached tokens. |
| `5bccd31` | Offline smoke test using an isolated copy of an installed runtime and a local model, with no installation or pull. Checks both generations and manifest reuse. |

In Strata, arena allocation follows the release of the initial cache copies. On Q3_K, four classes of 576 slots impose a floor of 3,010,461,696 bytes. Actual KV allocation remains `unverified` because the engine does not expose it. Degradation indicators include cache, arena or resident memory overruns, three consecutive warnings, or a swap increase of at least 512 MiB. Pressure 4 is critical. The daemon monitor flags the state, and the next admission requires normal pressure and enough headroom. There is no automatic restart, profile switch or hard guarantee about the upstream allocator. Reducing the initial cache does not quantify the change in total RAM use or speed.

## What was measured on the M4

The test host was an Apple M4 Mac mini with 24 GiB of unified memory, macOS 26.7.3 build 25G342 arm64, Rust 1.100.1, Node 22.22.0, Python 3.14.3 and an existing 3.12.12 environment. The totals below exclude reruns from the independent test counts.

| Local validation | Result |
|---|---|
| Rust, formatting and Clippy | Used `--locked` for tests, builds and Clippy, with `-D warnings` for Clippy. The workspace passed 750 tests, including both hardware tests. The runner passed 30, Tauri 1 and the Metal inventory 3. The native lab passed 4, 4, 6 and 6 tests in four configurations. |
| Desktop, API and profiles | 137 UI tests, 55 profile and drafting tests, 49 inference tests and 6 real-daemon tests. The local workflow smoke test passed. |
| Python | 53 tests in the Qwen adapter and 40 in q53 on each interpreter. Another 35 covered the desktop gate, 24 the RustSec policy, 6 the Muse protocol and 11 synthetic Muse on Metal. |
| Local app | Both builds produced the same executable SHA-256 recorded in the JSON file. ARM64 architecture, license and ad hoc signature verified. Two independent launch and relaunch cycles with WebView, daemon and nonempty generation via Ollama 0.30.7 with `qwen3:0.6b`. Four responses across four launches. No validation process remained active. |
| Synthetic Metal | 96 MiB loads through the real hooks with 256, 232 and 192 slots, two weight blocks and a largest group of 64 MiB. The monitor exited with code 0 in all three cases. HC3 passed 128 code tests and 32 combinations with a maximum relative L2 error of 0.00545. |
| Historical records | Rust validated 1,590 q53 rows, 72 probes and 477 HC3 rows with a 4,096-token window. The December 24 Strata reports were reconstructed from local records and matched both published JSON files byte for byte. The historical count was 232 requests, including warm-ups. |

Running Python test discovery across the suites exposed a collision between two `tables` modules. A q53-specific import fixed the issue. The first native build could not find `MLX_ROOT` and the next run could not locate `libmlx.dylib`. The tests passed after both paths were set to the same local installation. No reinstall or version change was necessary.

## Full-model campaign

Both sets of three idle samples recorded pressure 1 and nominal thermal state. macOS provided a thermal state without a temperature in °C. The Strata window limits were 3,769,803,776 and 1,769,803,776 bytes, both below the estimated minimum of 8,924,062,272. The JSON file separates preliminary probes from attempts.

| Comparison | Status on December 26 |
|---|---|
| oMLX 3-bit manual and automatic, cold and warm | The complete MLX shards were missing. All six simulations using the historical inventory and current telemetry returned `insufficient_headroom`. Zero generations. |
| HC3 3-bit off and high | The same shards were unavailable. The paired plan fixes the output budget per case and accounts for the one-token template difference. |
| oMLX 4-bit, 192/256 vs. automatic | The complete MLX shards were missing and all six simulations deferred. The 75% control uses native oMLX without the 3-bit HC3 kernel. |
| Strata GSQ Q3_K | Weights, PLE, trunk, profile, index, executable and template verified. The pack's BPE reproduced 53/53 prompt lengths with 23 template tokens. Serial A/B/B/A execution via `replay.py`, A with 64 units and B with `guarded`, both with context 4,096, prefill 1,024, direct PLE, a 10 GB margin and MTP off. All four admissions returned `deferred/arena_floor` before the worker started. No drafting strategy could be observed. |
| MTP and DFlash2 | The lab lacked complete compatible pairs of models and auxiliary components. Contract tests and simulations cannot establish gains on real hardware. |

The real Strata ABBA comparison had two deferrals per arm, 212 planned requests including warm-ups, 208 planned measurements and zero executed requests. System swap stayed at 3,431.75 MiB during the attempts, with peak pressure 1 and nominal thermal state. The result was `retain` with `verified=false` and blocker `incomplete-ABBA`. This round yielded no measurable empty-response rate, TTFT or speedup. All safeguards remained in force. No models were downloaded.

On [December 20](../benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md), three of 12 startups reached critical pressure. Counting only the original limits, two of six did. In each of the two complete series per effort level, off scored 14/36 for content and 8/36 for strict format, with 0/52 empty and 21/52 truncated responses. High scored 9/36 and 5/36, with 34/52 empty and 38/52 truncated responses. This recount does not establish a causal effect of the new loader. The [December 24 data](../benchmarks/muse-qwen-m4/2026-12-24-strata-cache/README.md) preserve the rounds with memory pressure and swap growth.

When resuming, use [the five serial plans](m4-paired-benchmarks.md). Record the exact revision, hardware, engine, template, cache, auxiliary components and actual commands. Keep failures, deferrals, empty responses and truncations in the report. Compare TTFT, time to first final text, useful tokens, total time, quality, JSON validity, startup, swap, pressure and residency. Distinguish a fresh process, repeated requests and new inputs. The OS file cache may be warm. A candidate requires repeatable results without quality loss and a manual review. The evaluator does not write profiles.

## Retained versions and security

Official releases were checked on December 26. The reference releases below were neither installed nor used as performance candidates.

| Component | Baseline in this integration | Latest release checked and decision |
|---|---|---|
| Strata | 0.2.32, Control 0.1.82, Metal q4-lite 0.1.81 | [0.2.44, engine 0.1.96](https://github.com/Niko1221/Strata/releases/tag/v0.2.44). Changes affecting other models and GPUs require revalidation of arguments, logs, floor and profiles on the PC. |
| llama.cpp | b9601 | [v1.2.0](https://github.com/ggml-org/llama.cpp/releases/tag/v1.2.0). Revalidate per-platform artifacts, aliases and HTTP contracts before upgrading. |
| Ollama | 0.30.7, range `>=0.30.0 <0.31.0` | [0.40.26](https://github.com/ollama/ollama/releases/tag/v0.40.26). Outside the compatibility range. |
| Lab MLX | 0.32.5 | [0.33.0](https://github.com/ml-explore/mlx/releases/tag/v0.33.0). Preserve the combination of bindings, Metal and hooks until an isolated comparison. |
| Lab oMLX | 0.8.7, `70b48f6a02321430db2276d0fd7d0454724db2a0` | [0.8.9](https://github.com/jundot/omlx/releases/tag/v0.8.9). The worker rejects mismatched modules. Port and test the hooks separately. |

The [RustSec](../rustsec-audit.md) policy checked all seven `Cargo.lock` files with cargo-audit 0.23.0 and database revision `bc59f0e1a3b483937cc168f612e1fee83e0216ec`. There were zero blockers and zero exceptions. Maintenance advisories for `chrono` and `ttf-parser` were informational. Main already contained the fix for [RUSTSEC-2026-0716](https://rustsec.org/advisories/RUSTSEC-2026-0716.html). Only the root and `apps/desktop-ui/src-tauri` lockfiles include ammonia 4.2.7. The other five lockfiles omit it. The [v0.1.8 release](https://github.com/MLX-Pilot/MLX-Pilot/releases/tag/v0.1.8) retains its original artifacts. Both lockfiles at tag `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` list 4.2.6. The [research sanitizer](../../crates/research/src/lib.rs) uses the ammonia builder directly. The branch fix leaves the distributed installers unchanged. Treat the previous build as potentially affected where untrusted HTML reaches the sanitizer. The tag's lockfiles alone cannot establish exploitability in each binary.

### Prefill Accelerator V2

The [oMLX 0.8.9 guide](https://github.com/jundot/omlx/blob/v0.8.9/docs/experimental/prefill-accelerator.md) lists Qwen4 35B `qwen4_moe`. The helper processes early layers for long prompts and returns states and KV rows. The Mac remains responsible for the model, decoding, cache and API. V2 transfers layers from the PC's RAM or SSD to the GPU. A capacity of 12 GB alone cannot determine feasibility. Measure PCIe, host memory, storage and network performance. The model must first fit safely on the Mac.

The [CUDA helper](https://github.com/jundot/omlx/blob/v0.8.9/apps/omlx-cuda-helper/README.md) describes RTX 50, driver 580 or later for the Docker image, a Linux amd64 container with GPU access, and Docker Desktop with WSL 2 on Windows. Pairing requires a reachable address for the Mac. The helper guide reports a lack of Windows validation and its table does not explicitly identify `qwen4_moe`. Verify the adapter end to end. Keep the channel on a trusted private network, avoid exposing the service and never log pairing codes.

On Windows, isolate the candidate from the existing oMLX 0.8.7 installation. Pin the image by digest, along with versions, weight hashes and template. Compare the same oMLX candidate with the helper off and on in ABBA order, initially without drafting. Monitor the layers actually delegated, bytes, TTFT, prefill, final text, memory on both hosts and recovery after disconnection. Repeat with previously unseen long prompts and controlled cache state. CUDA/Metal rounding can change routing and responses. No gains observed on other hardware were extrapolated.

## Reproducing the validation

Run from the repository root with the development dependencies already prepared and cargo-audit 0.23.0 on PATH. Keep working directories, the lab and the QA fixture outside the repository. On the Mac, set `LAB` to the existing oMLX environment and `QA_OLLAMA` to the isolated root containing `active.json`, `versions` and `models` with the local Qwen3 model. Preserve the other installations. The relaunch gate requires a graphical session.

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

For the experimental work, stop other workloads and use the same shell. Planner exit code 75 means deferred. Never retry a deferral automatically.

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

To repeat the Strata campaign, point `STRATA_LAB` to the prepared private copy and use a new label. Check power, thermal state, pressure and swap between startups and during generation. Proceed to the next startup only when conditions are safe. The evaluation includes every planned slot and exits with code 1 if blocked.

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

## Next steps on Windows

Preserve the current directory and local results. Inspect the diff before moving changes to another worktree. The commands below create a new local working branch without pushing, provided the name and directory are available.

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

In a new worktree, the UI dependencies must be available before building the desktop app. Where work overlaps, bring over the PC commits or hunks by subsystem and rerun the tests. Review the following paths together.

- `crates/daemon/src/strata_runtime.rs`, `strata_runtime/strata_drafting.rs`, `strata_runtime/metal.rs` and `engines/drafting.rs`. Preserve pin recovery, child process shutdown on Windows, calibrated prefill, explicit MTP/DFlash2 selection and validation of the auxiliary component actually used.
- `crates/engine-builder/src/{strata_metal,metal_memory,omlx_memory,omlx_probe}.rs`, `crates/daemon/src/engines/mod.rs` and `apps/desktop-ui/ui/engines.js`. Mac unified memory and dedicated RTX VRAM have different limits. Check that the Apple option stays hidden outside Apple Silicon and user choices survive restarts and updates.
- `scripts/strata-profile-*.mjs`, `scripts/strata-drafting-*.mjs`, `scripts/inference-*.mjs` and `scripts/muse-rtx5070/runner`. Separate combinations by weights, context, prefill, backend, driver, auxiliary components, template and hardware. Do not apply one chip's rankings to another.

**Release blockers.** Outstanding work includes integrating the PC's local changes, Windows/CUDA regression testing and WebView2 relaunch, validation of the remaining targets, installation and upgrade of the final packages, another audit and evidence for the binaries actually distributed. Promoting the adaptive policy also requires repeatable full-model startups and generations on the M4 with acceptable quality and resource use. The Mac + NVIDIA test remains independent and experimental. There was no version change, tagging, publication or modification of the PC profiles.
