# Editing Qwen4 weights in MLX Pilot

English · [Português (Brasil)](qwen4-wsp-rtx5070.pt-BR.md)

**Update, December 20, 2026.** In the [second round with low reasoning effort](qwen4-wsp-low-rtx5070.md), the Qwen4 preference in Pilot was set to `low` and the temporary copy from the first round was removed. The results below describe the first round.

**Decision for `run01` on December 20, 2026.** Keep the installed model and default profile intact. The edit to layers 7 and 31 failed the acceptance criteria. The most effective option tested on Qwen itself for tasks involving multiple rules was to request `low` reasoning. Compared with `off`, content accuracy rose by **60.42 percentage points** and median time per response increased by **0.46 seconds**.

[Reproduction and rollback](../scripts/qwen4-wsp/README.md) · [Earlier test](muse-glimmer-vs-qwen4-rtx5070.md) · [Dense Muse and MoE experiments](muse-glimmer-vram-moe-rtx5070.md)

## Held-out test

| Model and profile | Sorting and tie-breaks /80 | Revisions /80 | Decisions /80 | Content /240 | Exact format /240 | Complete pairs /120 | Median per response |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original Qwen, `off` | 22 | 34 | 26 | 82 (34.2%) | 38 | 10 | 1.05 s |
| Edited Qwen, `off` | 24 | 33 | 29 | 86 (35.8%) | 44 | 9 | 0.94 s |
| Original Qwen, `off` with reminder | 28 | 31 | 20 | 79 (32.9%) | 46 | 11 | 0.99 s |
| Original Qwen, `low` | **80** | 74 | 73 | **227 (94.6%)** | 152 | 108 | 1.51 s |
| Muse Glimmer 1,5 30B denso IQ2_XXS, `low` | 79 | **80** | **80** | **239 (99.6%)** | **233** | **119** | 5.11 s |

Content scoring accepts presentation differences if the result is identifiable and unambiguous. Exact format also requires the requested structure or text. The Portuguese questions had a 512-token limit per reply. The client timed each request through the end of generation with the server already loaded. Each question had the same hash across all four runs without a reminder. Requests excluded the answer keys.

Qwen `low` corrected 148 errors made by `off` and lost three correct answers. The 95% interval for the gain spans +54.58 to +66.25 points. It generated 141.3 tokens per response on average versus 46.7 for `off`. Muse answered 12 more questions correctly than Qwen `low` and took about 3.4 times as long at the median. Muse used llama.cpp b13514 and a different quantization. The comparison applies to the tested local configurations.

## Why the edit failed

The candidate corrected 16 answers the original got wrong and lost 12 it got right. The net change was **+4 out of 240**. The gain of 1.67 percentage points fell short of the 8-point target, which required at least 102 correct answers on this test. The 95% interval spans −2.08 to +5.42 points. Across the 230 questions for which both versions produced interpretable responses, the gain was 2.61 points.

The 240 questions form 120 pairs. Each pair presents the same data twice and changes one rule so that the correct answer also changes. The candidate got both variants right in only 9 pairs, compared with 10 for the original and 108 for Qwen `low`. The intervals use 10,000 resamples of the pairs separately within each family. They reflect variation among these synthetic cases. They cannot measure variation across new runs, new question generators or other uses of Pilot.

### Example decision

In `final-decisoes-00`, the order required six items. With a nine-day deadline, F14 cost 6 × 40 + 1 = 241. Reducing the deadline to eight days made F14 ineligible. F19 became the best choice at 6 × 42 + 2 = 254. The original and the candidate answered F61 in both variants. F61 had only five units. Qwen `low` chose F14 and F19, in that order.

Review of the 40 supplier cases found that the original selected 19 options with insufficient stock and 11 that missed the deadline. The edit produced 17 and 11 such errors, respectively. With `low`, the counts were 4 and 0. The respective scores on this subset were 6, 8 and 35. This exploratory breakdown did not affect variant selection.

### Format, regressions and speed

