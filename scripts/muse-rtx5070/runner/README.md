# Rust client for comparing Muse and Qwen4 on the RTX 5070 and M4

English · [Português (Brasil)](README.pt-BR.md)

The program sends requests sequentially to a local server that is already running. It leaves weight downloads, server startup and the Pilot profile untouched. The standalone workspace reuses the prompts and SHA-256 implementation from `mlx-engine-builder`. The client requires neither CUDA nor Node.js. Leave `MLX_ENGINE_KIT` unset when building outside Pilot’s distribution environment.

To evaluate Qwen4 on the 24 GiB Mac mini M4, see [adaptive memory protection for oMLX](../../../docs/omlx-adaptive-memory.md). The guide covers simulation without weights, a local probe and comparison with the HC3 series.

## Reproduce the cases

Run these commands at the repository root with stable Rust. Tests run without a server and compare the IDs, order, text and limits of **every** request in `main` and `probe` against [suite.json](../mac/suite.json). They also check the 91 hash and limit pairs in the seven Windows JSONL files.

```sh
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
```

To test Muse, load the model under the alias `muse` on a llama.cpp-compatible server. Configure a context of 4096 and one sequence. The example uses local port 18087 and `low` reasoning.

```sh
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low probe muse-probe.jsonl
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- 18087 low main muse-main.jsonl
```

The first record of each series is `warmup-0`. Exclude it from the medians. The `probe` plan has three measured requests. The `main` plan has 24, including three lists of **ten products** and nine strictly graded questions. The separate `json60` plan requests three lists of 60 products. The `visible` plan repeats the five long inputs with a 512-token limit. The `visible-short` supplement repeats the five short inputs with the same 512-token limit when reasoning consumes the full budget of any short output. The suites have different limits. Always check `prompt_hash`, `limit`, template, reasoning and cache settings before comparing results.

<a id="seleção-original-de-pesos-do-qwen4"></a>

## Original Qwen4 weight selection

