# Qwen4 memory protection on Mac mini M4

<a id="proteção-de-memória-do-qwen4-no-mac-mini-m4"></a>

[Português (Brasil)](omlx-adaptive-memory.pt-BR.md)

The `mxq-auto` mode is optional. Engine Builder calculates the budget and the lab applies the decision before starting oMLX. To assess the Mac without loading weights, compile the runner and run `memory_replay.py --live 3`. If the result is `defer`, wait for pressure to ease. Avoid consecutive model startup attempts.

<a id="alcance-e-ponto-de-partida"></a>

## Scope and starting point

On Apple Silicon, open Engine Builder and expand the experimental oMLX plan. The local `omlx_plan` action uses the 20 December reference inventory and two current samples. It shows the budget in GiB, estimated peak, resident weights, slots per layer, chunk, KV, context and reason for the decision. If startup is deferred, the reference row describes the initial preferences. Loading still requires authorization.

When the estimate fits, the interface displays a command for the private lab. Set `MAC` to the absolute path of `scripts/muse-rtx5070/mac` in this tree and run the command from the prepared lab. The `--omlx-plan` option transfers only the six preferences. The worker checks quantization, reads local weight headers and measures memory again. Server lifecycle management remains outside the UI, and the preview starts no inference processes and changes no defaults.

The work in [PR 84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) is incorporated through the chain `2268ce9 → 50465ab → e1e1723`. See the [Windows integration](integration/m4-engine-memory-handoff.md) and [paired protocol](integration/m4-paired-benchmarks.md).

The daemon in `crates/daemon/src/omlx.rs` is a client of an external server. The decision must happen in the process that creates the profile and materializes the weights. The covered path is `mac/replay.py → apple-qwen/serve.py → watch-mac --plan → mlx_engine_builder::omlx_memory::plan`. It applies only to text-only Qwen4-35B-A3B at 3 or 4 bits with memory-mapped PLE, one model and one request at a time. It leaves external servers, persistent profiles, system limits, CUDA, MTP, DFlash and the native MLX-LM loader unchanged.

<a id="o-que-ocorreu-em-20122026"></a>

## What happened on 20 December 2026

In the [HC3 campaign](benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md), one conventional startup with high effort and two chunked startups with reasoning off reached critical pressure before the first response. The monitor terminated the process with SIGTERM and exited with 42. The nine complete series used 62 chunks targeting up to 256 MiB each and produced 477 records including warm-ups.

All 12 started at pressure level 1. The critical cases reached 4 about 11–12 s after startup. There was little warning in the preceding interval and the swap-out page counter stayed flat. Successful series also reached 2. Sampling once per second cannot establish which allocation caused a failure. The fixed 18 GiB limit in oMLX 0.8.7 uses thresholds of 90% and 97% and bypasses dynamic adjustment based on VM state on this path. The watchdog reacts to global pressure. Neither alone guarantees headroom during materialization.

<a id="como-a-decisão-funciona"></a>

## How the decision works

