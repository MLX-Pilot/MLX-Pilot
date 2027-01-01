# Qwen4 with low reasoning effort in MLX Pilot

English · [Português (Brasil)](qwen4-wsp-low-rtx5070.pt-BR.md)

**Round `run02`, December 20, 2026.** Pilot was configured to use the original Qwen4 Q3_K with `low` reasoning and MTP 3. The selected weight edit lost two correct answers on the held-out test and failed approval. No experimental variant was installed.

[Reproduce the experiment](../scripts/qwen4-wsp/README.md) · [First round with reasoning off](qwen4-wsp-rtx5070.md)

## Held-out test

| Configuration | Balances and tie-breaks /80 | Revisions /80 | Purchases /80 | Content /240 | Exact format /240 | Complete pairs /120 | Median time |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original `low` | 62 | 77 | 72 | **211 (87.9%)** | 129 | 94 | 2.23 s |
| Edited `low` | 63 | 74 | 72 | **209 (87.1%)** | 122 | 91 | 2.27 s |
| Original `low` with procedural hints | 59 | 75 | 78 | 212 (88.3%) | 144 | 98 | 2.23 s |

The edit corrected 16 answers and lost 18. The net change was **−0.83 percentage points**. The 95% confidence interval ranged from −5.42 to +3.75 points. The +8-point target required at least 231 correct answers. Among the 233 questions where both versions produced interpretable answers, the difference was −0.86 points. The original hit the token limit on one question and the candidate on four.

The result provides no evidence of improved reasoning. Such a small difference is also consistent with run-to-run variation. The 240 questions form 120 pairs, each using the same data with one rule changed. The analysis resampled pairs within each family 10,000 times. This estimates uncertainty associated with these synthetic cases. It cannot measure the full variation across new runs or other uses of the application.

An additional reminder corrected 17 errors and lost 16 correct answers. It performed best on purchases at 78/80. The overall difference of +0.42 points lay within an interval from −4.17 to +5.00 points. Pilot did not adopt these hints.

## Additional checks

- **Historical test.** Both versions returned correct content for 9/9 earlier questions and all three product lists. Both matched the exact format on 5/9 questions and 3/3 lists.
- **Regression.** The grader scored both versions at 22/30. Manual review of the eight calculations confirmed the correct final numbers in both versions. The grader interpreted intermediate values as competing answers. The automated scores stand. This limitation affects a separate control outside the 240 questions.
- **Speed.** Across two sessions with ten 128-token generations per input length, median decode rates for the original were 141.50 and 166.55 tokens/s on short and long inputs. The candidate reached 146.65 and 164.45 tokens/s, respectively. Both candidate rates exceeded the 75% retention threshold.
- **Profile.** All 480 results in the main comparison recorded reasoning. The client explicitly sent `low` and verified matching input texts, IDs and limits. Requests excluded the answer keys.

## How the second round ran

The baseline was MLX Pilot's Qwen4-35B-A3B GSQ-RCO Q3_K with `low` reasoning, MTP 3, 4,096-token context, INT8 KV and zero temperature. The test used a 12 GB RTX 5070 and Strata 0.2.32 with engine 0.1.81. The new test capped answers at 512 tokens including reasoning.

The 360 new cases comprised 60 diagnostic questions, 60 validation questions and a 240-question held-out test. They required calculating the net balance and applying two tie-breaks, finding the second or third valid revision under a numeric ceiling, and choosing an offer with shipping and a conditional discount. The earlier test used different rules, so its `low` score of 227/240 cannot serve as a direct baseline for this round.

### Diagnostic without edits

| Session | Diagnostic /60 | Validation /60 |
|---|---:|---:|
| Original | 56 | 48 |
| Identical copy | 57 | 53 |

Even at zero temperature, the original and copy agreed on whether the answer was correct in 57/60 diagnostic cases and 49/60 validation cases. The unchanged copy's validation score already differed by five correct answers. For that reason, this stage served only to select the edit. The final decision used new questions.

In the diagnostic, the specialized reminder recovered all four errors made by the original, lost six correct answers and retained 50. To estimate edit directions, the experiment captured internal states at the last input token of the `low` profile (248068). It subtracted the mean change in controls that stayed correct within the same family, 16 in records and 16 in decisions. No revision question was recovered at this stage. With only four recoveries, the estimate is uncertain.

Among nine blocks, cosine similarity between the contrasts from two sample halves was highest at layer 3 (0.830), followed by layer 15 (0.236). In each layer, the experiment changed the attention output matrix using `W' = W + α v (vᵀ W)`, retaining the Q8_0 scales. The capture covers the entire block and cannot isolate the contribution of attention.

### Variant validation

| Layer | α | Content /60 | Exact format /60 |
|---|---:|---:|---:|
| 3 | −0.10 | 52 | 27 |
| 3 | +0.10 | 54 | 34 |
| **3** | **−0.25** | **57** | **25** |
| 3 | +0.25 | 50 | 27 |
| 15 | −0.10 | 49 | 24 |
| 15 | +0.10 | 53 | 27 |
| 15 | −0.25 | 52 | 27 |
| 15 | +0.25 | 52 | 29 |
| 3 and 15 | −0.25 and +0.10 | 52 | 29 |
| Random control at layer 3 | −0.26171875 | 53 | 25 |

The selected edit changed 840,254 quantized codes. Its change norm was 0.44457 versus 0.44440 for the random control. The control was excluded from selection. The winning edit, client, generator and grader hashes were frozen before opening the held-out test. No training or additional model download took place.

## Preference and storage

The portable application was set to **Low** for Qwen4-35B-A3B GSQ-RCO Q3_K via Strata. After the app closed and reopened, the selector displayed **Low** for the same file. Chat and Agent share this preference when using the model. The installed version's panel may still offer the earlier `Default (High)` option if the user clears the preference.

The Pilot service code was also adjusted at the time so that a new build would use `low` for this model when a request omitted both `reasoning_effort` and `thinking`. An explicit choice still took precedence. The existing installation used the saved preference. The portable executable stayed in place.

All 12 files in the installed inventory retained their SHA-256 hashes. The prepared trunk and restored copies matched `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538`. Cleanup removed both working copies, one from the previous round and the other temporarily created for this run, along with GPU compilation caches generated in the two round directories. No GGUF files remained in the lab.

Metrics and reversible differences remain in `output/qwen4-wsp/run02/`. The report is in `report.json`. The SHA-256 of `l3-minus25.npz` is `44bac15ebeb971ea9b86f839ff605060b3e01f9143921076e94dcc2597eb9c89`. A future attempt will require another fresh test.
