# Local Qwen4 calibration in MLX Pilot

[Português (Brasil)](strata-calibracao-qwen4.pt-BR.md) · [Independent CUDA warm-up benchmark](integration/rtx5070-synthetic.md)

## In the app

Open **Inference engines**, select the Qwen4 GSQ-RCO Q3_K model prepared by Strata and check compatibility. Stop the Strata session and set time and memory limits. On Windows with CUDA 13 and an sm_120 GPU, choose [**Calibrate Strata · 4K**](plano-motores-de-inferencia.md#calibração-do-strata-em-4k) to compare profiles without a compiler. With a compatible CUDA kit, **Build and test** also compares the specialized kernel. Both options use private profiles and ask for confirmation before applying a recommendation. The desktop workflow requires neither Node.js nor npm. Strata uses its own Python interpreter for Control.

See the [engine report](resultado-motores-de-inferencia.md) for the app's criteria and results. The rest of this document preserves the original procedure for comparison with historical runs.

## Historical parameter calibration

The [command-line calibrator](../scripts/strata-profile-bench.mjs) compares Strata profiles through the same Rust daemon that serves chat. The goal is to reduce individual response times while preserving correct answers. The program works with local weights and installed engines. It changes only the prefill chunk size (`--prefill`) and the VRAM reserve (`--vram-reserve-mib`).

**Local result.** With the [saved RTX 5070 profile](#saved-profile-validation), three 60-item JSON lists reached medians of 193.9 tokens/s during generation and 189.0 tokens/s end to end. Portuguese prose was considerably slower. The reserve fell from 1,536 to 1,024 MiB. The model remained Q3_K with MTP.

Use the [inference benchmark suite](benchmark-inferencia.md) to compare other engines on the same prompts for quality, latency and memory use.

### Reproduce from the repository

The historical tools remain in the source tree. Recent installers and portable editions omit them. Use Node.js 22, the MLX Pilot daemon on loopback and Strata v0.2.37 in the stopped state. Close active chats and wait for downloads and builds to finish. Leave your usual apps open and keep their load stable throughout the comparison. Reserve the daemon for the test.

Prepare the model with a 4,096-token context, an existing manual profile (`drafting: "mtp"` or `drafting: "dflash2"`, `mtp: true`, `qwen4_mtp_mode: "on"`) and an available hardware identity. Specify the model path relative to the daemon's `models` folder. The tool recognizes the first weights file (`00001-of-00002.gguf`) of the four Qwen4 35B A3B GSQ-RCO K-quants. It preserves the selected drafting method. DFlash2 requires its official pack to be installed. This version was tested with Q3_K on the RTX 5070. For other families and modes see [drafting selection](strata-drafting.md).

Open PowerShell in the repository root. Set the data directory and port and choose a new writable output folder outside the app. The desktop logs its loopback address in `logs/desktop.log` and may use a dynamic port.

```powershell
$data = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$model = 'qwen4-35b-a3b-q3_k\Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$daemon = 'http://127.0.0.1:11435'
$out = Join-Path $HOME "qwen4-$(Get-Date -Format yyyyMMdd-HHmmss)"
node scripts/strata-profile-bench.mjs --data $data --model $model --daemon $daemon --output $out
Get-Content -LiteralPath "$out/selection.json"
```

By default the command only writes a report. To apply the winner, run the Node command with `--apply` and a fresh output directory. It repeats the measurements before saving. Each JSON file contains timings, counts, response hashes and scoring results. The selection report includes the daemon fingerprint and SHA-256 of the original profile. Keep these files local.

- At each start the script temporarily installs a trial profile and restores the original before sending prompts. It checks effective settings in the log and verifies engine generation, model, context, mode and machine identity. Keep other chats closed during the test.
- An exclusive `*.json.calibrating` copy supports recovery. Ctrl+C requests cancellation after the current operation. After a forced termination, stop Strata, confirm the calibrator has exited, compare the profile with this copy and restore the original if needed before removing the lock.
- When applying a profile, the script saves the original as `*.json.<first 16 SHA-256 digits>.bak` in the same `strata/profiles` folder. To roll back, stop the engine, verify the hash with `Get-FileHash` and restore the backup contents to the corresponding JSON file. The next startup reads the change. The script refuses to overwrite an existing backup.

## Decision criteria and limitations

Each cold engine start runs 20 sequential requests at zero temperature with reasoning disabled. The [probe](../scripts/strata-profile-probe.mjs) warms up once, repeats an English text three times with 64 output tokens, alternates five short and three long Portuguese inputs with 128 output tokens, then scores eight short questions. Long inputs contain about 2,800 tokens. Repeats are excluded from the decision. Evaluated inputs require zero reused tokens. A speed test that finishes before its output cap aborts the comparison.

The script tests chunk size in tokens and reserve in MiB at 4,096/1,024, 1,024/1,536, 1,024/1,024, 512/1,024, 256/1,024 and automatic/1,024. The current configuration runs first. The [total time and generation rule](plano-motores-de-inferencia.md#calibração-do-strata-em-4k) combines short and long medians. Candidates must also preserve every correct baseline answer. The best eligible profile runs again before a fresh baseline in reverse order. If it fails to win again, the original profile stays active.

[Strata's generation rate](https://github.com/Niko1221/Strata/blob/v0.2.32/terminal/serve/server_parts/core.py#L360-L394) divides output tokens by engine decode time in seconds. The client measures time to first visible text (TTFT) and total duration from request submission, excluding engine startup. The [NVIDIA metrics guide](https://docs.nvidia.com/nim/benchmarking/llm/metrics) distinguishes these quantities. Aggregate throughput across chats is another metric. To reproduce a third-party result, record weight hashes, versions, exact prompt, input and output token counts, reused history, parallelism, sampling, reasoning settings and timer definition.

## Measurements on the 12 GB RTX 5070

The Windows test host had a Core i5-11400F, 32 GiB RAM, driver 621.01 and PCIe 4.0 x16 with measured GPU-bound bandwidth of about 26 GB/s. It used [ISTA-DASLab GSQ-RCO Q3_K](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) weights, the default PLE table, INT8 KV cache, a 4,096-token context and one sequence at a time. The local Rust daemon served the portable edition's data. There were no image requests, hidden reasoning or parallel requests. The user's other applications stayed open.

### Seven daemon starts

Strata v0.2.32 used CUDA 13 `strata.exe` 0.1.81 with up to three MTP tokens. Rows show median rates in tokens/s, plus TTFT and total duration for a 128-token response to a long input. The final column is peak board-wide VRAM sampled via NVML every 400 ms. The repeated case generated 64 tokens and reused 36 of the 41 input tokens.

| Chunk (tokens) / reserve (MiB) | Short | Long | Repeated | Long prefill | Long TTFT | Long total | VRAM (GiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1024 / 1536 initial | 74.5 | 81.5 | 79.0 | 389 | 7.16 s | 8.75 s | 10.49 |
| 1024 / 1024 | 97.3 | 95.9 | 154.8 | 461 | 6.09 s | 7.36 s | 11.22 |
| 512 / 1024 | 104.2 | 93.3 | 115.8 | 287 | 9.70 s | 11.39 s | 11.17 |
| 256 / 1024 | 79.3 | 75.9 | 88.3 | 134 | 20.79 s | 22.47 s | 11.18 |
| auto / 1024 | 90.2 | 82.9 | 158.5 | 807 | 3.58 s | 4.78 s | 11.14 |
| 1024 / 1024 confirmation | 68.8 | 79.3 | 105.2 | 335 | 8.58 s | 10.18 s | 11.11 |
| 1024 / 1536 control | 70.3 | 60.7 | 95.5 | 330 | 8.72 s | 10.82 s | 10.58 |

The 1024 / 1024 profile passed both comparisons. The geometric mean of speed ratios was 1.240 in screening and 1.131 in confirmation. In confirmation, short generation fell 2.1%, long generation rose 30.6% and short total time dropped from 2.63 s to 2.43 s. All starts answered the same seven of eight questions correctly. The Python question on `sum(range(2, 11, 3))` failed strict scoring. The probe preserved seven correct answers. This small sample cannot establish general accuracy. Generation on the first of the three long inputs slowed in both pairs despite the higher median.

The combined working sets of the daemon and its children peaked at 7.44 GiB in confirmation and 6.85 GiB in the control. Available physical RAM reached minima of 7.73 and 8.03 GiB respectively. The sum may double-count shared pages. A larger reserve left less GPU space for experts. The engine reported 25.4 and 48.4 GB of file reads in those runs, including loading and input processing. The counters do not measure physical NVMe traffic directly. External load varied while the hardware fingerprint stayed constant. Run-to-run differences prevent attributing all speed variation to the VRAM reserve.

### Direct engine screening

The first screen used native `--serve` with the Control tokenizer, one start per profile and 12 requests per start. In order, these were one warm-up, three repeats, five short inputs and three long ones. The categories matched the probe but followed a different order. Use the results to select hypotheses for daemon retesting.

| Change from baseline | Short | Long | Repeated |
|---|---:|---:|---:|
| MTP 3, chunk 1024, reserve 1536 | 89.4 | 96.2 | 114.5 |
| Fast PCIe | 84.3 | 77.5 | 150.6 |
| Reserve 1024 | 114.8 | 120.0 | 125.7 |
| Reserve 1024 and fast PCIe | 114.4 | 82.3 | 156.9 |
| Same with MTP 2 | 120.2 | 96.3 | 141.4 |
| Same with MTP 4 | 117.7 | 120.9 | 165.0 |
| Reserve 1024 and chunk 256 | 102.9 | 115.5 | 170.9 |
| Reserve 1024, 7 GiB RAM headroom and chunk 512 | 115.9 | 101.4 | 160.5 |
| Reserve 1024, 7 GiB headroom and automatic chunk | 114.4 | 141.9 | 130.1 |
| Engine 0.1.84, reserve 1024, 7 GiB headroom and chunk 512 | 113.7 | 150.3 | 122.7 |
| Same with `STRATA_KQP_CUDA_FAST=1` | 123.8 | 131.3 | 150.0 |

The [fast PCIe test](https://github.com/Niko1221/Strata/pull/8859) set `STRATA_PCIE_FAST_LINK=1`. The experimental RAM profile used `STRATA_RESIDENT_HEADROOM_GIB=7` with `STRATA_RAM_KEEP_GIB=7`. All native tests disabled waiting for memory at startup. [Strata v0.2.34](https://github.com/Niko1221/Strata/releases/tag/v0.2.34) ran in an isolated directory using the verified official package. Prefill logs still showed 40 FP16 layers. The flag alone cannot establish INT8 kernel execution or explain generation differences.

### MTP and DFlash2

A separate native series used engine 0.1.81, automatic chunk size, a 1,024 MiB reserve, 7 GiB RAM headroom and 58 requests per mode. [RadixArk DFlash2](https://huggingface.co/RadixArk/Qwen4-35B-A3B-Dflash2) used the Q4_0 pack with a Q4 selector, window 6, confidence 0.35, block input and fallback disabled. Both methods used the same vocabulary subset. The engine log confirmed drafter activation. Strict scoring requires the entire answer in the requested format even when the final calculation is correct.

| Mode | Short (5) | Long (5) | Repeated (3) | Code, prose and JSON (5 × 256) | Exact match | Single choice |
|---|---:|---:|---:|---:|---:|---:|
| MTP | 99.5 | 99.4 | 111.8 | 101.5 | 6/24 | 4/12 |
| DFlash2 | 119.3 | 141.5 | 148.1 | 127.2 | 5/24 | 4/12 |

Each mode also produced three open responses and one warm-up. Available RAM affected file reads even between these two processes. A single trial per mode cannot isolate the drafter's effect.

- On the flow-rate question, DFlash2 generated 508 tokens at 215.4 tokens/s and arrived at 270 minutes. It added explanations when the request required the number alone.
- On the schedule question, DFlash2 generated 245 tokens at 224.4 tokens/s and answered 11:02. The first simultaneous departure after 11:00 was 11:38. MTP found the right time with additional explanations. Neither earned the format point.
- On the budget question, MTP returned items B, D and E with 17 points. DFlash2 returned B, C and D with 20 points and lost a correct answer. Review both content and instruction following before promoting a profile.

### Results in MLX Pilot Chat

The second daemon series used three fresh starts in the order shown below. DFlash2 automatically selected Control's 62,102-token Latin vocabulary. The direct series above used 106,299 tokens. After the usual 20 requests per start, we repeated the three calculations and asked for Python code, a Portuguese explanation of polar auroras and a JSON product list. Rates are generation tokens/s. The last three columns show single measurements with a 1,024-token cap and no input cache.

| Profile with 1024 MiB reserve | Short | Long | Long total | Python | Portuguese | JSON |
|---|---:|---:|---:|---:|---:|---:|
| DFlash2, auto, 7 GiB headroom | 98.8 | 99.0 | 4.55 s | 164.4 | 131.6 | 199.6 |
| MTP, auto, 7 GiB headroom | 97.8 | 101.7 | 4.67 s | 109.2 | 111.0 | 166.7 |
| MTP, chunk 1024, default headroom | 99.7 | 92.2 | 8.95 s | 82.3 | 107.1 | 159.7 |

All profiles passed the same seven probe questions. Combined generation gains of 3.2% and 4.0% over the final row fell below the 5% threshold. Automatic chunking reduced document prefill time. This series varied RAM headroom alongside chunk size. The seven-start screen also showed lower TTFT with automatic chunking alone.

DFlash2's first JSON run generated 1,024 tokens in 5.506 s end to end, or 186.0 tokens/s including the initial wait. The cap interrupted item 26. Python hit the limit in all three runs. The Portuguese texts ended at 968, 950 and 1,008 tokens respectively. The schedule answer varied even between runs of the same method. Through the API, DFlash2 answered 11:38 at 228.2 tokens/s and automatic-chunk MTP answered 11:02 at 112.1 tokens/s. Record correctness and generation speed separately.

### Complete responses and order effects

The third series reversed the automatic profiles, running MTP first and DFlash2 second. Each answered the 20-request probe, 24 strictly scored problems, 12 single-choice questions and three long tasks. The same Python and Portuguese prompts retained their 1,024-token limits. To allow completion of the product list we raised only the JSON cap to 3,072. The context remained 4,096. None of the six long generations reused input tokens.

| Mode | Short | Long | Python | Portuguese | JSON (tokens/s) | End-to-end JSON | Time for 60 items |
|---|---:|---:|---:|---:|---:|---:|---:|
| MTP | 95.5 | 84.4 | 129.5 | 119.6 | 192.7 | 185.5 | 12.836 s |
| DFlash2 | 85.3 | 89.2 | 119.7 | 111.4 | 198.3 | 190.9 | 13.060 s |

MTP generated 2,381 tokens and accepted 1,412 of 1,651 drafts. DFlash2 generated 2,493 tokens and accepted 1,689 of 2,587. After removing any surrounding Markdown fence, both produced valid 60-item lists with distinct identifiers and names and the four expected fields and types. MTP finished sooner because it wrote fewer tokens. Python and prose hit the cap in this run. Acceptance also depends on the speculative window size, so a higher fraction does not guarantee faster generation.

MTP and DFlash2 scored 5/24 each on strict answers, 4/12 and 5/12 on single choice, and the same 7/8 on the probe. Both found the right time and missed the budget allocation. Reversing the order also reversed which method was faster in code and prose. Experts occupied 5.78 and 5.79 GiB in RAM respectively, compared with 6.23 and 6.32 GiB in the preceding series with 7 GiB headroom. The observations support a target of 180 tokens/s on structured output. They cannot support a general chat speed guarantee.

<a id="validação-do-perfil-salvo"></a>

### Saved profile validation

On the final start the daemon read the portable edition's active profile without temporary edits. The log confirmed MTP window 3, `--prefill 1024` and `--vram-reserve-mib 1024`. After the probe, we ran three product prompt variants with a 3,072-token cap. For the second and third variants we prefixed the text with `Papelaria.` and `Ferramentas.` respectively, each followed by a space. The single session was already warm. All three requests recorded zero cached input tokens and passed structure, type and uniqueness checks for 60 items.

| List | Generated tokens | MTP acceptance | TTFT | Duration | Generation (tokens/s) | End to end (tokens/s) |
|---|---:|---:|---:|---:|---:|---:|
| General | 2,469 | 86.5% | 269 ms | 12.596 s | 200.2 | 196.0 |
| Stationery | 2,585 | 83.5% | 360 ms | 13.680 s | 193.9 | 189.0 |
| Tools | 2,660 | 84.4% | 397 ms | 14.262 s | 191.7 | 186.5 |

The same start measured 89.0 tokens/s on short inputs, 108.1 on long ones and 164.0 on the repeat. Total VRAM peaked at 11.07 GiB. The combined working sets of the daemon and children reached 7.52 GiB and minimum available physical RAM was 7.63 GiB. These values describe this session's load. We did not measure the three lists with the original 1,536 MiB reserve. The absolute rate above 180 therefore cannot quantify the gain from the new reserve.

We kept Q3_K's built-in MTP. It completed all three lists above target and DFlash2 showed no stable advantage on the remaining tasks. We removed the auxiliary pack after testing. Across 26 starts there were 248 native and 359 daemon requests, including warm-ups, repeated questions and quality checks.

## Compare with another machine

The [Strata v0.2.32 release](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) reports 139.9 tokens/s at initial context and 186.5 with 16K tokens already present on a Windows RTX 5070 12 GB using Compact v2 on the main engine. A [public result above 200](https://www.youtube.com/watch?v=8xGuF8P0nAk) used UD-Q4_K_XL and 64 GB RAM. Another [RTX 5070 series with Basalt](https://github.com/ixmxvii-hash/qwen4-basalt-12gb-swarm) measured long-context code using NVFP4, which requires [different weights](https://github.com/jesdga95/basalt/blob/main/docs/models/qwen4-35b-a3b.md). These are useful for choosing tests but differ from the installed Q3_K setup. Reproducing a colleague's reported 180 tokens/s still requires the original command and prompt.

For a matched input on both machines, use PowerShell 7 with the variables from the beginning of the document and a new test file. This command warms up with the same text and repeats it. Inspect `warmup` and `samples` separately, including `cached_prompt_tokens`. Confirm `verified_drafting` matches the expected mode. For a fresh input after a different warm-up, use the calibration probe.

```powershell
$promptFile = Join-Path $env:TEMP ("qwen4-" + [guid]::NewGuid() + ".txt")
$texto = 'Liste em JSON 60 produtos diferentes com campos id, nome, estoque e preco. Não use abreviações nem reticências.'
Set-Content -LiteralPath $promptFile -Value $texto -NoNewline -Encoding utf8
node scripts/strata-hardware-smoke.mjs --daemon $daemon --model $model --context 4096 --drafting auto --prompt-file $promptFile --max-tokens 3072 --repeats 3
```

To reproduce the two other long-output cases, set the cap to 1,024 and use the exact prompts below. Total time includes prefill and transport to the client.

- `Write a Python module with detailed comments that implements a transaction ledger, a CSV importer, and unit tests. Write at least 500 words of code.`
- `Explique em português como se formam auroras polares. Use pelo menos 500 palavras e um exemplo de observação no hemisfério sul.`

## Reuse in MLX Pilot

1. **Identify the environment.** Use the [daemon fingerprint](../crates/daemon/src/strata_runtime/strata_drafting.rs). Include the test protocol version and original profile hash when reusing a selection. The current manual file remains tied to model path and context. Repeat measurements after moving to another machine.
2. **Filter candidates before loading.** Check modes compatible with the backend, weights, memory and installed components. Start with parameters supported by the existing engine. The [Strata calibrator](https://github.com/Niko1221/Strata/blob/v0.2.32/docs/DETAILS.md#tuning-for-your-pc---calibrate) offers more settings, including the split between PCIe and the CPU thread pool.
3. **Measure on target hardware.** Match inputs and warm-up and reverse the order for confirmation. Report short chat, documents, code and structured extraction separately. Record available RAM, resident expert counts and file reads to distinguish system load effects. [Drafting selection](strata-drafting.md) already compares those methods.
4. **Validate before publishing.** Restrict any proposed optimization, including AI-generated proposals, to an explicit parameter list. Require measurements, response tests and verification of the effective mode. Never run arbitrary generated code on a user's machine. A new kernel would need numerical parity, memory and latency tests with the same model, plus versioned packaging and rollback. This implementation selects runtime profiles and keeps a local backup.

To test selection without a GPU, run `node --test scripts/strata-drafting-score.test.mjs scripts/strata-profile-probe.test.mjs scripts/strata-profile-bench.test.mjs`.
