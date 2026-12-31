# Local Qwen4 drafting selection

[Português (Brasil)](strata-drafting.pt-BR.md) · [Independent CUDA benchmark](integration/rtx5070-synthetic.md)

Before moving a model, review [text profile migration and validation on Windows and Mac M4](integration/strata-profile-move.md).

Open **Inference engines → Compare drafting · 8K** for a prepared Q3_K. Rust handles measurement, comparison and preferences. See [oMLX and native comparison](omlx-e-drafting-nativo.md) for procedures and limits. The Node tools below require a development checkout and are absent from the portable edition.

For prefill chunks and VRAM reserves with MTP enabled, see [Qwen4 profile calibration](strata-calibracao-qwen4.md). In the [8K test on RTX 5070](strata-performance-rtx5070.md#mtp-em-8k), MTP reduced Compact generation from 102.9 to 60.3 tokens/s at 512 tokens and from 102.4 to 66.5 at 2,048. Those observations feed a regression test. Each installation starts without a preferred winner.

## How the daemon chooses

1. For a manual Qwen4 35B A3B session set `drafting` to `off`, `mtp` or `dflash2` in `POST /runtime/strata/start`. Experiments use their own profile directories. Stop the server before changing mode, model or context.
2. Automatic starts honor managed profile controls including `mtp: false`, forced MTP and `user_args`. [Control setup](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/setup.py) writes `drafting: off` even for automatic MTP profiles. Use the API or preferences to disable drafting explicitly.
3. Without those controls, the daemon checks `drafting-overrides.json`, then the applied desktop preference (`desktop_benchmark`), then `drafting-benchmarks.json`. Both files live in the strata folder beside settings.json. Use `{"schema":1,"entries":{"<fingerprint>":"off"}}` with the 64-character hash from `drafting_decision.fingerprint`. An override of `auto` delegates to Control even with a saved measurement. Invalid overrides raise an error. The daemon ignores invalid benchmark caches.
4. Without an exact match Control keeps automatic selection. Omitting `drafting` reuses the current session. A new start with `drafting: auto` checks the policy. Other families retain their original behavior.

**Intel Arc (SYCL).** Control 0.1.89 chooses based on variant and GPU memory. To test DFlash2 with [the four GSQ-RCO K-quants](https://github.com/Niko1221/Strata/releases/tag/v0.2.37), install the local pack below and send `"drafting": "dflash2"` at startup. Use one GPU, one request at a time and disable Loop. Control checks engine support and VRAM. If the engine starts in another mode, the daemon stops it and reports the error. MLX Pilot cannot identify the Arc driver yet and skips fingerprint preferences and cached measurements there.

The fingerprint includes platform, CPU, total RAM, GPUs, CUDA driver or macOS build, pinned version and feed, engine reference, model, variant, neighboring GGUF and Strata files, recognized DFlash2 packs, requested context, KV, PLE, Loop, parallelism and `STRATA_PCIE_FAST_LINK=1` when enabled. [Qwen4 on Metal](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py) uses INT8 KV even without `--kv`. File identity uses path, size and modification time. Recalibrate after replacing components in place, changing external files or changing typical machine load. Missing GPU, driver or KV identity disables cache use.

The current identity covers prepared Q3_K files and recognizes Q8 and BF16 n-gram tables. Only manual overrides accept the previous key. The current key wins when both exist. Repeat benchmarks saved under older keys.

## Local validation

Run from the repository root with Rust and Node.js 22. The hardware test uses a dummy file in a temporary folder and requires CUDA with nvidia-smi or Metal.

```powershell
cargo fmt --all --check
cargo clippy --locked -p mlx-ollama-daemon --all-targets -- -D warnings
cargo test --locked -p mlx-ollama-daemon
cargo test --locked -p mlx-ollama-daemon local_hardware_fingerprint -- --ignored
cargo build --locked -p mlx-ollama-daemon
node --check scripts/strata-hardware-smoke.mjs
node --test scripts/strata-drafting-score.test.mjs scripts/tests/strata-daemon.test.mjs
git diff --check
```

## Measure on the RTX 5070

Start the compiled daemon with a configured catalog using `cargo run --locked -p mlx-ollama-daemon`. Use the actual port, which defaults to 11435. Stop active Strata sessions before calibration.

Prepare the model, PLE, tokenizer and matching MTP sidecar in the catalog. For DFlash2 use the official Qwen4 pack from [Control 0.1.89](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/drafting.py). The test looks for `qwen4-35b-a3b-dflash2.q4_0.pack` and `qwen4-35b-a3b-dflash2.q4_0-selq4.pack` in the dflash2 subfolder of Control's data root. For `--model <data>/models/...` this is `<data>/dflash2`. With no inferred root it uses `strata/data/dflash2`. Automatic DFlash2 calibration requires one CUDA GPU with compute capability 7.5 or later and the expected pack size. Control verifies compatibility and chooses the files. Leave drafting enabled because [turning off MTP also blocks DFlash2](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/serve/qwen4_kind.py).

Choose fixed prompts producing at least 512 and 2,048 tokens. To approximate the 8K report target 7,501 and 5,965 input tokens respectively, including template tokens. Close competing workloads and keep expert rankings comparable. Use a fresh output directory and catalog-relative ID.

```powershell
$base = 'http://127.0.0.1:11435'
$model = 'qwen4-35b-a3b/Qwen4-35B-A3B-Compact.strata'
$out = 'bench-5070-8192'
node scripts/strata-drafting-bench.mjs --daemon $base --model $model --context 8192 --repeats 5 --prompt-512 prompt512.txt --prompt-2048 prompt2048.txt --output $out
Get-Content "$out/score.json"
```

The [hardware smoke test](../scripts/strata-hardware-smoke.mjs) uses temperature zero, one warm-up and at least three observations per combination. Status records requested mode, source, effective mode and process generation. Finally, `GET /runtime/strata?verify_drafting=true` repeats the authenticated read of [engine.drafting and engine.gen](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/serve/server.py). Failures, restarts, fallback, short replies, context changes, mismatched hashes or missing counters invalidate the comparison. Without eligible hardware or a DFlash2 pack compare only off and MTP. If DFlash2 starts and fails, withhold the entire result.

Use the geometric mean of median ratios across the two lengths. Require at least 2% lower total time or at least 2% faster generation with at most 3% added total time. In each scenario allow up to 3% generation loss and 10% increases in median TTFT and total time. Choose the eligible mode with the largest total time reduction and break ties with generation speed. If none qualify, choose off. Validate warm-up and exclude it from medians. Raw data retains acceptance rate.

## Apply after review

By default the reports and score.json stay in the output folder. The following command rescores raw reports and atomically replaces a cache entry. Use trusted local reports only. If you set APP_SETTINGS_PATH, point to the active daemon directory.

```powershell
$root = "$HOME/.config/mlx-ollama-pilot/strata"
if ($env:APP_SETTINGS_PATH) { $root = Join-Path (Split-Path $env:APP_SETTINGS_PATH) 'strata' }
node scripts/strata-drafting-bench.mjs --from $out --cache "$root/drafting-benchmarks.json"
$body = @{model_id=$model; context_size=8192} | ConvertTo-Json
(Invoke-RestMethod -Method Post -Uri "$base/runtime/strata/start" -ContentType 'application/json' -Body $body).drafting_decision
```

Expect source `benchmark` if the profile is unchanged and no manual preference exists. To undo, remove only the matching entry and restart the model. Measure each context in a fresh folder. Calibration is optional and stays outside chat.