1. The inventory reads the configuration, index and headers of all shards. It checks coverage, offsets, length and geometry. It separates PLE, other tensors and experts. Also use `files.py` to verify weight identity. PLE stays on SSD through `mmap`, but accessed pages still consume RAM.
2. `watch-mac --plan` reads two local samples at least 250 ms apart. It uses free and inactive pages, compressor usage, swap-outs, pressure and AGX. `--simulate` follows a separate path without signaling processes. Pressure other than 1, swap growth of at least 64 MiB or compressor growth of at least 256 MiB defers startup. Invalid samples halt planning.
3. The budget is the minimum of 97% of 18 GiB, 75% of physical RAM, the [Metal recommended working set](https://developer.apple.com/documentation/metal/mtldevice/recommendedmaxworkingsetsize) capped by a smaller positive `iogpu.wired_limit_mb` and reduced by maximum AGX usage, and the minimum sum of free and inactive memory minus 1 GiB. Without an AGX reading, deduct 1 GiB from the Metal limit. These caps apply to the same unified RAM. Adding RSS and AGX would count shared pages twice.
4. The estimated peak sums weights outside PLE and experts, the resident fraction of experts, KV, reserve and the larger of the chunk and the largest indivisible tensor. The [3-bit inventory](benchmarks/muse-qwen-m4/2026-12-20-qwen4/residencia.json) gives 14.31 GiB excluding PLE with all experts. At 4 bits this is 18.39 GiB with all experts or 14.17 GiB with 192. The largest tensors outside PLE measure 190,709,760 and 254,279,680 bytes, respectively. A tensor larger than the target occupies a chunk on its own.
5. The initial reserve is 1,408 MiB for prefill, linear state, allocator and PLE pages, plus 128 MiB with offload. At 8 MiB of swap-outs or 64 MiB of compressor growth, add 512 MiB and cap the automatic chunk at 128 MiB. At 32 or 128 MiB, respectively, use 64 MiB. The reserves and ranges are heuristics to validate on this M4. Inactive pages can take time to reclaim.
6. The planner favors more experts per layer. It tries 256, 232, 204, 192 and 160 at 3 bits, or 256, 192 and 160 at 4 bits. At each level it tries 256, 128 and 64 MiB chunks before sacrificing residency. The loader checks the 40 slot tables outside `model.parameters()`. Fewer slots may increase SSD reads and substantially reduce speed.
7. QSA KV uses 10 full layers, two K/V heads of dimension 256, an index of 128 BF16 values and three 64-bit coordinates per layer. This amounts to 23,280 bytes per token in BF16, about 90.94 MiB at 4,096 tokens. The window rounds up to blocks of 256. In affine8/4, nine layers use groups of 64 with scale and bias, and the last stays in BF16. The index and positions are preserved. The estimate per token drops to 14,640 or 10,032 bytes. The [KV history](benchmarks/muse-qwen-m4/2026-12-20-qwen4/README.md) shows a slowdown at 4K. Automatic mode retains BF16 at 4K. It considers affine8 only for larger windows with `--allow-kv8` when this preserves more experts or makes a fixed choice feasible. It never selects affine4 on its own.

Manual mode keeps `--resident` rounded to whole slots, `--profile experts` with a default of 0.75, `--profile kv4` or `kv8`, `--context` between 4,096 and 32,768 and `--chunk-mib` of 64, 128 or 256. `--chunked-load` fixes the size at 256. An incompatible request fails or is deferred. The policy preserves the context, reasoning effort, model and response limit.

The KV budget covers the full sequence. In oMLX 0.8.7, `validate_context_window` checks only the input. The adaptive worker validates `tokens after templating + max_tokens ≤ min(planned window, effective oMLX window)`. Reasoning already consumes part of `max_tokens`. The early chat check runs before streaming headers. The scheduler checks final IDs before queuing any generation, including direct calls. An overrun rejects the request without truncation. For each successful scheduler check, `Q4_CONTEXT` records only the counts and window. The 477 campaign requests reserved at most 4,067 tokens in total per request.

Since `/health` can respond before the first load, the loader revalidates inventory and admission with new samples before the first chunk, including when it starts with experts. It keeps the approved configuration and applies the lower of the two admission caps. If the new estimated peak exceeds the cap, loading stops. For automatic chunks it accepts reductions and never increases the original value. A manually fixed size stays fixed. The scheduler rejects mismatches between the admitted KV and the configuration actually enabled, including silent fallback to native KV. The worker checks the oMLX version and nine module hashes used in the [lab revision](https://github.com/jundot/omlx/tree/70b48f6a02321430db2276d0fd7d0454724db2a0). `Q4_STAGED` confirms loading only after the original routines run and records the effective cap, revalidated chunk, largest observed group and MLX peak. On acquisition cancellation, the worker signals even the load protected by EnginePool and waits for the original cleanup. A submission already in progress may finish. No new chunk is submitted after cancellation is detected.

Between chunks, the loader checks cancellation, MLX peak and pressure. At level 2 it halves the automatic chunk, waits 250 ms before the next reading and restores the size after three normal readings. On the third consecutive warning it suspends new submissions for up to two more seconds. Persistent, critical or unknown pressure or an excessive peak interrupts loading. There is no additional per-token polling. The independent Rust monitor and the 18 GiB limit remain active.

<a id="simulação-reproduzível-sem-pesos"></a>

## Reproducible simulation without weights

Run from the checkout root with stable Rust, Python 3.12 or newer and `MLX_ENGINE_KIT` unset. The runner uses its own `target/debug`.

```sh
unset MLX_ENGINE_KIT CARGO_TARGET_DIR
REPO="$PWD"
MAC="$REPO/scripts/muse-rtx5070/mac"
RUNNER="$MAC/../runner"
Q53="$MAC/q53"
APPLE="$MAC/apple-qwen"
HC3="$REPO/docs/benchmarks/muse-qwen-m4/2026-12-20-hc3-high"
cargo build --locked --manifest-path "$RUNNER/Cargo.toml" --bins
cargo test --locked -p mlx-engine-builder
cargo test --locked --manifest-path "$RUNNER/Cargo.toml"
cargo clippy --locked -p mlx-engine-builder --all-targets -- -D warnings
cargo clippy --locked --manifest-path "$RUNNER/Cargo.toml" --bin watch-mac -- -D warnings
python3 -B -m unittest discover -s "$APPLE" -p 'test_*.py'
python3 -B "$Q53/test_q53.py"
python3 -B "$Q53/test_high.py"
python3 -B "$Q53/test_paired.py"
python3 -B "$Q53/memory_replay.py"
"$RUNNER/target/debug/compare-muse" --validate-replay "$HC3/resultados.jsonl"
python3 -B docs/benchmarks/muse-qwen-m4/2026-12-24-strata-cache/verify.py
```

`memory_samples.json` contains only counters and relative times from three samples per startup. To check extraction against the original private file, use `python3 -B "$Q53/memory_samples.py" "$HISTORICO/q-runs" | cmp "$Q53/memory_samples.json" -`. Each attempt’s identity is checked against [execucoes.json](benchmarks/muse-qwen-m4/2026-12-20-hc3-high/execucoes.json).

| Observed outcome | Simulated decision using the first two samples | Cases |
|---|---|---:|
| Complete | 256 experts, 256 MiB chunks | 8 |
| Complete | 256 experts, 128 MiB chunks | 1 |
| Critical, chunked | 232 experts, 256 MiB chunks | 2 |
| Critical, conventional | Defer due to insufficient headroom | 1 |

The simulation uses the same 3-bit inventory, 4K window and BF16 KV, without giving the planner a label or outcome. The historical sampling interval is approximately 1 s after starting the server. Actual admission precedes the oMLX import and uses a shorter interval. Including the third reading, near 5 s, yields the same residency decisions. Subtracting 256 MiB from inactive pages also moves one of the nine complete series to 232. This is the set used to tune the policy. It provides neither a predicted failure rate nor evidence of speed gains in new runs.

<a id="validação-física-no-mac-mini-m4-de-24-gib"></a>

## Hardware validation on the 24 GiB Mac mini M4

In the same shell, check the host and simulate historical sizes with memory available now. These two planning commands require no oMLX.

```sh
sysctl -n hw.memsize kern.memorystatus_vm_pressure_level iogpu.wired_limit_mb
vm_stat
python3 -B "$Q53/memory_replay.py" --live 3
python3 -B "$Q53/memory_replay.py" --live 4
```

To test the hardware path with little RAM, use the lab’s oMLX environment even without the Qwen4 weights. The first command sends 96 MiB of synthetic tensors to Metal in two chunks with the watchdog and oMLX loaders. It exercises 256, 232 and 192 slots per layer. The expert descriptors are simulated. The second command checks the HC3 kernels with small inputs.

```sh
"${LAB:?Set LAB to the private directory containing oenv}/oenv/bin/python" -B "$APPLE/check_memory.py"
"$LAB/oenv/bin/python" -B "$APPLE/check_hc3.py"
```

On 26 December 2026, on the 24 GiB M4, all three processes preserved the verified values, with a largest chunk of 64 MiB and watchdog exit code 0. All 128 code checks and 32 HC3 combinations passed. These tests measure the loading path and small-scale numerical correctness. The interruption rate, latency and speed of the full Qwen4 require new startups with weights.

Exit code 75 indicates deferral. Proceed only when the desired profile has sufficient headroom. Use a private lab outside Git with no other servers running in parallel. For a new environment, follow only the oMLX section of the [installation guide](benchmarks/muse-qwen-m4/2026-12-19-replay/reproducao.md) and the [Qwen4 manifest](benchmarks/muse-qwen-m4/2026-12-20-qwen4/manifest.json). The target is oMLX 0.8.7 at `70b48f6a02321430db2276d0fd7d0454724db2a0`, MLX and MLX-Metal 0.32.5, MLX-VLM 0.8.1 and MLX-LM at `0d4d3d04f`. Loader module hashes are verified before hooks run. For missing weights, the separate command `python3 -B "$Q53/files.py" --download mlx3` downloads the full checkpoint. Use `mlx4` only for the 4-bit test.

```sh
cd "${LAB:?Set LAB to the private directory containing oenv and qmlx}"
umask 077
python3 -B "$Q53/files.py" mlx3
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile hc3-high --plan-only
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile hc3-high --plan-only --resident 1 --chunk-mib 128
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile base --plan-only --context 16384 --allow-kv8
```

Run one series at a time with a fresh suffix. The first command activates the watchdog and warms up immediately. The comparison uses the same inputs, effort and limits as the historical control and leaves earlier reports intact.

```sh
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-hc3-high:q53-room:m4a
python3 -B "$Q53/memory_compare.py" mxq-chunks-hc3-high-q53-room-a q-runs/mxq-auto-hc3-high-q53-room-m4a
```

After checking the result and pressure, validate the `off` case and, separately, the 4-bit quality profile.

```sh
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-hc3:q53-room:m4b
python3 -B "$Q53/memory_compare.py" mxq-chunks-hc3-q53-room-a q-runs/mxq-auto-hc3-q53-room-m4b
```

```sh
python3 -B "$Q53/files.py" mlx4
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx4 --profile experts --resident 0.75 --plan-only
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-bit4-experts:q53:m4c
oenv/bin/python -B "$APPLE/evidence.py" q-runs/mxq-auto-bit4-experts-q53-m4c
```

The last series fixes 192 slots. To allow automatic selection at 4 bits, use `mxq-auto-bit4:q53:m4d` in a separate attempt. To check the manual 256 MiB path with HC3, use `mxq-auto-chunks-hc3-high:q53-room:m4e`.

<a id="critérios-para-decidir-se-vale-ativar"></a>

### Criteria for deciding whether to enable the mode

- Inspect `meta.json`, `mem.jsonl` and the `Q4_MEMORY` and `Q4_STAGED` lines of `server.log`. Separate deferrals (`deferred`), loading errors and critical interruptions (`critical`, watchdog 42). The orchestrator returns 1 for any incomplete attempt. Keep these attempts in the denominator. Never force pressure to test the cutoff.
- Require 53 records, an active watchdog through completion, no level 4 pressure, PLE `mmap`, and slots and KV as planned. Check MLX peak, change in swap-outs, read volume, warm-up and time to first response. Keep raw logs private.
- Repeat on different days and under different desktop workloads with new suffixes. For HC3, `memory_compare.py` compares the medians of five short and five long inputs. It flags decode below 97% or TTFT and total time above 110% of the reference, following the regression thresholds in `bench.rs`. It also flags different responses, lost correct answers and additional truncations. A hash change requires content review. Compare alternating orders and the same residency level before attributing the difference to the control.
- Keep the mode optional until stability and performance are confirmed. To return to previous behavior, remove `auto` or `--adaptive-memory`. The temporary profile is discarded at the end of the attempt.
