# Experimental Qwen4 editing in MLX Pilot

<a id="edição-experimental-do-qwen4-no-mlx-pilot"></a>

[Português (Brasil)](README.pt-BR.md)

[Results with low reasoning effort](../../docs/qwen4-wsp-low-rtx5070.md) · [First round with reasoning off](../../docs/qwen4-wsp-rtx5070.md)

The lab tests whether a small weight edit improves data selection and ordering in Pilot’s Qwen4-35B-A3B GSQ-RCO Q3_K. Measurements run on Windows with the prepared Strata 0.2.32 installation, CUDA engine 0.1.81, MTP 3, a 4,096-token context, int8 KV and temperature zero. The first round used `off`. The second uses `low` for both the original and the variants.

<a id="comparar-os-níveis-do-qwen4-original"></a>

## Compare reasoning levels on the original Qwen4

[RTX 5070 results](../../docs/qwen4-niveis-raciocinio-rtx5070.md). The comparison reuses the original Low run from `run02` and runs Off, High and Extra High on the installed weights. It creates no copy of the model. Use PowerShell 7.4+, Rust, the Strata installation above and an idle GPU. Preserve the executable in `target/debug` used by the reference campaign because the verifier checks its hash.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target/qwen-effort'
$env:PYTHONUTF8 = '1'
$env:OPENBLAS_NUM_THREADS = '1'
$py = "$env:MLX_PILOT_DATA_DIR\strata\control-v0.2.32\python\python.exe"
$manifest = 'scripts/muse-rtx5070/runner/Cargo.toml'
cargo test --locked --offline --manifest-path $manifest
cargo build --locked --offline --manifest-path $manifest
& $py -B -m unittest discover -s scripts/qwen4-wsp
$dest = 'output/qwen4-wsp/novos-niveis'
& $py -B -u scripts/qwen4-wsp/levels.py $dest all
& $py -B scripts/qwen4-wsp/level_report.py $dest output/qwen4-wsp/run02
```

Use a new destination. You can also run `core`, `speed` and `extra` separately in the same destination. The comparison tool checks the profile, identifiers, question text by SHA-256 and limits of each protocol. When context runs out, it repeats only the requests with `finish=length`, doubling the window up to 65,536. If context is still insufficient, it stops the campaign and flags the unresolved issue. The report uses only the completed attempt, preserves earlier records and generates `comparison.json` and `comparacao.html`. Energy appears only if there is a separate capture of the NVML counter in `core-4096/energy.csv` with columns `level`, `completed` and `millijoules`. Instantaneous power CSVs from `nvidia-smi` serve only for monitoring.

<a id="reproduzir-a-edição-de-pesos"></a>

## Reproduce the weight edit

Use the local installation from the [19 December comparison](../../docs/muse-glimmer-vs-qwen4-rtx5070.md), Rust, PowerShell 7.4+ and Control’s Python with NumPy. Reproducing the first round also requires Muse Glimmer 1.5 IQ2_XXS and the CUDA b13514 server in `output/glimmer15/llama`. The launcher verifies hashes. The lab downloads no models. Reserve the GPU and about 18 GB of free space for `low`, or 35 GB for the first round with possible export. Close inference sessions before running.

From the repository root, check the tests without putting a load on the GPU. The build below is for a new campaign. It replaces the client in `target/debug`, which may invalidate verification of previous campaigns. To compare reasoning levels, use the commands in the previous section.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
$env:PYTHONUTF8 = '1'
$env:OPENBLAS_NUM_THREADS = '1'
$py = "$env:MLX_PILOT_DATA_DIR\strata\control-v0.2.32\python\python.exe"
$manifest = 'scripts/muse-rtx5070/runner/Cargo.toml'
cargo test --locked --offline --manifest-path $manifest
cargo build --locked --offline --manifest-path $manifest
& $py -B -m unittest discover -s scripts/qwen4-wsp
```

To reproduce the second campaign, choose a new identifier. A reproduction uses the same questions and cannot serve as a new blind test.

```powershell
& $py -B -u scripts/qwen4-wsp/lab.py reproducao-low all-low
```

To run in stages, use `baseline-low`, then `experiment`, `final` and `report` with the same identifier. The `low.json` file pins the profile and generator hash. The client sends `reasoning_effort=low` on every call. To repeat the old protocol, use `all` or start with `baseline`. Run only one campaign at a time.

