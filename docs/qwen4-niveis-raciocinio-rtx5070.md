# Which Qwen4 reasoning level should you use in MLX Pilot?

English · [Português (Brasil)](qwen4-niveis-raciocinio-rtx5070.pt-BR.md)

These local measurements used the original Qwen4-35B-A3B GSQ-RCO Q3_K on a 12 GB RTX 5070 on December 20, 2026.

**Low was the best everyday default in this suite.** It cost 2.49 seconds and 328 tokens per correct answer. **High was the best choice when a wrong decision would be costly.** It answered 17 more questions correctly than Low, adding 0.54 s to the median response time. Extra High answered one more question correctly than High. The gap was too small to establish a consistent advantage.

## Main test

The 240 questions in Portuguese form 120 pairs. Each pair changes one rule, such as the tie-break order, maximum version or purchase deadline. Each family has 80 questions. The final column counts pairs in which the model answered both variants correctly.

| Profile | Balances and tie-breaks | Revisions | Purchases | Correct | Accuracy | Complete pairs |
|---|---:|---:|---:|---:|---:|---:|
| Off | 0 | 8 | 3 | 11/240 | 4.6% | 0/120 |
| Low | 62 | 77 | 72 | 211/240 | 87.9% | 94/120 |
| High | 74 | 77 | 77 | 228/240 | 95.0% | 109/120 |
| Extra High | 73 | 78 | 78 | 229/240 | 95.4% | 110/120 |

Of the 17 net additional correct answers for High over Low, **12 came from balances and tie-breaks**. Median response time for that family rose from 2.50 s to 3.66 s. Both levels answered 77 revision questions correctly, with medians of 1.65 s and 2.00 s.

The content grader requires the correct result without competing values. For a list, both the ID order and the sum must be correct. The grader may reject a response with multiple candidates even when it ends with the right one. It found 20 conflicts for Off, two for Low, none for High and one for Extra High.

### What changes when the model reasons more?

| Change | Errors corrected | Correct answers lost | Net | Change in percentage points | 95% interval |
|---|---:|---:|---:|---:|---:|
| Low → High | 25 | 8 | +17 | +7.08 | +2.92 to +11.25 |
| Low → Extra High | 28 | 10 | +18 | +7.50 | +2.50 to +12.50 |
| High → Extra High | 7 | 6 | +1 | +0.42 | −2.92 to +3.75 |

Extra High used more internal tokens than High on **142 of the 240** questions. Within those 142, it corrected six answers and lost two. Four of the six losses in the full set occurred with fewer internal tokens. Increasing the level sometimes made the answer worse. The data cannot attribute that decline to time spent reasoning.

In `low-final-decisoes-22-0`, the task required buying 11 items from a supplier offering delivery within eight days. After 434 reasoning tokens, High chose F52 with 11 in stock at a cost of 11 × 34 + 2 = 376. After 497 tokens, Extra High chose F89, which had only ten units.

The intervals use 10,000 resamples of intact pairs within each family. They measure variation across the cases in this test. A single run at each level cannot estimate variation across model repetitions. With MTP the model can change answers even at zero temperature.

### Responses that automation can use directly

The strict criterion also requires the requested format, such as a single ID or raw JSON. The final column simulates removing only one pair of Markdown markers around the entire answer. This separate analysis left the scores and application unchanged.

| Profile | Correct in required format | Extra code fence only | Extra bold only | After stripping those markers |
|---|---:|---:|---:|---:|
| Off | 9 | 0 | 2 | 11 |
| Low | 129 | 61 | 21 | 211 |
| High | 52 | 64 | 102 | 218 |
| Extra High | 17 | 60 | 139 | 216 |

Low followed the format best for direct consumption. High returned correct content on 228 questions. Of those responses, 166 needed only the surrounding markers removed to pass the strict criterion.

## Time and cost of the main test

| Profile | Time to visible text¹ | Time to completion¹ | P95 completion time | Generation tokens/s¹ | Time for 240 | Seconds per correct answer |
|---|---:|---:|---:|---:|---:|---:|
| Off | 0.83 s | 0.88 s | 2.09 s | 175.8 | 249.4 s | 22.67 |
| Low | 2.16 s | 2.23 s | 2.83 s | 220.2 | 525.0 s | 2.49 |
| High | 2.72 s | 2.77 s | 4.37 s | 214.1 | 689.8 s | 3.03 |
| Extra High | 2.80 s | 2.83 s | 4.64 s | 218.1 | 710.7 s | 3.10 |

¹ Median per request. The first timing column counts only responses with visible text, including 239 for Low. P95 is the time by which 95% of requests had finished. Generation includes internal tokens. Total time includes input processing and the wait for completion with the model already loaded.

| Profile | Generated tokens | Of which reasoning | Mean per response | Tokens per correct answer | Tokens/s including input time |
|---|---:|---:|---:|---:|---:|
| Off | 10,064 | 0 | 41.9 | 914.9 | 40.4 |
| Low | 69,214 | 64,955 | 288.4 | 328.0 | 131.8 |
| High | 103,024 | 94,980 | 429.3 | 451.9 | 149.3 |
| Extra High | 108,907 | 99,374 | 453.8 | 475.6 | 153.2 |

Cost per correct answer divides the time or tokens of **all** responses by the number of correct answers, so errors count toward the cost. Generation throughput fell by less than 3% from Low to High. The main difference was the amount generated, 49% higher for High. The 17 net additional correct answers took 164.8 s more in total, about 9.7 s per error avoided. Extra High used 5,883 more tokens and 20.9 s more than High for one net additional correct answer.

