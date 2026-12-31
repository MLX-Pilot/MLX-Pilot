# Strata 0.2.32 and 0.2.37 on the RTX 5070

[Português (Brasil)](strata-0.2.37-rtx5070.pt-BR.md) · [Independent CUDA protocol](integration/rtx5070-synthetic.md)

**22 December 2026 · Windows 11 Pro 26100 · RTX 5070 12 GB, WDDM 621.01 · i5-11400F · 32 GiB RAM**

The recommendation at the time was to keep 0.2.32 for this profile. Stock Strata 0.2.37 failed on the first long prompt with Pilot's weights under both MTP 3 and DFlash 2. Disabling layer-major prefill cut time to first token by about three seconds. Generation slowed on long prompts. See the [later revalidation](integration/rtx5070-revalidation.md) for results with full expert residency.

Strata [reported](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) 1,431.2 prefill and 111.5 generation tokens/s with Compact-v3 and PLE-Q8_0 on the CLI. This loopback test used the installed Qwen4-35B-A3B GSQ-RCO Q3_K and PLE-Q8_0 to isolate version changes with the Pilot files.

## Stock settings

| Drafting | Strata 0.2.32 | Strata 0.2.37 on long-0 |
| --- | --- | --- |
| MTP 3 | Completed 10 requests | CUDA error in `prefill fused experts: group_bounds`. Process exited with code 1 |
| DFlash 2 | Completed 10 requests | CUDA error in `the PLE rows' upload failed`. Request interrupted |

