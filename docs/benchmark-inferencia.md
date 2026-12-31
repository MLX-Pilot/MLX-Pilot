# Local inference benchmarks

[Português (Brasil)](benchmark-inferencia.pt-BR.md) · [Independent CUDA warm-up comparison](integration/rtx5070-synthetic.md) · [Archived RTX 5070 prefill results](integration/rtx5070-prefill.md)

Use [inference-bench.mjs](../scripts/inference-bench.mjs) to compare two builds on an existing server. **A** is the local baseline and **B** is the candidate. Each machine has its own baseline. The suite never installs engines, runs generated code, changes profiles or promotes a candidate.

For [Muse Glimmer 1.5 and Qwen4 on M4](benchmarks/muse-qwen-m4/README.md), use the Rust HTTP client and its plan covering MLX-LM, oMLX, llama.cpp and Meta's engine. For different models with reasoning enabled, see the [three-round Mac comparison](mlx-thinking.md).

## Offline checks

From the repository or benchmark package root, use Node.js 22.22 or later in the 22 series. Loopback servers and synthetic data cover these tests without a GPU, model, npm or internet.

```sh
node --test 'scripts/inference-*.test.mjs' 'scripts/strata-*.test.mjs'
node scripts/inference-bench.mjs plan
```

The plan lists case order, output caps and message SHA-256. The [original probe](../scripts/strata-profile-probe.mjs) requires a Strata ID. The portable benchmark shares prompts, normalization, loopback checks and the clock from the [smoke test](../scripts/strata-hardware-smoke.mjs). The [transport adapter](../scripts/inference-transport.mjs) supports two interfaces.

| Protocol | Local HTTP origin | Contract |
| --- | --- | --- |
| daemon | MLX Pilot port | POST `/chat/stream`, NDJSON, catalog `model_id`, `answer_delta` and `done`. Requests `thinking: false`. |
| openai | Inference server port | POST `/v1/chat/completions`, SSE with `stream_options.include_usage`, one choice, `finish_reason`, `usage` and `[DONE]`. Local IDs need no prefix. Disable reasoning on the server. |

Supply the origin alone to `--origin`. Omit credentials, paths and `/v1`. Use trusted local servers with external routing off. The client rejects redirects. A new transport needs only the same `measure` interface and shared corpus and scoring. No engine management API is required.

## Historical baseline