- **Format.** For Qwen `low`, 73 of the 75 correct responses outside the required format pass the strict criterion when only the Markdown code fence around the entire answer is removed. The table retains the raw score. This post hoc check changed neither the client nor the application.
- **Historical test.** Both the original and the candidate returned correct content on 7/9 questions and all three product lists. The exact-format score on the nine questions fell from 3 to 2. On the Rust question, the original returned the requested expression and the candidate included the entire function. Losing that point also blocked approval. The [previous day's measurement](muse-glimmer-vs-qwen4-rtx5070.md) came from a separate run.
- **Regression.** The grader scored the original at 13/30 and the candidate at 14/30, with all 13 earlier successes retained. It judges explanations conservatively. Both versions returned the right final number on all eight calculations, but intermediate values triggered automatic rejection. This control has little sensitivity to regressions on calculations with explanations. The rule remained fixed and manual review left the score unchanged.
- **Speed.** Two sessions per model ran in the order original, candidate, candidate, original. Each input length had ten 128-token generations per model. Median throughput rose from 125.70 to 136.05 tokens/s on short inputs and from 121.45 to 127.30 on long ones. The edit retained more than the required 75%. These samples ruled out a large slowdown. They cannot establish that the weights caused a speedup.

## What changed in the weights

The experiment used the Qwen4-35B-A3B **GSQ-RCO Q3_K** prepared in MLX Pilot. The only modified weight file was a separate physical copy of the 40-layer trunk. The run used a 12 GB RTX 5070, Strata 0.2.32, CUDA engine 0.1.81, 4,096-token context, INT8 KV, MTP 3 and zero temperature. The main profile kept reasoning off.

1. The diagnostic compared 60 responses with and without a reminder to check criteria, tie-breaks and exceptions. Correct content rose from 24 to 32. The reminder recovered 14 cases, lost 6 and retained 18 correct answers.
2. The experiment captured internal states at the final input token in nine attention blocks. For each block it compared the change in activation on the 14 recovered cases with that on the 18 stable ones. Layers 7 and 31 yielded the most consistent directions across two halves of the sample. The signal includes the whole block, so it cannot isolate the contribution of attention.
3. The experiment increased and decreased the attention output projection along each direction. For each `attn_output.weight` matrix, it applied `W' = W + α v (vᵀ W)` in float32 and rounded the codes while retaining the existing Q8_0 scales. The zero edit preserved the file's SHA-256. Each actual edit was reverted before the next.
4. Selection used only 60 validation questions. The hashes of the edit, generator, grader and client were frozen before the held-out test. There was no training, model download or transfer of Muse weights.

| Validation | Correct out of 60 | Exact format out of 60 |
|---|---:|---:|
| Original | 18 | 15 |
| Unedited copy | 18 | 16 |
| Layer 7 with α = −0.10 / +0.10 / −0.25 / +0.25 | 19 / 19 / 20 / 17 | 16 / 16 / 17 / 14 |
| Layer 31 with the same sequence | 19 / 18 / 19 / 17 | 15 / 14 / 15 / 15 |
| Combination of 7 (−0.25) and 31 (−0.10) | **20** | **18** |
| Random control, excluded from selection | 22 | 16 |

The combination won the tie-break on format and changed 1,028,367 quantized codes. In each layer, the random control's change norm was within 1% of the directed edit's norm. The result of that single control weakens the case for attributing the gain to the proposed direction. The control ran only during validation.

Even without edits, the original and the copy agreed on whether an answer was correct for 54/60 questions in each set. Responses were identical on 41/60 diagnostic questions and 40/60 validation questions. Zero temperature did not guarantee exact reproduction in this environment.

## Integrity and evidence

The 12 installed files in the inventory had the same SHA-256 hashes before and after the test. The working copy was restored and verified. No new model was registered or exported. The test client explicitly sent `off` with MTP 3 for the main comparison.

| File | SHA-256 |
|---|---|
| Prepared trunk and copy after rollback | `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538` |
| Reversible edit `combined.npz` | `ecb2dafef545821b1173f38e6588849ccddd9821e88fa5988c200f99f9efd5f8` |

Local records under `output/qwen4-wsp/run01/` include `report.json`, `selection.json`, `contrast.json`, `before.json`, `after.json` and per-session JSONL responses. The directory stays outside Git. The 240-question test has already been opened. Validate any new edit on fresh cases.
