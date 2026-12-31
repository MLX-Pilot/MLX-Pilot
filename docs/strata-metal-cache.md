# Strata startup cache on Apple Silicon

English · [Português (Brasil)](strata-metal-cache.pt-BR.md)

## Findings from December 20

[PR #84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) ran Control directly. In the [Q3_K probe without MTP](https://github.com/MLX-Pilot/MLX-Pilot/blob/2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869/docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4/strata.md), Metal engine 0.1.81 announced 1,500 slots. The [planner](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10710-L10724) applied the cap. In automatic mode, [profile-based packing](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10984-L11018) reused every free byte. All 40 × 256 experts fit within this second budget.

| Historical request | Effective cache | Subsequent arena | Time to API readiness | Short prompts | Peak swap above initial level |
|---|---|---|---|---|---|
| auto | 10,240 slots, 11.77 GiB | 11.31 GB | 67.029 s | 22.85 tok/s | 5,278.56 MiB |
| 64 | 94 slots, 0.11 GiB | 9.95 GB | 8.510 s | 22.50 tok/s | 0 MiB |

The initial fill took 32.4 s in automatic mode. Internal warm-up also varied, from 17.763 to 3.548 s, and initial swap usage differed. Each profile had one start. Hashes matched for all three measured responses. These timings come from the original engine.

## MLX-Pilot's decision

The [Rust planner](../crates/engine-builder/src/strata_metal.rs) serves the daemon and the PR's optional probe. It applies on macOS arm64 with unified memory, the Metal backend, the `qwen4exp_q4_lite` architecture, a ranked profile and a single `--expert-cache auto` option. The [daemon](../crates/daemon/src/strata_runtime.rs) resolves drafting first, recalculates the plan for every attempt and modifies only the temporary copy sent to the server. It retains the official Strata v0.2.32 feed, hashes and executables.

- Numeric values take precedence, including the original 64 in some `.strata` profiles. A manual value of 0 also stays in place. With a ranked profile, the engine interprets 0 as automatic. Use a positive integer for a fixed budget.
- The planner leaves custom `user_args`, edits that diverge from `args_written`, `memory_guard=false`, ambiguous cache settings, arena overrides and manual reserves untouched. The 512 MiB that Control generates for GGUF enters the calculation. CUDA pinning failure recovery on Windows remains separate.
- The single trunk's v3 `pack/native_experts.txt` index supplies bytes per expert for each layer. The parser limits the index to 64 KiB and checks cumulative offsets, total size, 40 layers and 256 experts per layer. Only file sizes enter the calculation for weights. Control's normal integrity verification still applies. An index or probe failure on an eligible profile stops startup with an error.
- The [engine frees copies before creating the arena](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2040-L2075). Startup cache and arena allocation occur in separate phases. The estimate treats physical RAM, [available memory estimated through Mach](../crates/hardware-fit/src/memory.rs) and the GPU's actual `recommendedMaxWorkingSetSize` as limits on the same memory. It takes the smallest of the Metal limit, RAM after system headroom and available memory less 2,560 MiB. Headroom follows the [arena planner](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L80-L123), with a minimum of 7 GB and a target of 15% of RAM, rising to 40% on systems with 64 GB or more.
- The projection subtracts the dense portion of the trunk and reserves of 512 + 256 MiB. It also subtracts 512 MiB for MTP and 1 GiB for vision when enabled. The window estimate adds 2 GiB of buffers, 10,240 bytes per context token for INT8 KV and about 1 MiB per prefill token. It keeps 1 GB of headroom under the GPU limit. In `direct` mode PLE costs 0.5 GB in the projection. For `mmap` or `ram`, it counts the greater of the file size and 192 × 160,003,584 bytes. In `ram` the file must also fit at startup. The policy preserves the selected mode.
- The [residency rule](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L37-L51) compares the trunk plus 12 GiB with the residency ceiling. For streaming, the estimated arena limits space for experts. The engine retains control of the actual arena, measures memory again and can adjust the fill. The daemon cannot predict the future resident set or the engine's file cache floor on large Macs.
- On Macs below 64 GB, the [engine sizes the streaming arena without consulting current available RAM](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L113-L125). When memory available to the window falls below the residency ceiling, the daemon raises system headroom via `STRATA_METAL_KEEP_FREE_GB` in the launch copy. It subtracts available window memory from physical RAM and rounds up to decimal GB. Users retain control over explicit cache or headroom values.
- On machines with up to 24 GiB, the automatic streaming window at every context size deducts 2 decimal GB from Mach availability before calculating the reserve. The [engine can commit pages before consulting the growth floor](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L144-L155). We account for the 2 GB portion of that floor in advance. The calculation already includes PLE. The startup cache's 2,560 MiB margin is separate. The [December 30 trial](integration/strata-m4-retomada.md) motivated this change. On a 24 GiB M4 with Q3_K and direct PLE, rounding the reserve raises the minimum 4K window threshold from 9,769,803,776 to 11,769,803,776 available bytes. A historical sample with 11,601,870,848 available bytes that previously admitted startup would now defer it. The margin still needs hardware confirmation at 4K and 8K.
- The observed arena may exceed the estimate. With the prompt matrix enabled, the [window requires at least 576 slots per class](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2107-L2117) and the [allocator enforces that floor per class](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L445-L460). In the Q3_K run, the four classes required at least 2,304 slots, about 3.01 GB. The `over_budget` check covers only the startup cache. The plan now reads the classes, includes their floor in the projection and defers automatic startup if the minimum window cannot fit. For the tested Q3_K with direct PLE, prefill 1,024, context 4,096 and an estimated 40 MiB of KV, the floor is 3,010,461,696 bytes and the estimated minimum window is 8,924,062,272 bytes. The ceiling deducts the reserve after rounding to decimal GB. The minimum window check uses up to 1,024 prefill tokens. It can underestimate buffers for larger prefill sizes and subsequent dynamic load.
- As an initial heuristic, the planner allocates half the routed fraction (8 of 256) of projected space, capped at the logical traffic for one token. It divides by the largest block aligned to 256 bytes and rounds down. The floor is equivalent to one layer of eight experts, provided it fits at startup. An additional cap limits the request to 1,500 units. If even the floor cannot fit at startup, the planner returns an error. The coefficients require hardware calibration.

With 24 GiB physical RAM, 17.3 GiB available, a 19.1 GB Metal limit, context 4,096, prefill 1,024, direct PLE and no MTP, the tests simulate **68 units for Q3_K** (121,438,208 bytes) and **91 for XXS** (123,002,880 bytes). A numeric request allocates `N × largest aligned block`. The engine can fit more than N smaller experts. Control generates prefill 4,096 in the daemon, while the PR procedure uses 1,024. Keep this setting constant within each comparison.

## Monitoring and response

[Daemon telemetry](../crates/daemon/src/strata_runtime/metal.rs) starts only on eligible launches with confirmed normal memory pressure. The server owns the monitor subscription. Collection ends on exit. Each second it records system pressure, the highest level observed, consecutive warnings, initial, current and peak swap and swap growth. Other apps affect these numbers. Engine observations use only the latest startup log segment with the requested cache. The log reports startup cache in GiB, arena plan and allocation in decimal GB, and resident memory and its cap. Actual KV allocation remains `unverified`.

During `starting`, the daemon interrupts automatic startup if pressure reaches 2 or 4, if it loses confirmation of normal pressure or if swap grows by at least 512 MiB. It checks again before publishing the profile. Memory refusal stops the QA or app process the daemon just launched without retrying. The `failed` message retains context, last observed phase, peak pressure and elapsed time. The `last_observed` field identifies the last log evidence without assigning a cause. External cancellation follows the normal shutdown path.

After `ready`, the `sampled` state indicates coverage of observable data. Insufficient evidence yields `unverified`. The daemon flags `degraded` for confirmed cache, arena or resident memory overages, three consecutive warnings or swap growth of at least 512 MiB. Pressure 4 triggers `critical`. The alert persists in that run's status without stopping the server or changing the profile. The next eligible start requires a fresh calculation and normal pressure. The engine still controls the floor, arena and KV.

See the [integration validation](integration/m4-engine-memory-handoff.md) and [ABBA pairs](integration/m4-paired-benchmarks.md).

## Tests without inference

Run from the MLX-Pilot root. On a Mac with Metal you can include the hardware identity test that is skipped by default.

```sh
cargo fmt --all -- --check
cargo clippy --locked -p mlx-engine-builder -p mlx-ollama-daemon --all-targets -- -D warnings
cargo test --locked -p mlx-engine-builder -p mlx-ollama-daemon
cargo test --locked -p mlx-ollama-daemon local_hardware_fingerprint -- --ignored
cargo build --locked -p mlx-ollama-daemon
node --test scripts/tests/strata-daemon.test.mjs scripts/strata-*.test.mjs
```

## Validate through the M4 daemon

In the first terminal, set `APP_MODELS_DIR` to the catalog with the first shard and PLE side by side. Choose an isolated settings directory and a free port. First use may download Control and the engine and prepare the trunk.

```sh
export APP_MODELS_DIR="/caminho/do/catalogo"
export APP_SETTINGS_PATH="$(mktemp -d)/settings.json"
APP_BIND_ADDR=127.0.0.1:11436 target/debug/mlx-ollama-daemon
```

In a second terminal, with Strata stopped, run from the same tree. Use the catalog-relative name. The script requests inference without MTP and stops the server when done.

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

The plan contains `requested_slots`, `budget_bytes`, `arena_keep_free_gb` and byte estimates. Headroom is null when the original window rule applies. The `footprint_cap_bytes` field limits the initial projection. The `window_limit_bytes` ceiling governs admission of the full streaming window, including the arena. The `metal_observed` field reports effective slots, initial GiB and arena GB, with a 0.005 GiB tolerance for log rounding. If the current startup record is missing, the observation remains unconfirmed and the check requires inspection. The `model_load_duration_ms` interval starts at server launch and ends at authenticated API readiness. The `elapsed_ms` interval also includes analysis, installation and preparation. For manual profiles, confirm in the log that the chosen value reached the engine.

## Replay the PR on the M4

This step uses the integration branch with PR #84 included. Follow the [isolated setup and hashes](https://github.com/MLX-Pilot/MLX-Pilot/blob/2268ce92d89b5c2f9f7e1a591f5ddefc37ec0869/docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4/strata.md#reprodução-isolada). The lab expects PLE in `ngram/` and checks the original binary. Run one series at a time in a folder without matching labels from earlier runs.

On December 24, two manual control attempts with default headroom reached critical pressure before the API was ready. To isolate the startup cache effect, the lab can enforce the same system headroom for both profiles with the `keepN` suffix. The example uses the 10 decimal GB from the comparison on this M4. The GSQ comparison of 64 units against `guarded` uses prefill 1,024, direct PLE and no MTP. Both arms require normal pressure, an automatic reserve of at most 10 GB and capacity for the paired window of 15,769,803,776 bytes plus 2 GB of extra headroom. This requires at least 17,769,803,776 available bytes on the 24 GiB M4. If a larger reserve is necessary, the lab defers loading with exit code 75. Never reduce headroom to finish a series. The first probe below measures the full automatic profile separately. Pressure depends on other processes. Monitor it on every run.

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

The `guarded` profile calls the daemon's planner. Both `c64` and `c1500` pass explicit values. The `auto` and unsuffixed historical profiles use the original behavior with a high risk of swapping. The `adaptive` suffix changes only prefill. The monitor follows the Metal process with `--serve` and stops it at critical pressure. Inspect each run before expanding the suite.

```sh
caffeinate -i python3 -B "$Q53/../replay.py" \
  strata-gsq-guarded-keep10:q53:a strata-gsq-c64-keep10:q53:a \
  strata-gsq-c64-keep10:q53:b strata-gsq-guarded-keep10:q53:b
python3 -B "$Q53/strata_cache_report.py" . --keep-free-gb 10 > comparacao-cache.json
```

The report checks every ID, prompt, limit and response hash, including warm-up. It cross-checks client, Control and engine metrics and verifies PLE mode, absence of MTP and the byte budget. Exit code 1 indicates different answers and 2 indicates invalid or missing data. Generation times exclude the first request of each start. Compare time to first text, warm-up, reads, pressure and swap change as well. Keep raw files outside Git. Use separate series and controls for XXS, MTP or `mmap`. The verifier above is specific to Q3_K without MTP in `direct` mode.