### GPU energy

NVIDIA's cumulative energy counter started during the Off series. The comparison uses the same segment of the three new series, questions 61 through 240, with boundary readings taken after responses 60 and 240. The earlier Low series had no energy readings.

| Profile | Energy over 180 questions | Correct in this segment | Wh per correct answer |
|---|---:|---:|---:|
| Off | 4.15 Wh | 9 | 0.461 |
| High | 20.08 Wh | 170 | 0.118 |
| Extra High | 21.24 Wh | 172 | 0.123 |

NVML readings include all activity on the card, with slight uncertainty at the sampling boundaries. We did not measure the computer's wall power. Calculating a cost in Brazilian reais would require total energy use and the applicable tariff.

## Other suites

| Suite | Off | Low | High | Extra High |
|---|---:|---:|---:|---:|
| Diagnostic, out of 60 | 17 | 56 | 60 | 58 |
| Same diagnostic with hints, out of 60 | 21 | 54 | 57 | 60 |
| Validation with reordered columns, out of 60 | 4 | 48 | 56 | 55 |
| Same main test with hints, out of 240 | 31 | 212 | 232 | 228 |
| Automated regression, out of 30 | 14 | 22 | 21 | 22 |
| Regression with content review, out of 30 | 22 | 30 | 30 | 30 |
| Historical test, out of 9 | 6 | 9 | 9 | 9 |
| Historical test with exact format, out of 9 | 1 | 5 | 4 | 4 |
| JSON lists of ten products, out of 3 | 3 | 3 | 3 | 3 |

The hints reminded the model of the order of operations, such as checking stock and delivery deadlines before calculating the discount. With hints, **High scored 232/240**, including all 80 purchases, using 97,102 tokens with a median of 2.73 s. It corrected ten errors and lost six correct answers. The 95% interval for the change spans −1.67 to +5.00 percentage points. The observed gain needs confirmation on new questions. Extra High corrected eight errors and lost nine correct answers, dropping from 229 to 228. The hints were confined to the test.

In the regression suite, all four levels reached correct conclusions on the eight math problems. The grader penalized intermediate calculations. It also rejected one correct Portuguese answer from High because it mentioned the other option. Content review retained five incorrect programming lists and three contradictory Off responses as errors. The automated scores remain on record.

### Throughput with open-ended answers

Each series ran two passes with five short inputs, five long inputs, one code request and one manual request per pass. The table uses per-request medians. This stage measured performance only.

| Profile | Short, tokens/s | Short, duration | Long, tokens/s | Long, duration | Code, duration | Manual, duration |
|---|---:|---:|---:|---:|---:|---:|
| Off | 131.3 | 7.86 s | 142.6 | 9.92 s | 45.67 s | 14.88 s |
| High | 148.3 | 10.14 s | 167.5 | 22.77 s | 68.54 s | 28.94 s |
| Extra High | 158.6 | 6.83 s | 173.5 | 24.19 s | 69.90 s | 26.65 s |

On long inputs, Extra High generated 3,665 tokens on average versus 3,336 for High. Higher throughput did not offset all the extra text. On short inputs, Extra High generated fewer tokens and finished sooner. The old Low baseline measured only the first 128 tokens on short and long inputs, reaching 141.5 and 166.6 tokens/s respectively. Low's code and manual requests stopped at 512 tokens. Those earlier durations cannot be compared with full responses.

## Measurement method

- The [previous round](qwen4-wsp-low-rtx5070.md) supplied the original Low results. The earlier Off run used another suite. The new test therefore covered Off, High and Extra High, the three remaining model profiles. Strata groups `medium` with `high` and `max` with `xhigh`.
- Each new level had 726 measurements, totaling 2,178. They included repeated questions with extra instructions and two speed passes. The main score uses only the 240 questions without hints. Totals exclude warm-ups and superseded attempts.
- The tests used Windows, Strata 0.2.32, CUDA engine 0.1.81, MTP 3, INT8 KV, zero temperature, sequential requests and no conversation cache. Quality tests used a 4,096-token window. Verification compares IDs, question hashes, the model and protocol parameters.
- The new client let the engine generate until completion without a response cap, reasoning budget or forced reserve for the final answer. Three code requests exhausted the initial 8,192-token window. Full reruns at 16,384 finished, one on High and two on Extra High. The longest generated 14,295 tokens. The duration table uses the completed attempt.
- In the earlier Low run, one main-test question hit the 512-token cap. Excluding it across all profiles gives scores of 11, 211, 227 and 228 out of 239, preserving the order. The old cap also affected one diagnostic answer, two validation answers and one answer on the test with hints, along with the speed measurements. In the main test, 71 High responses and 88 Extra High responses exceeded 512 tokens. This comparison covers profiles as run and cannot fully isolate the effect of the earlier cap.
- All 2,178 new measurements ended with `finish=stop` after the three code reruns. The 12 files in the installed inventory retained the SHA-256 hashes of the original campaign. No GGUF files remained in the lab. Pilot's default profile remained Low with MTP 3.

See the [reproduction instructions](../scripts/qwen4-wsp/README.md#comparar-os-níveis-do-qwen4-original). Local results live in `output/qwen4-wsp/effort01`. The `comparacao.html` dashboard filters the main test by family and can exclude the incomplete Low question. The `comparison.json` file contains automated metrics for all series.