| Stage | Work | Local evidence in `output/qwen4-wsp/<round>` |
|---|---|---|
| `baseline` | Inventory, physical copy, unedited comparison and diagnostic capture | `before.json`, `base`, `copy`, `capture` |
| `experiment` | Contrast, zero edit, 8 individual interventions, combination and random control | `contrast.json`, `directions.npz`, per-variant differences and `selection.json` |
| `final` | Held-out test, regression, historical test and speed in original, candidate, candidate, original order | `original`, `candidate`, two speed repeats and, in the first round, additional controls `low` and `muse` |
| `report` | Confidence intervals, decision and integrity | `report.json`, `after.json` and, only in the first round, a separate trunk if approved |

With `low`, the test requires calculating balances and tiebreakers, filtering revisions with an inclusive limit and comparing offers with conditional discounts. Capture uses final input token `248068` in place of `248069` from `off`. Each family gets its own hint. The contrast subtracts the effect of that hint on consistently correct answers in the same family. With fewer than four recoveries, the lab compares the original states for questions answered incorrectly in at least one of the two measurements with those answered correctly in both. The `method` field of `contrast.json` records which method was used.

A `low` campaign keeps the differences file for reproduction without exporting a second GGUF. The working file remains in the round directory after rollback. You can free this space after checking `integrity` in the report and confirming that the hashes match. Preserve the evidence files and remove only the working copy for that round.

<a id="como-nasce-a-edição"></a>

### How the edit is produced

1. Use 60 diagnostic questions with and without an additional instruction to double-check. Compare answers that changed from incorrect to correct with those already correct in both formulations.
2. At the last input token of the profile with reasoning off, subtract the previous layer’s residual state from the state of each eligible full-attention block. The STAP file aggregates residual streams after the feed-forward network. The observed association applies to the full block. Intervening in attention is a hypothesis to evaluate.
3. Normalize contributions, measure the mean change with the reminder in each group and subtract the means. Rank layers by cosine similarity between two independent halves of the groups. The first two unit vectors determine the tests.
4. For each vector `v`, apply `W' = W + α v (vᵀ W)` to `attn_output.weight`, with α values of −0.10, +0.10, −0.25 and +0.25. Computation uses float32. Preserve Q8_0 scales and skip extreme codes and changes that would cause saturation. Count the codes actually changed and measure the norm of the difference after rounding.
5. Combine the best edit from each layer. Rank the nine candidates by semantically correct answers on 60 validation questions, then strict formatting, fewer conflicts and interruptions and fewer layers. Execution order breaks a complete tie. One random direction per layer, with its change norm matched to the winner’s, serves as a control outside selection.

The held-out test begins after recording the hashes of the winning edit, graders and client. Each family has 40 pairs of questions with one rule changed and different answer keys. The answer keys are computed locally and kept out of requests. The synthetic test cannot represent the model’s general intelligence. The grader tolerates Markdown and some alternative formats but rejects contradictory results, duplicate fields, empty responses and interrupted conclusions.

Approval requires a minimum gain of 8 percentage points, a positive lower bound of the 95% interval over 10,000 resamples by pair and family, improvement on the subset interpretable for both models, gains in two families, at most a 3-point loss per family, preservation of strict formatting and historically correct answers, at most one regression in 30 controls and retention of at least 75% of median speed at each length. The unedited diagnostic must show an aggregate difference below 8 points between the original and the copy.

<a id="reversão-e-segurança"></a>

### Rollback and safety

The launcher uses isolated loopback sessions. Installed weights and shared components stay read-only. The working file is a physical copy of the 40-layer trunk. The CLI rejects hard links and edit paths outside the lab. Pilot’s official metrics and model registry remain untouched.

Each edit `.npz` contains integer steps and the source and destination tensor hashes. After an interruption, with the engine stopped, find the last `apply` without a corresponding `restore` in the log and roll back only that file. To reproduce a saved edit, substitute `apply` for `restore` on an intact copy. The following example assumes the round contains the specified file.

```powershell
$run = (Resolve-Path 'output/qwen4-wsp/rodada02').Path
$file = 'trunk40-GSQ-RCO-Q3_K.gguf'
$src = "$env:MLX_PILOT_DATA_DIR\strata\data\models\qwen4-35b-a3b\prepared\GSQ-RCO-Q3_K\$file"
& $py -B scripts/qwen4-wsp/patch.py restore $src "$run\$file" "$run\combined.npz"
Get-FileHash -LiteralPath $src,"$run\$file"
```

If verification fails, preserve the round for diagnosis and start another with a fresh copy. Never register the working copy in the catalog. Private records may include local paths, text and internal captures. Keep them out of Git.
