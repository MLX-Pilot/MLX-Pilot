# RTX 5070 · six independent CUDA campaigns

[Português (Brasil)](README.pt-BR.md) · [Reproduction guide](../../integration/rtx5070-synthetic.md)

**All 36 starts completed.** Each policy handled 144 long requests across 12 processes. All 108 exact-answer checks passed. Short warm-up took 1.13 s on average. Adaptive preparation saved 8.43 s against the reference. In every campaign, the two alternative prefill medians were within 5% of the reference.

## Measured results · 31 December 2026

Strata 0.1.89 ran Qwen4 35B A3B GSQ-RCO Q3_K on Windows using the direct CUDA interface, driver 621.01 and a 4,096-token context. The table includes 432 long inputs. Each reply reached 128 generated tokens. Preparation is the mean per start and excludes loading. Rates and time to first token (TTFT) are request medians. The last column gives the range of 12 process medians.

| Policy | Warm-up (s) | Prefill (tok/s) | vs. reference | Decode (tok/s) | TTFT (ms) | Process range (tok/s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| short | 1.13 | 5,047.24 | -0.09% | 192.51 | 658.75 | 5,029.00–5,088.16 |
| reference | 16.93 | 5,051.74 | 0.00% | 192.21 | 662.24 | 5,031.02–5,076.46 |
| adaptive | 8.50 | 5,054.92 | +0.06% | 191.19 | 665.14 | 5,019.66–5,091.79 |

Adaptive reached the stability threshold after seven warm-up requests on all 12 starts. The largest absolute difference in any campaign was 1.02%. Short preparation saved 15.79 seconds on average against the reference, with a 0.09% lower median prefill rate.

## Check the decision in each campaign

Each order below is followed by its reverse. S means short, R means reference and A means adaptive. Each policy occupied each position twice. Compute the median of all 24 long rates per policy in a campaign, then compare it with the reference from the same campaign. The two relative changes must each be between −5% and +5%, inclusive, before rounding.

| Campaign | Order | S (tok/s) | R (tok/s) | A (tok/s) | S vs. R | A vs. R |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | S R A | 5,080.46 | 5,059.74 | 5,019.66 | +0.41% | -0.79% |
| 2 | S A R | 5,033.83 | 5,061.48 | 5,054.72 | -0.55% | -0.13% |
| 3 | R S A | 5,045.19 | 5,035.05 | 5,053.00 | +0.20% | +0.36% |
| 4 | R A S | 5,043.74 | 5,052.95 | 5,085.19 | -0.18% | +0.64% |
| 5 | A S R | 5,035.52 | 5,066.90 | 5,082.29 | -0.62% | +0.30% |
| 6 | A R S | 5,054.55 | 5,076.46 | 5,024.47 | -0.43% | -1.02% |

The practical margin was fixed before the run. The six long inputs repeat across blocks, operating system caches can persist, and all starts use one workstation. The comparison supports a choice on this setup. It cannot quantify rare stalls or establish a universal winner.

## Hardware and quality

Across 3,243 samples, peaks were 74.45 °C and 192.75 W. Minimum available RAM, commit and VRAM were 8,154, 5,740 and 1,327 MiB respectively. All starts loaded 11.77 GiB of experts into RAM and activated W8A8, fused INT8 and MTP. No prompt prefix was reused and the engine reported zero expert file reads during generation.

After each timed sequence, the engine had to return exactly 202 for the purchase, 85 for addition and 852 for lookup, with normal termination. Version 5 demonstrates the integer format with two unrelated examples before each probe. The scorer rejects labels, explanations and Markdown. These probes do not assess long-form writing quality.

## Earlier runs kept separate

The [release benchmark](../../integration/rtx5070-prefill.md) used other prompts. In the independent series, v2 passed 15/18 probes. The [first v3 run](../../integration/rtx5070-synthetic-20261231.md) passed 18/18. A new v3 campaign passed 17/18, with a nonmatching addition response on start one. Only its digest was available. Version 4 logged the answer IDs and passed 15/18. Three purchase replies were `**202**`. Both replication attempts stopped after their first campaign. All v5 starts are new. The warm-up and timed token lists remained identical. No previous, simulated or estimated rate enters the tables.

## Audit without a GPU

The [design](design.json) pins the order, model, engine, runner and workload. Match [starts](starts.csv), [all 1,008 requests](requests.csv) and [telemetry](telemetry.csv) by campaign, position and policy. Each native DONE record carries the prompt and generation times. Time in telemetry is relative to each process. Device identifiers and local paths are omitted.

```sh
python -B -m unittest discover -s scripts/muse-rtx5070/qwen -p test_prefill_replication.py
```
