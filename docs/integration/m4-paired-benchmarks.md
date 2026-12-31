# Qwen4 on the 24 GB M4 Mac mini

English · [Português (Brasil)](m4-paired-benchmarks.pt-BR.md)

## Local checks without inference

Run from the repository root. The history command reads only public data. The plan checks the SHA-256 of the [original procedure](../../scripts/muse-rtx5070/mac/PROMPT-QWEN4-MAC-M4.md) and compares both JSON blocks with the Rust client's inputs. None of these operations downloads weights, writes to the historical record or starts a server.

```sh
Q53="$PWD/scripts/muse-rtx5070/mac/q53"
RUNNER="$PWD/scripts/muse-rtx5070/runner"
python3 -B "$Q53/test_paired.py"
python3 -B "$Q53/paired.py" history
python3 -B "$Q53/paired.py" plan hc3 m4
python3 -B "$Q53/paired.py" plan hc3-high m4
python3 -B "$Q53/paired.py" plan hc3-effort m4
python3 -B "$Q53/paired.py" plan bit4 m4
python3 -B "$Q53/paired.py" plan strata m4
cargo build --offline --locked --manifest-path "$RUNNER/Cargo.toml" --bins
"$RUNNER/target/debug/compare-muse" --validate-replay \
  docs/benchmarks/muse-qwen-m4/2026-12-20-hc3-high/resultados.jsonl
```

On [December 20, 2026](../benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md), 9 of 12 HC3 attempts completed, yielding 477 rows including warm-ups. Three reached critical pressure. With only the original q53 limits, 4 of 6 completed. Both complete series with reasoning disabled scored 14/36 for content and 8/36 for format, with 0/52 empty responses. In `high`, the scores were 9/36, 5/36 and 34/52 respectively. The historical record lacks a paired automatic arm, per-campaign identification and raw JSON validity checks. The report marks it as unverified for promotion. The `room` and `wide` variants remain outside the decision.

## New campaign on the Mac

Use the [isolated lab](../benchmarks/muse-qwen-m4/2026-12-20-qwen4/reproducao.md) already prepared in `$LAB` outside Git, with the `oenv` environment and all weights for the chosen pair. The tokenizer comes from the weights directory itself, `qmlx` or `qmlx4`, or from the Strata package. The example runs inference. Use fresh labels. Run one campaign at a time, with no concurrent downloads. Stop on a critical alert. The orchestrator stops at the first failure. Preserve the directory and run the evaluation even if the campaign fails.

```sh
cd "$LAB"
umask 077
oenv/bin/python -B "$Q53/paired.py" stamp hc3 m4 . > m4-stamp.json &&
caffeinate -i python3 -B "$Q53/../replay.py" \
  mxq-chunks-hc3:q53:m41 mxq-auto-hc3:q53:m42 \
  mxq-auto-hc3:q53:m43 mxq-chunks-hc3:q53:m44
oenv/bin/python -B "$Q53/paired.py" evaluate hc3 m4 . m4-stamp.json > m4-result.json
```

For each campaign, use all four `spec` entries from `plan` in order. Replace the name and label in every command. Run two rounds, AB and BA, with a fresh process for each run. Each comparison uses the same weights, one sequence, temperature zero, a 4,096-token context and MTP off.

| Plan | A | B | Control |
|---|---|---|---|
| `hc3` | 256 MiB blocks | Automatic memory | 3-bit MLX and HC3 with reasoning off |
| `hc3-high` | 256 MiB blocks | Automatic memory | 3-bit MLX and HC3 with high reasoning effort |
| `hc3-effort` | Reasoning off | High reasoning effort | 3-bit MLX, HC3, 256 MiB blocks and all experts resident |
| `bit4` | Historical 75% profile, 192 of 256 experts | Automatic memory | Native 4-bit MLX with reasoning off and original KV |
| `strata` | 64 initial units | `guarded` | GSQ Q3_K, 10 GB headroom, prefill 1,024 and direct PLE |

The reasoning pair checks the expected one-token template difference against the 53 recorded lengths. HC3 requires the 3-bit generation and prefill kernels. At 4 bits, the historical control uses conventional loading. The comparison measures the combined changes to loading and residency. For B, the report distinguishes the planned block size from the effective size after revalidation. Strata can still propose tokens by suffix. Auxiliary controls such as Q2_K with MTP, XXS and GSQ with MTP run in separate campaigns.

The manifest checks hardware, system, binaries, revision, file hashes and template before and after the run. In Strata, the rendering hash covers the executable, serving code and tokenizer. To validate only the local GSQ package without MLX weights or inference, run the following command from the lab root.

```sh
oenv/bin/python -B "$Q53/paired.py" strata-tokenizer .
```

The GGUF package has its own format. The evaluator reconstructs the BPE using the package's regular expression and checks the SHA-256 hashes of the 248,044 ordinary tokens and 247,587 merge pairs after restoring the manifest's serialization. It also checks the 33 special tokens and the 53 lengths observed in Strata with 23 template tokens. This validates the local recount for this suite. Equivalence for arbitrary text remains unproven.

Verification reads can warm the file cache. The first request measures a freshly started process. The macOS cache remains active. The client measures TTFT and time to first final text separately. The evaluator separates the warm-up from the 3 repeats and 49 new inputs, sums the time for the 52 requests and recounts only visible final text with `tokenizers` 0.23.3. Delivered tokens may include errors or truncations.

The new evaluation reads responses locally to check hashes, recount tokens and parse raw JSON for the seven object or array items, rejecting duplicate keys and nonfinite values. The original format criterion allows some Markdown wrappers. The content review reuses only decisions with the same ID and SHA-256. If any items are `pending`, review each locally for an explicit, unambiguous conclusion and rerun `evaluate` with `--review revisao-local.json`. Supply an array with `id`, `answer_hash`, a boolean `content` and `reason` for each pending item. Do not export text, logs or private files.

## Interpreting the decision

`attempts` retains all four planned ABBA slots, two per arm. `recorded` includes directories for incomplete and deferred attempts. `planned_including_warmup` includes all 53 requests per slot, `planned_measured` includes the 52 excluding warm-up and `measured` counts requests excluding warm-up in complete series. These totals do not establish that the server started. A planner deferral stays in the denominator with its reason when verifiable. Exit code 1 from `evaluate` indicates a blocker and requires reading the report.

The portable check accepts `compare-muse --validate-replay ARQUIVO.jsonl --context 4096`. With this option, each row must supply the rendered input. The test adds the full input to the output limit, including reasoning, without deducting cache hits.


The output preserves the manual or calibrated profile. Failures, deferrals and missing startups remain in the four-slot table. Inconsistent data, telemetry gaps or incomplete reviews prevent a recommendation. The result reports separate winners for content, format and time on new inputs. Content ties are broken first by duration, then by peak RSS. A wins complete ties.

Withhold a recommendation if any run reaches critical pressure, records three consecutive samples at level 2 or shows a peak swap increase of at least 512 MiB. This applies even if both arms degrade. Conservative screening requires B to win on content or the tiebreaker without losing any items on content, format, JSON, visibility or normal termination in any pair. Each pair must retain at least 97% of the generation, prefill and delivered-text rates, with at most a 10% increase in timings. No increases in RSS, system-wide AGX, peak pressure, warning rate or swap are allowed. These local screening criteria are sensitive to system activity. Two rounds cannot establish statistical significance. `eligible-for-review` applies only to the measured configuration and never changes Engine Builder. Blockers return exit code 1. Invalid evidence also results in an error.
