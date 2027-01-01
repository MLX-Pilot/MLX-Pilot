# Strata 0.2.37 prefill on the RTX 5070

[Português (Brasil)](rtx5070-prefill.pt-BR.md) · [Independent synthetic protocol](rtx5070-synthetic.md) · [Original report at v0.2.1](https://github.com/MLX-Pilot/MLX-Pilot/blob/04b0ad8c8508ba996a6ae66baeee15a0da262eb0/docs/integration/rtx5070-prefill.md)

**The 973.50 tok/s observation occurred once, on a process's first long request.** In the [27 December revalidation](rtx5070-revalidation.md), profile C reached 4,272.63 tok/s after short preparation and 4,535.21 after long preparation. The difference between the medians was −5.79%. The text set changed too. Restricting the comparison to three shared texts gives a warmed median of 4,392.47 tok/s across 12 observations and a gap of −2.73%.

Both campaigns ran the CUDA CLI directly with engine 0.1.89, Qwen4 GSQ-RCO Q3_K, context and prefill 4,096, MTP 4 at 0.65, W8A8, PCIe 0.55 and fetch 2. C1 and C2 identify separate processes on the outbound and return legs of A B C D D C B A. All four C processes held 11.77 GiB of experts in RAM. Decode read no expert files and long requests reused zero prefix tokens. Each generated 128 tokens.

| Preparation | Long requests | Median tok/s | Range | ≥ 4,000 tok/s |
| --- | ---: | ---: | ---: | ---: |
| F4 · one 41-token request | 6 | 4,272.63 | 973.50–4,748.67 | 5/6 |
| H24 · 13 requests | 24 | 4,535.21 | 4,289.47–4,882.48 | 24/24 |

## The first long request

F4/C1 spent **2,849.5 ms in native prefill** and 2,859.0 ms reaching the first token of `long-0`. Its next long request reached 4,587.04 tok/s. At the same position in F4/C2, `long-0` reached 4,170.17 tok/s. Input IDs matched across the four sessions, including repeats in H24.

| Phase | F4/C1 | F4/C2 | H24/C1 | H24/C2 |
| --- | ---: | ---: | ---: | ---: |
| Load to ready, s | 51.36 | 28.70 | 28.73 | 30.22 |
| Expert loading, GiB/s | 0.44 | 3.84 | 3.98 | 4.13 |
| Internal window warm-up, ms | 289 | 182 | 184 | 164 |
| 48 tokens in `warmup-0`, ms | 1,703.4 | 353.1 | 338.1 | 342.3 |
| First `long-0` position, one-based | 2 | 2 | 3 | 3 |
| First `long-0`, tok/s | 973.50 | 4,170.17 | 4,115.12 | 4,243.54 |

H24 counted the first `long-0` as preparation. Each log shows BF16/FP16 GEMM libraries warming at startup and the first fused INT8 expert activation on the first long input. A short request alone misses that path. F4/C1 was already slower during loading and short generation. These records cannot isolate kernel startup, competing load or OS caches. Two starts per campaign cannot establish how often the delay occurs.

## Physical repeat on 29 December 2026

At revision `010fb5f`, six fresh processes alternated policies in the order below. Of 150 requests, 72 were measured long inputs in the same sequence, 24 per policy. Preparation is the mean per process. Rates are request medians calculated before rounding. The RTX 5070 ran driver 621.01. All 11.77 GiB of experts stayed in RAM with no decode file reads or long prefix reuse. Peak temperature was 71 °C.

| Warm-up | Requests per start | Preparation | Median prefill, tok/s | Minimum, tok/s | Median TTFT |
| --- | ---: | ---: | ---: | ---: | ---: |
| Short | 1 | 0.70 s | 4,916.92 | 4,620.25 | 669.36 ms |
| Reference | 13 | 13.98 s | 5,031.97 | 4,698.51 | 663.77 ms |
| Adaptive | 7 | 8.24 s | 4,933.71 | 4,558.75 | 673.86 ms |

Adaptive stabilized on its first check in both starts. The 0.34% gain over short cost an additional 7.55 s of preparation using unrounded times. Variation between adaptive starts exceeded the difference. Application defaults stayed unchanged.

Two separate starts repeated the nine F4/C requests to test the original position. Immediately after short warm-up, the first long requests reached **4,559.50 and 4,647.34 tok/s**. Loading took 30.52 and 27.59 s. The drop to 973.50 tok/s did not recur. Memory state, OS caches and initialization costs remain hypotheses. The machine was not rebooted between starts.

**Quality caveat.** F4/C passed four of six checks. Both starts selected 303 in `purchase`, which supplied only 11 of 12 required parts. The expected answer was 202. A third diagnostic start confirmed the output and stayed outside the medians. This purchase test did not compare policies. Speed alone cannot justify recommending the profile.

<details>
<summary>Native timings for recalculating medians</summary>

Each pair gives prefill milliseconds for C1 and C2. Compute `1,000 × (input − cache) / pp_ms` for each request and take the median without intermediate rounding. Each H24 text occurs once per block per process. Parentheses give request positions. Both campaigns share the first three texts.

| Text | Tokens | F4 | H24, block 1 | H24, block 2 |
| --- | ---: | ---: | ---: | ---: |
| `long-0` | 2,774 | (2) 2,849.5 / 665.2 | (21) 634.5 / 640.9 | (27) 641.3 / 638.0 |
| `records-1` | 3,760 | (3) 819.7 / 791.8 | (22) 790.8 / 776.5 | (28) 779.1 / 789.0 |
| `long-2` | 2,868 | (4) 670.7 / 671.8 | (18) 661.2 / 640.9 | (24) 649.9 / 660.8 |
| `long-1` | 2,774 | — | (15) 635.7 / 646.7 | (30) 626.5 / 644.9 |
| `records-2` | 3,760 | — | (16) 791.3 / 774.3 | (31) 818.2 / 784.1 |
| `records-3` | 3,760 | — | (19) 781.3 / 788.2 | (25) 777.4 / 770.1 |

The local `sessions.C1.requests` and `sessions.C2.requests` matched per-process files. Load rates and window warm-up came from `engine.log`. These SHA-256 values identify the private reports.

| Report | SHA-256 |
| --- | --- |
| `stage3-full-direct.json` | `4fd3ea471f263046ab961f6aa94f92ea38fb8db6d1ba781b24bb110e4c692bf6` |
| `stage3-full-hot24.json` | `1cd7f588e91d91e5bffb7e46044ba4cfc7ca9f8cd52b38a0474c7d564fc84670` |

</details>

## Reproducing the archived measurements

Run from the v0.2.1 root and keep output outside Git. Neither protocol applies the winning profile. Stable low throughput still means a slow run. For a new experiment without the private archive, use the [independent runner](rtx5070-synthetic.md).

### Direct Windows engine

The [historical replay](../../scripts/muse-rtx5070/qwen/prefill_direct.py) requires the 27 December lab. Patches exclude the 320 tokenized prompts, engines, weights and private scripts. Pass the original folder with `hot24.py`, `paired.py`, `trial.py`, `paired-F4` and `paired-H24` via `--harness`. The scripts depend on original machine paths. Use only trusted local copies. The replay checks pinned hashes before import.

The original checkout was in `output/strata-v020` with the lab in `temp/r2/direct`. Adjust the three variables for a different layout. Use an isolated copy of `models` and `strata` without links to the application. The local utility `Restaurar-QA.ps1 -Perfil direto` lists missing copies. With `-Restaurar` it checks hashes before restoring missing files only under `direct/weights`.

```powershell
$py = (Resolve-Path '../strata-0.2.37/control-v0.2.37/python/python.exe').Path
$lab = (Resolve-Path '../../temp/r2/direct').Path
$weights = Join-Path $lab 'weights'
$script = 'scripts/muse-rtx5070/qwen/prefill_direct.py'
& $py -X utf8 -B $script --harness $lab --check
if ($LASTEXITCODE) { throw 'Historical data check failed' }
# Check space and copies in the archived lab before restoring.
& ../../temp/r2/limpeza-nvme-20261227/Restaurar-QA.ps1 -Perfil direto
# If weights are missing, repeat with -Restaurar before continuing.
& $py -X utf8 -B $script --harness $lab --weights $weights --check
if ($LASTEXITCODE) { throw 'Audit failed' }
$out = Join-Path $HOME "strata-direct-$(Get-Date -Format yyyyMMdd-HHmmss)"
& $py -X utf8 -B $script --harness $lab --weights $weights --output $out
if ($LASTEXITCODE) { throw 'Incomplete run' }
Get-Content -LiteralPath "$out/summary.json"
```

The first audit recomputes the 6 F4, 24 H24 and 12 matching long samples. The second also checks the mirror inventory. Only a full run verifies all weight hashes and launches the engine. Admission requires 21,600 MiB free RAM, 27,000 MiB available commit, 10,500 MiB free VRAM, below 75 °C and no competing builds or engines. Supervision stops loading below 3,072 MiB RAM or commit or at 85 °C. Refusals yield no speed result.

On 29 December the local audit verified 16 files in an isolated copy. A second attempt was deferred before loading with 17,690 MiB RAM and 26,195 MiB commit available. The admitted repeat started with 21,959 and 30,975 MiB respectively. Guards stayed enabled.

The order is `short → reference → adaptive → adaptive → reference → short`. All processes use profile C and the same two final H24 blocks. Each policy yields 24 long requests across two processes. The first block starts with a short input then `hot1-long-1`. F4 placed `long-0` immediately after `warmup-0`. The replay controls block composition and differs from F4 at that position.

- Short uses the 41-token input alone.
- Reference uses all 13 original preparations including the last three queries.
- Adaptive checks after requests 7 and 10. Compare consecutive long prose and record pairs within each category. Stop when both faster rates are at most 5% above the slower ones. Otherwise complete 13 and record `cap`. Final queries stay outside stability checks.

Compare process `runs`, `warmup_ms`, `first_long_in_process`, first measured long, blocks, TTFT, decode, totals, temperature, slots and PCIe transfers. Check medians, minima and percentages against reference in `groups`. Audit `results.jsonl`, `engine.log` and `telemetry.jsonl`. Reject identity changes, prefix reuse, expert file reads or partial residency. Keep individual slow requests.

### Windows daemon with the current manual profile

This HTTP test uses the [calibration workload](../strata-calibracao-qwen4.md). Use Node 22, a dedicated daemon, stopped Strata v0.2.37 and a prepared explicit 4K text profile with MTP or DFlash2. Keep its options unchanged. Each command opens and closes its own session. Warm-up mode rejects `--apply`.

```powershell
$data = $env:MLX_PILOT_DATA_DIR
$model = 'qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$daemon = 'http://127.0.0.1:11435'
$series = Join-Path $HOME "strata-http-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Path $series -ErrorAction Stop | Out-Null
$i = 0
foreach ($policy in 'short','reference','adaptive','adaptive','reference','short') {
    $i++
    node scripts/strata-profile-bench.mjs --data $data --model $model --daemon $daemon --output "$series/$i-$policy" --warmup $policy
    if ($LASTEXITCODE) { throw "Failed policy $policy" }
}
```

Preparation begins with a 48-token response. Reference adds four cycles of three fixed long texts. Adaptive uses two to four cycles with at most 5% variation for **each text** across consecutive cycles. Every policy subsequently measures 12 replies of 128 tokens. Each `prefill.json` separates phases and records stop reason, hashes, native and client timings and numeric log signals. Match runtime identity, parameters, profile and input sequence. Inspect `issues`, including failure to stabilize, before interpreting medians. Keep HTTP and CLI rates separate.

### GPU-free regression tests

```sh
node --test scripts/strata*.test.mjs
python -B -m unittest discover -s scripts/muse-rtx5070/qwen
```
