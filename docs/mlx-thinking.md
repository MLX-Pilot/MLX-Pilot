# Comparing reasoning models on Mac

<a id="comparação-de-modelos-com-raciocínio-no-mac"></a>

[Português (Brasil)](mlx-thinking.pt-BR.md)

[Mac mini M4 results with MLX 0.33.0 and per-attempt data](benchmarks/mlx-m4-2026-12-19/README.md)

The [local runner](../scripts/mlx-comparison/run.py) uses MLX-LM directly. It measures three responses to each of five fixed questions, with one session per model and a fresh prefix cache for each question. The 15 measurements describe variation by seed. There are only **five distinct problems**. To evaluate an engine using identical weights, use the [portable benchmark](benchmark-inferencia.md), which has different reasoning and acceptance policies.

<a id="reprodução-no-mac-mini-m4"></a>

## Reproduce on a Mac mini M4

Use Node.js 22.22 and Python 3.12 on Apple Silicon. Run the commands from the repository root. They use `uv` and create fresh directories. The three checkpoints total about 33 GiB. If you already have the files, point the run commands to the corresponding local folders and skip the downloads. The [MLX](https://pypi.org/project/mlx/0.33.0/) version is stable. Support for [text-only Qwen4](https://huggingface.co/mlx-community/Qwen4-35B-A3B-3bit-text) depends on the [experimental MLX-LM revision](https://github.com/ml-explore/mlx-lm/pull/2140) pinned below. The app and global Python installation remain untouched.

```sh
set -eu
base=$(mktemp -d "$HOME/mlx-thinking.XXXXXX")
uv venv --python 3.12 "$base/env"
py="$base/env/bin/python"
uv pip install --python "$py" 'mlx==0.33.0' 'numpy==2.5.5' 'transformers==5.27.1' \
  'git+https://github.com/ml-explore/mlx-lm.git@27402086c3bb87b3cdcf0a1a88ea14c33b017854'
hf="$base/env/bin/hf"
"$hf" download mlx-community/Qwen4-35B-A3B-3bit-text --revision 4516e87f30a760cf71d80a71b3f36fbdd866242a --local-dir "$base/q4"
"$hf" download lmstudio-community/DeepSeek-R1-0528-Qwen3-8B-MLX-4bit --revision 1b6065ad0cd7256f662c9ef6fd0ed2dfd06e286f --local-dir "$base/r1"
"$hf" download mlx-community/Qwen3.5-9B-MLX-4bit --revision 938d8919941c6e7efd3c7150eff7fe9d12afa631 --local-dir "$base/q35"
```

Close other heavy workloads. Calls run sequentially, one at a time. An existing output file blocks a new run. The report rejects partial rounds, repeated seeds, corpus changes and incompatible environments.

```sh
export HF_HUB_OFFLINE=1 TOKENIZERS_PARALLELISM=false
suite=scripts/mlx-comparison
"$py" -m unittest discover -s "$suite" -v
node "$suite/cases.mjs"
caffeinate -i "$py" "$suite/run.py" "$base/q35" Qwen3.5-9B-4bit "$base/q35.jsonl"
caffeinate -i "$py" "$suite/run.py" "$base/q4" Qwen4-35B-A3B-3bit "$base/q4.jsonl" --offload-ngram
caffeinate -i "$py" "$suite/run.py" "$base/r1" DeepSeek-R1-0528-Qwen3-8B-4bit "$base/r1.jsonl"
"$py" "$suite/report.py" "$base/q4.jsonl" "$base/r1.jsonl" "$base/q35.jsonl"
```

<a id="protocolo"></a>

## Protocol

- Discard one warm-up of up to 16 tokens. Run three rounds with seeds 101, 202 and 303. Use temperature 0.6, top-p 0.95 and top-k 20 throughout. Common sampling settings help reproducibility. The [Qwen4 model card](https://huggingface.co/Qwen/Qwen4-35B-A3B) recommends temperature 1 for Thinking. The 4,096-token output limit includes reasoning and the answer.
- Qwen4 receives `reasoning_effort=xhigh` and the runner checks the rendered template. Qwen3.5 receives `enable_thinking=true`. [DeepSeek R1 8B](https://huggingface.co/deepseek-ai/DeepSeek-R1-0528-Qwen3-8B) uses its native template without an effort selector. The model may respond immediately.
- Qwen4 uses 3-bit text-only MLX quantization without the multi-token prediction module. The [memory adapter](../scripts/mlx-comparison/ngram.py) maps the n-gram tables on SSD read-only, about 8.34 GiB. Only referenced rows go to MLX for dequantization. This access incurs synchronization and read costs. Keep the files in place throughout the run. The synthetic test checks bitwise equality during prompt processing and cached generation.
- Peak MLX memory in GiB includes weights resident in the allocator and buffers. The metric excludes pages mapped by the operating system, the Python process and the rest of unified memory. The JSONL stores SHA-256 hashes of weights, parameters, versions and hashes of final answers. No answer or reasoning text is saved.

<a id="correção"></a>

## Grading

The [cases](../scripts/mlx-comparison/cases.mjs) reuse four questions and answer keys from the [portable suite](../scripts/inference-workloads.mjs). The JSON question requires a short, exact object. The Strata profile’s 60-product list is a separate test. Each correct answer requires normal completion and a final response in the requested format. Any truncation scores zero, even during reasoning.

| Test | Criterion |
|---|---|
| Python | Generate the line `return sum(x for x in xs if x % 2 == 0)` under the stated constraints. Whitespace differences and a Markdown code block are allowed. The structural check never executes generated code. |
| Reasoning | Find the first time two routes coincide after 11 a.m., exactly `11:38`. |
| Conversation | Retain `chá verde` (green tea) after the order changes. |
| JSON | Return only the object with order 4827, four units and a total of 40, without duplicates or extra fields. |
| Document | Apply the correction for shipment 42 in the 80-record manifest and answer `B-35`. |

<a id="leitura-da-tabela"></a>

## Reading the table

Rates in tokens/s count all generated tokens, including reasoning and its delimiters, excluding the stop token. Each tokenizer segments text differently. Generation measures the intervals between the first and last tokens, using N − 1 as the numerator. End-to-end throughput divides N by the time from prompt preparation to stream closure. Both exclude model loading, warm-up and grading.

Times are in seconds. The first token can be part of reasoning. Visible measures the time to the first nonempty portion of the final answer and omits attempts with no visible text. Columns show medians except for correct answers, truncations, peak and nearest-rank p95. With three samples per test, p95 is the observed maximum. The overall median uses all 15 attempts. Compare correct answers first, then delivery time and resource use. A response using more tokens may take longer even at a higher generation rate.

<a id="controle-de-python-com-resposta-direta"></a>

## Direct-answer Python control

To separate the cost of reasoning from the ability to write the line of code, repeat only the Python test on both Qwen models with reasoning switched off. The protocol requires a closed reasoning marker in the template, keeps the same three seeds and output cap and uses a separate identifier. The DeepSeek R1 in this trial lacks that control.

```sh
caffeinate -i "$py" "$suite/run.py" "$base/q4" Qwen4-35B-A3B-3bit "$base/q4-direct.jsonl" --offload-ngram --direct-code
caffeinate -i "$py" "$suite/run.py" "$base/q35" Qwen3.5-9B-4bit "$base/q35-direct.jsonl" --direct-code
"$py" "$suite/report.py" --direct-code "$base/q4-direct.jsonl" "$base/q35-direct.jsonl"
```
