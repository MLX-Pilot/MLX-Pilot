# Independent Strata CUDA prefill benchmark

[Português (Brasil)](rtx5070-synthetic.pt-BR.md) · [Historical results](rtx5070-prefill.md) · [Runner](../../scripts/muse-rtx5070/qwen/prefill_synthetic.py)

[The 31 December campaign](rtx5070-synthetic-20261231.md) completed 72 long synthetic requests and passed all 18 checks. The 72 long requests in [04b0ad8](https://github.com/MLX-Pilot/MLX-Pilot/blob/04b0ad8c8508ba996a6ae66baeee15a0da262eb0/docs/integration/rtx5070-prefill.md) used different inputs. Treat them as historical measurements. Neither the CPU plan nor the fake engine estimates throughput. Keep daemon HTTP, archived GEN and synthetic GEN results in separate series.

## Validate with Codex on Windows

Start in the patched v0.2.1 repository with PowerShell 7, 64-bit Python 3.11+ and Node 22 for the existing JS tests. Python uses only the standard library. If Windows resolves Python to the Store alias, set `$py` to the full path of Strata Control's bundled `python.exe` instead of the first assignment. The first block needs no model, network, CUDA or private scripts.

```powershell
$py = (Get-Command python -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$q = 'scripts/muse-rtx5070/qwen'
$script = "$q/prefill_synthetic.py"
& $py -X utf8 -B -m unittest discover -s $q
if ($LASTEXITCODE) { throw 'Python tests failed' }
node --test scripts/strata*.test.mjs scripts/inference*.test.mjs
if ($LASTEXITCODE) { throw 'Node tests failed' }
& $py -X utf8 -B $script --plan
if ($LASTEXITCODE) { throw 'Invalid workload' }
```

For a physical run, close builds and inference servers. Use the official [Strata v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) Windows x64 CUDA 13 q4_lite engine 0.1.89 with its DLLs, an RTX 5070 and `nvidia-smi`. Prepare Qwen4 35B A3B GSQ-RCO Q3_K with PLE Q8_0 and MTP block 40 using Strata. Set these environment variables in the same PowerShell session.

- `STRATA_CUDA_EXE` points to that trusted `strata.exe`.
- `STRATA_BENCH_WEIGHTS` points to a separate folder. Copy the 15 files listed in [the SHA-256 manifest](../../scripts/muse-rtx5070/qwen/prefill_assets.json) under their exact `models/` and `strata/` paths. Only `strata.exe` lives outside it. Use ordinary files, never links or a live data directory. Keep the installed app and its profile untouched. If hashes differ, stop and check the preparation version. The runner generates the uniform STRP ranking in each private output folder.

```powershell
$engine = (Resolve-Path -LiteralPath $env:STRATA_CUDA_EXE -ErrorAction Stop).Path
$weights = (Resolve-Path -LiteralPath $env:STRATA_BENCH_WEIGHTS -ErrorAction Stop).Path
& $py -X utf8 -B $script --check --engine $engine --weights $weights
if ($LASTEXITCODE) { throw 'Asset verification failed' }
& $py -X utf8 -B $script --probe
if ($LASTEXITCODE) { throw 'Admission refused' }
$out = Join-Path $HOME "strata-synthetic-$(Get-Date -Format yyyyMMdd-HHmmss)"
& $py -X utf8 -B $script --engine $engine --weights $weights --output $out
if ($LASTEXITCODE) { throw "Invalid or diagnostic run. Inspect $out" }
$r = Get-Content -Raw -LiteralPath "$out/summary.json" | ConvertFrom-Json
if ($r.evidence -ne 'measured-direct-cuda' -or !$r.quality_passed -or
    @($r.runs.PSObject.Properties).Count -ne 6) { throw 'Invalid evidence' }
foreach ($p in 'short','reference','adaptive') {
    if ($r.groups.$p.n -ne 24) { throw "Incomplete group $p" }
}
$r.groups | ConvertTo-Json -Depth 5
```

The check hashes every asset. The probe reads sensors and checks for competing processes. Only `--output` starts inference. Keep the new directory outside Git or in a directory ignored by every enclosing checkout. Logs can contain local paths. No downloads, generated code execution, profile writes or automatic tuning occur.

### Recover a missing copy

Check the installed data folder first. A prepared installation can already contain every file in the manifest. To fill an **existing isolated copy** on the same workstation, set `MLX_PILOT_DATA_DIR` to the installed data root and `STRATA_BENCH_WEIGHTS` to the private copy. Stop active preparation first. The four large files alone occupy 40,210,137,088 bytes. This block never overwrites an existing file. If interrupted, inspect the partial copy before retrying and repeat the full verification.

```powershell
$source = (Resolve-Path -LiteralPath $env:MLX_PILOT_DATA_DIR -ErrorAction Stop).Path
$dest = (Resolve-Path -LiteralPath $env:STRATA_BENCH_WEIGHTS -ErrorAction Stop).Path
if ($source -eq $dest) { throw 'Use a separate copy' }
$pins = Get-Content -Raw -LiteralPath "$q/prefill_assets.json" | ConvertFrom-Json
foreach ($name in $pins.PSObject.Properties.Name) {
    if ($name -eq 'strata.exe') { continue }
    $file = Join-Path $dest $name
    if (Test-Path -LiteralPath $file) { continue }
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    [IO.File]::Copy((Join-Path $source $name), $file, $false)
}
& $py -X utf8 -B $script --check --engine $env:STRATA_CUDA_EXE --weights $dest
if ($LASTEXITCODE) { throw 'Isolated copy is incomplete or incompatible' }
```

## Protocol v3

The purchase probe originally elicited `**Box 202**`. Version 2 requested three digits and still received `**202**` in some runs. Version 3 appends `Use plain text. Do not use Markdown or bold.` to all three quality prompts. The correct answers, exact-match rule and all warm-up and timed inputs remain unchanged. The combined SHA-256 of the warm-up and measurement lists is `2a599d1081b0c250c2d3839a35eae3a379cb92404b56bf8958e97c1f13ffaca2`. The native stream may report both `RESUME 0` and `REUSED 0`. Any nonzero reuse invalidates the run.

The plan SHA-256 is `f9f030b64e6250d9f7d9b47dafd2b53c2b4a0616137ff9ade3c07c8561dc661c`. The generator assembles Qwen4 IDs directly from fixed English fragments, ASCII digits, line breaks and chat delimiters with thinking closed. A deterministic sequence varies the records. The 4,096-token context includes the reply. Profile C uses prefill 4,096, INT8 KV, W8A8, MTP 4 at 0.65, PCIe 0.55, fetch 2, greedy sampling, seed 42, no conversation cache and automatic expert slots.

Each process starts from scratch. Run **short → reference → adaptive → adaptive → reference → short**. This balances order across two starts per policy. OS caches can persist.

| Policy | Preparation before the common blocks |
| --- | --- |
| short | One 41-token input and 48 generated tokens. |
| reference | The initial request, three cycles of short, prose and records, then three short requests. Total 13. |
| adaptive | Check after 7 and 10. For both prose and records, the faster of the last two rates must be at most 1.05 times the slower. Otherwise finish all 13 and report `cap`. |

Each of two blocks contains three short requests, three prose inputs of 2,774, 2,774 and 2,868 tokens, and three 3,760-token record inputs. Block two rotates the order. Each reply must reach 128 tokens. The comparison includes all 12 long requests per process, 24 per policy, 72 overall. Keep slow samples. Timing excludes preparation, short inputs and the three final checks in **each** process. The synthetic request count varies with adaptive stopping.

A separate quality check requires a normal stop and the exact number, allowing surrounding spaces or newlines. Purchase must select 202, since 303 has only 11 of 12 required parts. Addition must yield 85 and blue-code lookup 852. A wrong answer makes the whole comparison diagnostic and returns a nonzero exit status. These probes do not establish general model quality.

## Admission and audit

Every start requires at least 21,600 MiB free RAM, 27,000 MiB available commit, 10,500 MiB free VRAM, temperature below 75 °C and no detected competing build or engine. The watchdog samples throughout loading and generation, waiting 0.5 s between readings. It kills only its own child below 3,072 MiB free RAM or commit, at 85 °C, on lost telemetry, GPU or driver change, or timeout (180 s to READY, 90 s per request). These are protocol thresholds. They cannot guarantee hardware safety. Keep the machine under supervision.

- `plan.json` records IDs, SHA-256, flags, environment overrides and assets. Each process has `results.jsonl`, `engine.log` and `telemetry.jsonl`. Compare slots, borrowed slots, PCIe offload counts, temperatures, power and memory headroom. Slot counts can vary with free VRAM.
- `summary.json` is written after six completed runs. Check `quality_passed`, stopping reasons, load time, warm-up cost, first long in process versus first measured long, per-block medians and policy minima. A capped run never proved stability. Two starts cannot establish a rare-event frequency.
- Native prefill is `1000 × (input − reused) / pp_ms`. Decode is `1000 × generated / tg_ms`. Client TTFT ends at the first T line, excluding PP progress. Total ends at DONE. Compute medians before rounding. Relative change is `100 × (median / reference_median − 1)`. Report warm-up as the mean of per-process totals.
- Reject partial transcripts, missing MTP or fused kernels, partial residency (11.77 GiB required), file reads, prefix reuse or counter mismatches. Failed runs may leave diagnostics. Never pool incomplete folders or substitute simulated rates for measurements.