Both 0.2.37 attempts completed warm-up and the first short request. During the 2,774-token long-0 input, logs showed layer-major pp-pool prefill and a null expert address before the memory access error. [Issue 10701](https://github.com/Niko1221/Strata/issues/10701) describes a similar failure elsewhere. Tests stopped at B1. No speed ratio is valid for stock settings.

## Diagnostic with `STRATA_PREFILL_LAYER_MAJOR=0`

Both arms received the same temporary override. The main profile used MTP 3 with low reasoning. The first visible answer arrived **3.27 seconds earlier** on 0.2.37 for low-effort lookups. Both versions passed six lookups. For 128-token long responses with reasoning off, slower generation offset part of the prefill gain. Total time fell from 12.38 to 10.19 seconds.

### MTP 3

| Median metric | 0.2.32 | 0.2.37 | Change |
|---|---:|---:|---:|
| Long · prefill (tokens/s) | 284.20 | 412.85 | +45.3% |
| Long · generation (tokens/s) | 54.15 | 37.50 | −30.7% |
| Long · first token (s) | 9.86 | 6.86 | −30.4% |
| Long · total (s) | 12.38 | 10.19 | −17.6% |
| Short · first token (s) | 1.62 | 1.45 | −10.4% |
| Short · total (s) | 4.27 | 4.30 | +0.8% |
| Low effort lookup · first visible text (s) | 10.02 | 6.75 | −32.7% |

Long TTFT fell from 10.41 to 6.11 s and from 9.85 to 6.94 s across the pairs. Generation fell from 48.3 to 38.3 and from 58.3 to 35.6 tokens/s.

### DFlash 2

| Median metric | 0.2.32 | 0.2.37 | Change |
|---|---:|---:|---:|
| Long · prefill (tokens/s) | 353.90 | 562.45 | +58.9% |
| Long · generation (tokens/s) | 61.85 | 46.65 | −24.6% |
| Long · first token (s) | 8.00 | 5.04 | −36.9% |
| Long · total (s) | 10.26 | 7.77 | −24.3% |
| Short · first token (s) | 0.93 | 1.15 | +23.9% |
| Short · total (s) | 3.16 | 3.28 | +3.6% |
| Low effort lookup · first visible text (s) | 7.79 | 5.57 | −28.5% |

Long TTFT fell from 7.32 to 5.06 s and from 8.30 to 4.78 s. Generation fell from 64.3 to 45.5 and from 60.5 to 48.7 tokens/s. Both versions passed six lookups. Short requests took longer to start.

### Limits

The [80 CSV requests](benchmarks/strata-rtx5070-2026-12-22/amostras.csv) include eight warm-ups and 72 measurements with no token reuse. Long inputs spanned 2,774–2,868 tokens. Initial free RAM ranged from 12.9 to 13.6 GiB for MTP and 14.0 to 15.2 GiB for DFlash 2. Both engines read experts from disk. Expert RAM ranged from 1,901 to 4,436 MiB. Automatic initial PCIe share varied from 0.30 to 0.50.

Compare versions within each series. Available memory confounds comparisons across drafting methods. These measurements cannot isolate a kernel effect or predict duration gains beyond 128 tokens. Before investing in a custom kernel, repeat with an engine that completes stock long inputs and enough RAM to reduce disk reads.

## Protocol

Each series used separate sequential processes in A1 → B1 → B2 → A2 order. A used 0.2.32 with Control 0.1.82 and engine 0.1.81. B used 0.2.37 with Control and engine 0.1.89. Both used prebuilt CUDA 13 binaries. The [launcher](../scripts/muse-rtx5070/qwen/session.ps1) reused the prepared profile, tokenizer, template, trunk, PLE and auxiliary vocabulary. Saved app settings stayed intact.

- One sequence, temperature zero, context 4,096, INT8 KV, prefill 1,024, VRAM reserve 1,024 MiB, conversation cache off and automatic expert cache. The engine could adjust RAM, VRAM, PCIe and file use.
- MTP window 3 at minimum probability 0.5. A separate series used DFlash 2 Q4_0-selq4, window 6, confidence 0.35, block input and fallback off.
- The [plan](../scripts/muse-rtx5070/qwen/strata_report.py) reused the [fleet suite](../scripts/muse-rtx5070/mac/suite.json). Exclude 48-token warm-up. Alternate three short and three 94-record long inputs with reasoning off and 128 generated tokens. Then ask for vehicle 044 mileage in three fleets with low reasoning and a 512-token limit. Require exact numbers and normal completion.
- Prefill and generation are native rates. TTFT ends at the first text or reasoning fragment. First visible answer ends at the first nonblank content. Missing answers make the group's visible median null. Loading stays separate.
- The report checks versions, order, restarts, arguments, files, prompt hashes, counts and zero cache reuse. Report medians per run and across six samples per group and version. Compute change as `100 × (B/A − 1)`. Negative latency changes mean less waiting. Three lookups give limited extraction and format coverage.

## Reproduction

The historical report tests require Python 3.10+. Use 3.11+ for the complete suite including the independent protocol. Rust tests cover SSE and external plans.

```powershell
python -m unittest discover -s scripts/muse-rtx5070/qwen -v
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
```

From the repository root use PowerShell 7.2+, the [Rust client](../scripts/muse-rtx5070/runner/README.md) with external plans, a prepared 4K profile and no active inference server. Verify hashes before extracting these two release packages to an isolated directory.

| Release archive 0.2.37 | SHA-256 |
|---|---|
| `strata-control-0.1.89-windows-x86_64.zip` | `602ee382f29b16cde739b5c5712222337a727c2994481b2fdb2a993a894f128a` |
| `strata-q4-lite-0.1.89-windows-x86_64-cuda-cuda13.tar.gz` | `2999584688b54ecb7e81c8f01ee14d7dff57bb29b8242387721cb6ae6c0976cf` |

Under `output/strata-0.2.37` place the ZIP contents in `control-v0.2.37/`, the engine in `components-v0.2.37/shapes/q4_lite/engine/0.1.89-windows-x86_64-cuda-cuda13/` and the feed and signature in `feed-v0.2.37/`. The server runs offline. Use fresh directories for each series.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
$dir = Join-Path $PWD 'output/strata-0.2.37'
$test = './scripts/muse-rtx5070/qwen/compare-strata.ps1'
& $test -Strata037Root $dir -OutputDir "$dir/mtp"
& $test -Strata037Root $dir -OutputDir "$dir/mtp-no-layer" -DisableLayerMajor
```

For DFlash 2 also supply `-DFlashPack` pointing to local `qwen4-35b-a3b-dflash2.q4_0-selq4.pack`. Choose new output directories. The launcher verifies SHA-256. The `-DisableLayerMajor` option sets the override only in the two temporary profiles. The stock test keeps release behavior.

Each session keeps session.json, engine.log and local JSONL responses. Only valid series produce summary.json. Recompute with `python scripts/muse-rtx5070/qwen/strata_report.py compare FOLDER`. Keep raw data outside Git.