The [18 December 2026 revision](https://github.com/MLX-Pilot/MLX-Pilot/commit/d1152be68a97d8eb94aca499dd7ff610cc9004fb) and [calibration report](strata-calibracao-qwen4.md) describe Windows, RTX 5070 12 GB, Core i5-11400F, 32 GiB RAM and driver 621.01. Qwen4 35B A3B GSQ-RCO Q3_K ran on Strata v0.2.32 with CUDA 13, MTP 3, INT8 KV, context 4,096, chunk 1,024 and reserve 1,024 MiB.

| Historical metric | Observation |
| --- | ---: |
| Median generation across three valid JSON product lists | 193.9 tokens/s |
| Median end-to-end JSON | 189.0 tokens/s |
| Short / long / repeated generation | 89.0 / 108.1 / 164.0 tokens/s |
| Board peak / combined working sets | 11.07 / 7.52 GiB |

These warmed observations cannot establish an M4 threshold or isolate the effect of VRAM reserve. Base approval on fresh local pairs.

### Shared procedure

1. Create a directory per experiment and machine. Record hardware and driver in `--machine`. Give each arm a distinct stable `--engine` label with version, build or hash, drafting, KV and options. Omit personal data, paths and secrets.
2. Freeze weights, quantization, tokenizer, template, sampling and context. Supply each shard with `--weights` in the same order, including separate configuration and template files. Hashing precedes timing. The suite checks the declared `--context` budget without adjusting the server. Verify actual model, options, GPU use and absence of fallback in logs.
3. Keep the server exclusive, other load and power stable. Start with a loaded engine and fresh session. Prevent prefix reuse on scored requests. Record build and loading costs separately.
4. Run **A1 → B1 → B2 → A2**. Stop only your server, release memory and restart before each run, even between B1 and B2. Repeat each arm's settings and update its PID. Never overlap arms. A single A1 is descriptive. Rerun all four together for a decision.

## RTX 5070 on Windows

The original PowerShell 7 example uses a loopback MLX Pilot 0.1.7 daemon and a saved profile. The verification below expects Strata v0.2.37. Check the actual version before using these labels. Adjust root and port from `logs/desktop.log`. Verify both shards and GPU index 0. Keep these variables for all runs.

```powershell
$ErrorActionPreference = 'Stop'
$data = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$daemon = 'http://127.0.0.1:11435'
$model = 'qwen4-35b-a3b-q3_k\Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$first = Join-Path (Join-Path $data 'models') $model
$second = $first.Replace('00001-of-00002', '00002-of-00002')
$out = Join-Path $HOME ("bench-5070-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out | Out-Null
$card = nvidia-smi '--id=0' '--query-gpu=name,driver_version' '--format=csv,noheader'
if ($LASTEXITCODE -ne 0 -or $card -notmatch '5070') { throw 'Check the GPU index' }
$common = @('--machine', "$card", '--quant', 'Qwen4-35B-A3B GSQ-RCO Q3_K',
            '--weights', $first, '--weights', $second, '--context', '4096', '--gpu', '0')
function Get-BenchmarkServerPid([string]$Origin) {
    $listeners = @(Get-NetTCPConnection -State Listen -LocalPort ([uri]$Origin).Port |
        Select-Object -ExpandProperty OwningProcess -Unique)
    if ($listeners.Count -ne 1) { throw 'Expected one PID for this port' }
    return $listeners[0]
}
```

For A1, start with Strata installed and stopped. Manage only the session you start. Repeat with `$arm = 'A2'` after B2. Verify chunk, MTP window and reserve in the engine startup log. If they differ, discard the run or start another experiment with the actual profile.

```powershell
$arm = 'A1'
if ((Invoke-RestMethod "$daemon/runtime/strata").phase -ne 'stopped') { throw 'Stop Strata first' }
$body = @{model_id=$model; context_size=4096; drafting='auto'} | ConvertTo-Json
$start = Invoke-RestMethod "$daemon/runtime/strata/start" -Method Post -ContentType application/json -Body $body
$verify = "$daemon/runtime/strata?verify_drafting=true"
$before = Invoke-RestMethod $verify
$decision = $before.drafting_decision
if ($before.phase -ne 'ready' -or $before.version -ne 'v0.2.37' -or $before.context -ne 4096 -or
    $before.base_url -ne $start.base_url -or $before.launch_profile.parallel -ne 1 -or
    $before.launch_profile.variant -ne 'gsq-rco-q3_k' -or $decision.effective -ne 'mtp' -or
    !$decision.fingerprint -or !$decision.engine_generation) { throw 'Unverified profile' }
$label = "MLX Pilot 0.1.7 Strata $($before.version) MTP3 KV int8 1024/1024 $($decision.fingerprint)"
node scripts/inference-bench.mjs run @common --protocol daemon --origin $daemon --model "strata::$model" --engine $label --pid (Get-BenchmarkServerPid $daemon) --output "$out/$arm.json"
$code = $LASTEXITCODE
$after = Invoke-RestMethod $verify
if ($after.base_url -ne $before.base_url -or $after.drafting_decision.effective -ne 'mtp' -or
    $after.drafting_decision.fingerprint -ne $decision.fingerprint -or
    $after.drafting_decision.engine_generation -ne $decision.engine_generation) { throw 'Engine changed, discard this run' }
Invoke-RestMethod "$daemon/runtime/strata/stop" -Method Post | Out-Null
if ($code -ne 0) { throw 'Measurement failed' }
node scripts/inference-bench.mjs summary --input "$out/$arm.json" --markdown
```

For B1 and B2 start the candidate separately with identical files and a local SSE server. Set `BENCH_ENGINE` to the actual version and options and `BENCH_MODEL` to the served name. Restart for B2 and change `$arm`. For a daemon candidate adjust protocol, port, model ID and PID.

```powershell
$arm = 'B1'
$origin = 'http://127.0.0.1:18088'
if (!$env:BENCH_ENGINE -or !$env:BENCH_MODEL) { throw 'Set engine and served ID' }
node scripts/inference-bench.mjs run @common --protocol openai --origin $origin --model $env:BENCH_MODEL --engine $env:BENCH_ENGINE --pid (Get-BenchmarkServerPid $origin) --output "$out/$arm.json"
```

## Mac mini M4

Choose a local MLX model that fits unified memory. The example uses mlx-lm 0.32.2, mlx 0.32.4 and two Qwen3.5 9B MLX 4-bit shards. Set the model folder and Python environment below and check labels and filenames. A GGUF candidate requires a baseline that reads the same GGUF. Set up zsh once.

```sh
modelDir=${MLX_BENCH_MODEL:?set the local model directory}
pythonBin=${MLX_BENCH_PYTHON:?set Python with mlx-lm}
"$pythonBin" -c 'import importlib.metadata as m; print(m.version("mlx-lm"), m.version("mlx"))'
out=$(mktemp -d "$HOME/bench-m4.XXXXXXXX")
common=(--machine 'Mac mini M4 24 GiB' --quant 'Qwen3.5-9B MLX 4bit affine group64'
        --context 4096
        --weights "$modelDir/model-00001-of-00002.safetensors"
        --weights "$modelDir/model-00002-of-00002.safetensors"
        --weights "$modelDir/config.json" --weights "$modelDir/tokenizer.json"
        --weights "$modelDir/tokenizer_config.json" --weights "$modelDir/chat_template.jinja")
```

Reserve port 18087 for A1. Repeat with `arm=A2` at the end. Stop only the process launched here.

```sh
arm=A1
HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 "$pythonBin" -m mlx_lm server \
  --model "$modelDir" --host 127.0.0.1 --port 18087 --allowed-origins http://127.0.0.1:18087 \
  --chat-template-args '{"enable_thinking":false}' --prompt-cache-size 0 \
  --decode-concurrency 1 --prompt-concurrency 1 --log-level WARNING &
serverPid=$!
origin=http://127.0.0.1:18087
curl -fsS --retry 30 --retry-delay 1 --retry-connrefused "$origin/v1/models" >/dev/null &&
  kill -0 "$serverPid" &&
  node scripts/inference-bench.mjs run "${common[@]}" --protocol openai --origin "$origin" \
    --model default_model --engine 'mlx-lm 0.32.2 MLX 0.32.4 cache=0 concurrency=1' \
    --pid "$serverPid" --output "$out/$arm.json"
kill -TERM "$serverPid"
wait "$serverPid" || true
node scripts/inference-bench.mjs summary --input "$out/$arm.json" --markdown
```

Start each candidate with identical weights, cache and hidden reasoning off. Repeat with `arm=B2` after restarting the server. The example expects one listener on port 18088.

```sh
arm=B1
serverPid=$(lsof -nP -t -iTCP:18088 -sTCP:LISTEN)
node scripts/inference-bench.mjs run "${common[@]}" --protocol openai --origin http://127.0.0.1:18088 \
  --engine "${BENCH_ENGINE:?set build and options}" --model "${BENCH_MODEL:?set served ID}" \
  --pid "$serverPid" --output "$out/$arm.json"
```

Alternatively, `--protocol daemon --model 'mlx::ID'` uses the Pilot catalog. Daemon 0.1.7 may substitute word counts for missing MLX usage and some providers omit cache data. The suite discards MLX counts without native confirmation. Missing usage or cache evidence limits a run to diagnostics.

## Compare on either platform

Keep the same `out` variable in PowerShell or zsh. The second command requires all four files.

```sh
node scripts/inference-bench.mjs compare --baseline "$out/A1.json" --candidate "$out/B1.json" --markdown
node scripts/inference-bench.mjs compare --baseline "$out/A1.json" --candidate "$out/B1.json" --confirm "$out/B2.json" --control "$out/A2.json" --output "$out/decision.json" --markdown
```

Each run reserves a fresh file, stores samples and prints a JSON summary. Interruptions can leave an empty file. Use another name. Recompute with `summary --input FILE`. Comparison recalculates metrics from each run and defaults to JSON. Exit codes are 0 for approved, 2 for rejected, 3 for needs-confirmation or inconclusive and 1 for command, file, transport or protocol errors. Successful collection can still leave insufficient evidence.

## Protocol v1

The [corpus](../scripts/inference-workloads.mjs) fixes 37 sequential calls at zero temperature. Score final reasoning answers. Send the entire synthetic history in each conversation case.

| Family | Calls × cap | Task |
| --- | ---: | --- |
| Warm-up and repeats | 1 + 3 × 64 | Diagnose preparation and prefix reuse |
| Short and long | 5 + 3 × 128 | Alternating prose with 94 records in long inputs |
| Quality | 8 × 32 | Original normalized answer keys |
| JSON | 3 × 3,072 | General, stationery and tools, 60 complete objects each |
| Code | 3 × 128 | Constrained Python, JavaScript and SQL completions |
| Reasoning | 3 × 128 | Exact throughput, schedule and budget answers |
| Conversation | 3 × 64 | Retain and revise instructions across turns |
| Documents | 3 × 64 | Find, correct and sum data in 80 synthetic records |
| Open Python and prose | 2 × 1,024 | Unscored diagnostic prompts |

JSON accepts one outer Markdown fence. Only integer `id`, nonempty `nome`, nonnegative integer `estoque` and finite nonnegative numeric `preco` are allowed. IDs and names must be unique. Code checks match bounded syntax and operations and may reject equivalent formats. Open cases can hit the cap. Document cases use extracted text without OCR or PDF parsing.

### Metrics and limits

- TTFT ends at the first visible answer delta. `first_output_ms` includes whitespace and reasoning. Total ends at the terminal event. End-to-end throughput divides generated tokens by elapsed seconds. Native prompt and generation rates come from the server. The suite never estimates tokens from words or events. Use the median of individual rates and nearest-rank p95. Missing values leave the relevant group summary null.
- PID monitoring sums RSS or working sets across descendants and can double-count shared pages. GPU monitoring samples the whole board via nvidia-smi before, after and at a target interval of 400 ms without overlap. Slow queries can add load or miss peaks. Free RAM comes from `os.freemem()`. M4 RSS excludes some Metal allocations. Never add RSS to VRAM. Native `peak_memory_gb` stays separate.
- Keep local counts, timestamps, input and response hashes, scores, metadata and file SHA-256 private. The suite omits prompts, generated text, origin and weight paths. Hashes help detect changes but cannot authenticate server claims or confirm which files it loaded.

### Candidate approval

The [scorer](../scripts/inference-score.mjs) uses end-to-end rates for fixed outputs across protocols with different decode clocks. Native rates remain available for diagnosis.

1. Match protocol and corpus versions, environment, weights, quantization, context, sampling, memory scope and per-case input counts. Require at least one valid peak sensor, separate time windows and consistent identity and transport per arm. Scored cases need valid counts, confirmed zero cache, no detected reasoning and room for the reply. Short and long replies must reach exactly 128 tokens. A baseline scoring zero in any keyed family is inconclusive.
2. Take the geometric mean of B/A median ratios across short and long groups. Require ≥2% lower total time or ≥2% higher generation with ≤3% added time. End-to-end and available generation rates must reach 97% of baseline per group. Without native generation in both groups require the time reduction. Exclude warm-up, repeats and open cases.
3. Allow at most 10% increases in median TTFT and total time per scored group and in each monitored peak. Report p95 descriptively.
4. Keep every correct baseline answer in each pair. Require at least 6/8 probe, 3/3 JSON and 2/3 in each other scored family. Reaching a keyed case's cap or finishing by length loses the point and vetoes approval.
5. B1 must beat A1 and B2 must beat A2 independently. Inspect `issues`, `control_issues`, `failed_cases`, `pairs[].reasons` and changed answer hashes in `changed_answers`.

These local thresholds cannot certify accuracy, statistical significance or numerical kernel parity. Before distribution verify model parity, hardware support, reproducible builds, isolation and rollback. Keep the existing engine available during independent validation.
