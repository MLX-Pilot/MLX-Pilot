# RTX 5070 revalidation, 27 December 2026

[Português (Brasil)](rtx5070-revalidation.pt-BR.md) · [First-prefill investigation](rtx5070-prefill.md) · [New synthetic benchmark](rtx5070-synthetic.md)

[Application revision](https://github.com/MLX-Pilot/MLX-Pilot/commit/7cbea11594018bd18063a789ffaf28cb0879ff5a) · Windows x64 · NVIDIA RTX 5070 12 GB · driver 621.01 · 32 GB RAM. These local measurements supplement the [integration inventory in Portuguese](rtx5070-windows.md). No experimental profile became a default.

## Controls and identity

Qwen4 35B A3B GSQ-RCO Q3_K used PLE Q8_0, INT8 KV, a frozen uniform ranking and automatic GPU expert cache. Logs confirmed CUDA memory registration and all 11.77 GiB of experts in RAM for each included run. There was no partial residency, memory-mapped expert fallback or disk block read during decode.

| Component | SHA-256 |
| --- | --- |
| Strata 0.2.32, CUDA engine 0.1.81 | `000f08a709a06f424ca7d95c344dd9a256d4401ce8906c526578620d87fed40e` |
| Strata 0.2.37, CUDA engine 0.1.89 | `550129391014c53d14b43a15e3ba86286d2f1995c4a2b5a6b391b44e9f124755` |
| Trunk Q3_K | `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538` |
| PLE | `537fac733dd303202d4d13e517fd27eb0726b4e6452a45ae6540fa5db067ba0e` |
| Ranking | `2d2b771dcf90d3a9d56b0ebb4180717eade94adbf4392308dfe90782040a292c` |
| Template | `fa5c7fb06ab489f810663114f507c0473460162d89721c3b6b85081a1b65da4f` |

## Direct engine at 4,096 tokens

The eight processes ran in A B C D D C B A order. Each had 13 preparation requests and two blocks of nine. Each profile's median covers 24 warmed long inputs of 2,774–3,760 tokens with 128 generated tokens each. The same six texts appeared in both blocks, with zero prefix reuse. Order, limits, lengths and ID hashes matched the corresponding historical sessions. Prefill divides new tokens by input processing time. Decode covers generation alone. Median time to first token (TTFT) and first text matched here.

All arms used prefill 4,096, reserves of 1,024 MiB VRAM and 6 GiB RAM, zero conversation cache, temperature zero, seed 42, top-k 20 and top-p 0.95. A used FP16 and the older engine's PCIe calibration. B, C and D used 40 fused layers, W8A8 and PCIe fraction 0.55. Minimum MTP probability was 0.50 for window 3 and 0.65 for window 4. Adaptive fetch was 2 except for D at 0.

| Profile | Prefill tok/s | Decode tok/s | TTFT ms | Total ms | Peak VRAM / RAM / commit, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| A · 0.2.32 MTP 3 | 1,730.36 | 154.85 | 1,914 | 2,700 | 10,695 / 23,251 / 40,120 |
| B · 0.2.37 MTP 3 | 4,569.35 | 169.05 | 735 | 1,497 | 10,680 / 23,788 / 40,230 |
| C · 0.2.37 MTP 4 | 4,535.21 | 160.79 | 725 | 1,506 | 10,662 / 23,421 / 40,290 |
| D · derived from profile 7 | 4,563.20 | 155.63 | 729 | 1,556 | 10,653 / 23,705 / 40,214 |

All 72 warmed long requests across B, C and D exceeded 4,000 tok/s. With less preparation one C request fell to 973.50. B and C medians were 4.1% and 4.6% below the respective 4,763.96 and 4,753.28 references. Historical decode was 167.52 and 174.99 tok/s. Engine Builder measured 4,850.50 with another ranking and a 7.61 GiB arena, returning `no_gain`. D differs from that setup. Memory peaks are system-wide.

## Daemon and quality

With C the daemon returned 68 replies across 4K, 8K and 16K windows. The five 4K long requests had median prefill 4,284.60 tok/s, decode 162.80 tok/s, TTFT and first text 672 ms, total 1,453 ms. Single uncached samples with 5,620 tokens at 8K and 11,123 at 16K reached 4,613.00 and 5,217.40 tok/s. These are HTTP client observations.

The [Q53 suite](../../scripts/muse-rtx5070/mac/q53/prompts.json) used direct Control HTTP, matched per-task limits and reasoning off. In ABBA, A scored 20/72 and C 22/72. Directed tasks fell from 10/48 to 9/48. Single runs scored 11/36 for B, 11/36 without drafting, 8/36 for DFlash2 and 6/36 for MTP 4 without W8A8. All 56 unconstrained JSON replies used Markdown fences and failed raw JSON validation. Three prefix cases reused 36 tokens each per run and were excluded from fresh prefill rates.

A separate daemon 0.2.0 test kept the saved manual profile with prefill 1,024, MTP 3, temperature 0.2 and default Low effort. Suite limits yielded 29/36. Reasoning consumed the budget on three scored items and all five 128-token long requests. Normal chat settings without those limits gave 31/36 with no empty or truncated responses, 7/7 protocol-valid and 4/7 raw JSON. Two separate `json_mode` probes passed on both runs. Keep this series separate from speed comparisons with reasoning off.

Scoring requires correct content and normal completion. The `message` field on `done` distinguished `stop` from `length` in the retest. Earlier daemon diagnostics lacked that field and remain unscored. A start with only 7.34 GiB of resident experts was stopped before requests. The results do not justify changing the validated profile automatically.