The `q53` plan embeds the [53 requests](../mac/q53/prompts.json) and the [separate answer key](../mac/q53/gabarito.json) from the [December procedure](https://github.com/MLX-Pilot/MLX-Pilot/blob/562b5541abce1064e287e8ee189ae8c129bf4782/scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md). Tests verify both hashes using LF line endings and no whitespace outside the array. They also check order, IDs, limits and strict scores. Use `category-key` as the ID. The client sends only the `prompt` string as a single user message.

1. Discard the 64-token warmup and count the three repeats with the same limit separately.
2. Compare the five short and five long requests with a 128-token limit by group.
3. In `score`, count the 24 `quality` questions with a 512-token limit and the 12 `routine` questions with a 128-token limit. Exclude the three open-ended answers with a 256-token limit. The denominator is 36.
4. For content review, keep the raw file private, examine the unambiguous final result of each response and record the review separately. The client scores only strict formatting. The `--redact` option removes the text required for review.

Strict grading requires a `stop` finish. For routine questions, it accepts only the correct letter, allowing case variations, an optional final period and bold formatting. For quality questions, it removes one Markdown wrapper, normalizes case and Unicode NFC, collapses whitespace and tolerates spaces next to separators. It preserves distinctions such as `por que` and `porque`. The JSON comparison normalizes case, Unicode and whitespace in strings, ignores field order, rejects duplicate keys even after normalization and preserves both list order and integer types. Extra explanations fail the format check.

```sh
runner=scripts/muse-rtx5070/runner/target/debug/compare-muse
"$runner" 18087 qwen-llama q53 qwen-metal-a.jsonl --tokenize-visible
"$runner" 18088 qwen-omlx q53 qwen-mlx-a.jsonl
"$runner" 18089 qwen-local q53 qwen-strata-a.jsonl --model qwen4-35b-a3b-gsq-rco-q3_k_xxs
```

### Separate high-reasoning test on oMLX

The `qwen-omlx-high` mode requests `enable_thinking=true` and `reasoning_effort="high"` in `chat_template_kwargs`. Use `q53` to keep the original limits. The experimental `q53-room` plan keeps the order, texts, IDs and grader while raising the output limit to 1,024 tokens for all 53 requests, including the warmup, repeats and long inputs. The additional `q53-wide` plan uses 3,072 except for the five long inputs, which receive 1,200. Reasoning and the answer share the limit. Verify that `prompt_tokens + limit` fits within the 4,096-token context. Record the series in separate files and preserve the plan name when validating the replay.

```sh
"$runner" 18088 qwen-omlx-high q53 qwen-high-original.jsonl
"$runner" 18088 qwen-omlx-high q53-room qwen-high-ampliado.jsonl
```

## Modes and caching

The default command remains `compare-muse PORTA MODO PLANO ARQUIVO.jsonl [--model ID] [--redact] [--tokenize-visible] [--until-stop]`. The positional arguments specify the port, mode, plan and JSONL output file. The client sends a fresh conversation for each request to `/v1/chat/completions` on `127.0.0.1` at zero temperature, without proxies or redirects. Use a new output filename. An interruption leaves the partial series on disk.

| Mode | Server model | Request |
| --- | --- | --- |
| `low` | `muse` | `reasoning_effort=low`, seed 42, `cache_prompt=false`. Other Muse reasoning efforts can be passed directly as the mode. |
| `muse-omlx-low` | `Muse-Glimmer-1.5-30B` | oMLX, seed 42, cache off and low effort requested in the template |
| `qwen-llama`, `qwen-llama-low` | `qwen` | llama.cpp, seed 42, `cache_prompt=false`, reasoning off or `low` |
| `qwen-omlx`, `qwen-omlx-low`, `qwen-omlx-high` | `Qwen4-35B-A3B-3bit-text` | oMLX, seed 42, `X-oMLX-Cache: off` header, reasoning off, `low` or `high` |
| `qwen`, `qwen-low`, `qwen-high`, `qwen-xhigh` | `qwen4-35b-a3b-gsq-rco-q3_k` | Strata on Windows, reasoning off, `low`, `high` or `xhigh`, server seed and cache settings |
| `qwen-local`, `qwen-local-low` | `qwen4-35b-a3b-gsq-rco-q3_k` | Isolated Strata Control on loopback, same request without authentication |

To select another ID already served locally in the same Qwen mode, append `--model ID`. A local alias might use `--model qwen4-35b-a3b-gsq-rco-q3_k_xxs`. Use the exact name advertised by the server. The ID accepts up to 128 ASCII characters, starts with a letter or digit and may also contain periods, hyphens and underscores. The client records the value in `model`, and the verifier rejects changes within a series. Changing the ID leaves the weights and running servers unchanged.

Only `qwen`, `qwen-low`, `qwen-high` and `qwen-xhigh` read and send the `STRATA_API_KEY` environment key. Use them exclusively on a trusted Strata port. The `qwen-local` and `qwen-local-low` variants neither read the variable nor send credentials. Strata modes request effort at the top level and also send `enable_thinking=false` in `chat_template_kwargs` when reasoning is off. Qwen modes for oMLX and llama.cpp pass `enable_thinking` and `reasoning_effort` in `chat_template_kwargs`. For llama.cpp they also send effort at the top level. Check the template, reasoning and cache settings actually applied on the server. Record any differences, including positive `cache_n`.

The [WSP lab](../../qwen4-wsp/README.md) uses `@caminho.json` as the command-line plan. The file contains a nonempty list of `[id, prompt, limite]` triples with unique IDs and limits from 1 to 4,096. The client adds no warmup and receives no answer key. External grading checks the prompt hash and limit. The replay validator accepts only built-in plans.

In the four authenticated Strata modes, `--until-stop` sends `max_tokens=-1` and `reasoning_budget_tokens=0` with no client timeout. Combine it with `-UntilStop` in `qwen/session.ps1` to disable the server’s answer reservation. The JSONL records `limit=-1`. If the context window fills, the [reasoning level comparison](../../qwen4-wsp/README.md#comparar-os-níveis-do-qwen4-original) repeats only the affected requests with a larger context. The `q53` variants require the limits of each plan and reject this option.

The examples below assume the corresponding server is already listening on the indicated port. Run one variant at a time.

```sh
runner=scripts/muse-rtx5070/runner/target/debug/compare-muse
"$runner" 18087 low probe m4-muse.jsonl --redact --tokenize-visible
"$runner" 18087 qwen-llama main m4-qwen.jsonl --redact --tokenize-visible
"$runner" 18088 qwen-omlx main m4-omlx.jsonl --redact
```

## Metrics and privacy

The server must send SSE events on `data:` lines, a `finish_reason` of `stop` or `length`, a positive `usage.completion_tokens` and the `[DONE]` delimiter. Missing optional metrics remain `null`. The `effort` field stores the command-line mode.

- `ttft` measures time to the first chunk, including reasoning. `visible_ms` measures time to the first answer text containing a non-whitespace character. A generation containing only reasoning has no visible time. All three times, including `total_ms`, use milliseconds.
- `tokens` counts the generation reported by the server, and `e2e` divides it by the total duration in seconds. `prefill` and `decode` are native rates in tokens/s. `prompt_tokens`, `cache_n`, `draft_n` and `draft_n_accepted` are server counters.
- `reasoning_tokens` and `visible_tokens` depend on explicit counters in `completion_tokens_details`. On llama.cpp, `--tokenize-visible` sends the answer text to `/tokenize` after stopping the timer, without adding or interpreting special tokens. `retokenized_visible_tokens` measures this new encoding, which may differ from the generated ID sequence.
- `reason_chars` and `answer_chars` count Unicode characters. `answer_hash` uses SHA-256 of the visible answer’s UTF-8 bytes without trimming spaces. A passing `score` requires a `stop` finish. It remains `null` for cases without an answer key.
- By default, the file contains the visible response in `answer` and the numeric fields from `usage` and `timings`. Keep it private. The client discards the text of `reasoning` and `reasoning_content`. Verify that the server separates these fields from `content`. For publication, use `--redact` or remove `answer`, `usage` and `timings` after local review.

<a id="validar-o-replay-público"></a>

## Validate the public replay

Add `run` and `plan` to each line from `--redact`, preserving numeric precision. Use a different public label for each run, with 1 to 128 ASCII characters drawn from letters, digits, `_`, `-`, `.` and `+`. The `plan` value is the client argument, such as `probe`, `main` or `visible`. Keep the warmup and the original order within each series. Store historical data, monitor samples and partial runs in separate files.

```sh
cargo run --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml -- --validate-replay resultados.jsonl
```

Validation runs locally and requires the expected keys, including those with null values. It rejects extra or duplicate fields, incomplete series, mode changes within a series, mismatches in IDs, prompt hashes, limits, counters, times or end-to-end rates, and inconsistent grading. Without the original answer, validation can check only the answer hash format and whether the recorded score is consistent with the case type and finish reason.

<a id="monitor-do-macos"></a>

## macOS monitor

Pass only the PID of the test process that may be stopped. Start the monitor immediately after launching the process and track its exit code in parallel with the client.

```sh
scripts/muse-rtx5070/runner/target/debug/watch-mac "$pid" memoria.jsonl
```

The monitor records one line immediately and another every second, including `unix_ms`, PID, RSS in KiB and process CPU usage as a percentage. The remaining metrics are system-wide. They include pressure level, swap in MiB, free, inactive, wired and compressor pages, page size in bytes and cumulative swap-in and swap-out counters. Through `AGXAccelerator` in `ioreg`, it collects `gpu_pct` and `gpu_used_bytes` when available. Do not add RSS to global GPU memory usage. The sampled peak may miss fluctuations shorter than one second.

When it detects critical pressure (`pressure >= 4`), the monitor rechecks the process start time, attempts to send `SIGTERM`, records `critical` and `sigterm_sent` and exits with code **42**. Verify that the workload stopped. Normal termination of the PID returns 0. Errors reading pressure or writing records also require intervention from the process controlling the run.
