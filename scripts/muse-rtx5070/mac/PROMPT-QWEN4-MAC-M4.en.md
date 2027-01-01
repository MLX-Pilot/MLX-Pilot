# Prioritize Qwen4-35B-A3B on the 24 GB M4 Mac mini

> **English reading edition.** Use the [original Portuguese protocol](PROMPT-QWEN4-MAC-M4.md) for the SHA-256 check and as input to benchmark tooling. Both JSON blocks below preserve the exact prompts, limits, keys and expected answers.

I use MLX Pilot. Run this task on the Mac from PR #84. These instructions supersede the earlier requests that prioritized Muse. I want to find the Qwen4 configuration that best balances quality, speed and memory use on my M4. You can skip both Muse and Xylolabs' IQ2_XXS this round.

## Preparation

Verify the MLX-Pilot/MLX-Pilot repository, follow the local instructions and preserve my files, models and profiles. Run `git fetch origin`. If PR #84 is open and the working tree is clean, switch to `feat/muse-qwen-m4`, update it with `git pull --ff-only origin feat/muse-qwen-m4` and integrate `origin/main` without forcing anything. If work is pending, isolate the run in another worktree. If the PR has already been merged, use a new test branch based on main. Consult `docs/strata-calibracao-qwen4.md`, `docs/benchmarks/muse-qwen-m4` and `scripts/muse-rtx5070/runner`. The 53-request suite below was used for the original weight selection. It differs from the 25-request suite published later.

## Two distinct goals

1. Optimize for the Mac. Prioritize Apple's native MLX, MLX-LM and oMLX with a complete Qwen4-35B-A3B model in a compatible format. Start with the weights already installed. Evaluate native 3-bit and 4-bit quantizations when memory permits. Use the best PR #84 profiles as controls, Q2_K with MTP for accuracy and 3-bit oMLX for speed. Keep pruned models, different quantizations, template versions and engines separate. Do not require llama.cpp as the primary engine. Prefer Rust for collection, scoring and integration, without Node.js.
2. Also reproduce the two exact RTX 5070 candidates, first Q3_K and then Q3_K_XXS. Check whether Strata for macOS arm64 supports these K-quants and what MLX can do with the specific files. If only Strata supports the original package, use it as the reference. A 3-bit MLX model requires a separate series. Do not assume that all Q3_K files represent the same model. If direct measurement is infeasible, explain the blocker, continue native Qwen4 optimization and never attribute another variant's results to the GGUF.

## Identifying the original files

[Weight source at the original revision](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/tree/fb2076cf859b596140ca665b2f51b4d5ed91568d)

- Primary file. `Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf`, 16614736160 bytes, SHA-256 `9dfb9b4696d471f16497e8053fd209550858f3dd64ebee7e2572a6e76cfc54f5`.
- Alternative file. `Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf`, 14460526880 bytes, SHA-256 `34b840dd43e0fe8a261718571c7e0d114a201cdf2369e2bdbe492ee292d1a6fe`.
- Shared PLE. `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf`, 21760487616 bytes, SHA-256 `537fac733dd303202d4d13e517fd27eb0726b4e6452a45ae6540fa5db067ba0e`.
- Use the official preparation and MTP package for each variant. Verify hashes before taking measurements. Never substitute the CUDA-converted trunk for the original file.

Strata 0.2.32 reports combined memory requirements of 38.4 GB for Q3_K and 36.2 GB for Q3_K_XXS. Read the [Strata release notes](https://github.com/Niko1221/Strata/releases/tag/v0.2.32). The M4 has 24 GB of unified memory. Before downloading everything, check whether this engine can memory-map or page the PLE table and whether the workload fits with headroom. Reuse existing files and download only what is necessary if feasible. Monitor memory pressure, swap growth and SSD reads. Stop testing the configuration if pressure reaches a critical level. Keep system safeguards enabled. Do not force memory limits or change defaults.

## Testing and selection

- Historical RTX reference from December 18, 2026. Strata 0.2.32, engine 0.1.81, text, context 4096, one sequence, temperature 0, reasoning off, INT8 KV, prefill 1024, MTP with a maximum window of 3 and spec-min-p 0.5. The original comparison reserved 1536 MiB of VRAM. Later calibration reduced the reserve to 1024 MiB. These VRAM values are specific to the RTX. Use equivalent parameters supported by the M4 backend and record any differences. Check the logs to confirm MTP actually activated and compare with MTP off when possible.
- Extract both JSON blocks from the original protocol file and validate their format. Use only the prompt text as the user message, with a fresh conversation per request. Keep the answer key out of the context and never execute generated code. Do not send the entire file to the models under evaluation. Use a Rust client appropriate for the endpoint. The Windows client's Strata ID is fixed and must become a parameter for other models. Keep keys on the local server. Preserve all text and limits.
- Each round includes 1 discarded warm-up, 3 repeats, 5 pairs of short and long inputs, 24 quality questions, 12 routine questions and 3 open-ended responses. Use the supplied order. Compare finalists in at least two independent rounds, reversing the order and avoiding concurrent downloads. Use 1 model at a time. Record observed cache behavior and separate repeats from new inputs.
- Report content correctness and strict format compliance, each out of 36. For routine questions, accept only the expected letter, allowing variations in case, a final period and bold formatting. For quality questions, require the entire answer to match the specified format after normalizing case, whitespace and Unicode, stripping Markdown wrappers, ignoring JSON object key order and rejecting duplicate keys. Preserve array order. For content, review the explicit, unambiguous final result even when the response includes an explanation. Reject mere mentions of the correct value and contradictory answers. Record discrepancies and any differences between scorers. Exclude the three open-ended responses from the 36 points.
- Measure generation, prefill, time to first token, time to first visible text, total time, MTP acceptance, peak memory, swap and stability. Separate engine gains with identical weights from comparisons across quantizations. Choose the best profile by content, using latency and memory as tiebreakers, and identify the strict format winner and fastest profile separately. Find the best option for the Mac without assuming the Windows winner will also win here.
- Save sanitized results in a new folder under `docs/benchmarks/muse-qwen-m4`. Include synthetic prompts and answer keys separately, along with versions, hashes, methodology, failures and commands. Keep weights, keys, personal profiles, private responses and local paths out of published material. Test, stop the processes you started, commit and push to the working branch and update the draft PR. Do not merge into main or publish a release. Reply in Portuguese with links and limitations.

## Request plan

Send requests in array order. Combine `category` and `key` to identify each item.

```json
[
  {
    "category": "warmup",
    "key": 0,
    "prompt": "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.",
    "max_tokens": 64
  },
  {
    "category": "repeat",
    "key": 0,
    "prompt": "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.",
    "max_tokens": 64
  },
  {
    "category": "repeat",
    "key": 1,
    "prompt": "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.",
    "max_tokens": 64
  },
  {
    "category": "repeat",
    "key": 2,
    "prompt": "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.",
    "max_tokens": 64
  },
  {
    "category": "short",
    "key": 0,
    "prompt": "Alfa: Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "long",
    "key": 0,
    "prompt": "Alfa\nUse os dados a seguir como referência.\nFrota Alfa / veículo 001 / quilometragem 12017 / dias sem revisão 1.\nFrota Alfa / veículo 002 / quilometragem 12034 / dias sem revisão 2.\nFrota Alfa / veículo 003 / quilometragem 12051 / dias sem revisão 3.\nFrota Alfa / veículo 004 / quilometragem 12068 / dias sem revisão 4.\nFrota Alfa / veículo 005 / quilometragem 12085 / dias sem revisão 5.\nFrota Alfa / veículo 006 / quilometragem 12102 / dias sem revisão 6.\nFrota Alfa / veículo 007 / quilometragem 12119 / dias sem revisão 7.\nFrota Alfa / veículo 008 / quilometragem 12136 / dias sem revisão 8.\nFrota Alfa / veículo 009 / quilometragem 12153 / dias sem revisão 9.\nFrota Alfa / veículo 010 / quilometragem 12170 / dias sem revisão 10.\nFrota Alfa / veículo 011 / quilometragem 12187 / dias sem revisão 11.\nFrota Alfa / veículo 012 / quilometragem 12204 / dias sem revisão 12.\nFrota Alfa / veículo 013 / quilometragem 12221 / dias sem revisão 13.\nFrota Alfa / veículo 014 / quilometragem 12238 / dias sem revisão 14.\nFrota Alfa / veículo 015 / quilometragem 12255 / dias sem revisão 15.\nFrota Alfa / veículo 016 / quilometragem 12272 / dias sem revisão 16.\nFrota Alfa / veículo 017 / quilometragem 12289 / dias sem revisão 17.\nFrota Alfa / veículo 018 / quilometragem 12306 / dias sem revisão 18.\nFrota Alfa / veículo 019 / quilometragem 12323 / dias sem revisão 19.\nFrota Alfa / veículo 020 / quilometragem 12340 / dias sem revisão 20.\nFrota Alfa / veículo 021 / quilometragem 12357 / dias sem revisão 21.\nFrota Alfa / veículo 022 / quilometragem 12374 / dias sem revisão 22.\nFrota Alfa / veículo 023 / quilometragem 12391 / dias sem revisão 23.\nFrota Alfa / veículo 024 / quilometragem 12408 / dias sem revisão 24.\nFrota Alfa / veículo 025 / quilometragem 12425 / dias sem revisão 25.\nFrota Alfa / veículo 026 / quilometragem 12442 / dias sem revisão 26.\nFrota Alfa / veículo 027 / quilometragem 12459 / dias sem revisão 27.\nFrota Alfa / veículo 028 / quilometragem 12476 / dias sem revisão 28.\nFrota Alfa / veículo 029 / quilometragem 12493 / dias sem revisão 29.\nFrota Alfa / veículo 030 / quilometragem 12510 / dias sem revisão 30.\nFrota Alfa / veículo 031 / quilometragem 12527 / dias sem revisão 31.\nFrota Alfa / veículo 032 / quilometragem 12544 / dias sem revisão 32.\nFrota Alfa / veículo 033 / quilometragem 12561 / dias sem revisão 33.\nFrota Alfa / veículo 034 / quilometragem 12578 / dias sem revisão 34.\nFrota Alfa / veículo 035 / quilometragem 12595 / dias sem revisão 35.\nFrota Alfa / veículo 036 / quilometragem 12612 / dias sem revisão 36.\nFrota Alfa / veículo 037 / quilometragem 12629 / dias sem revisão 37.\nFrota Alfa / veículo 038 / quilometragem 12646 / dias sem revisão 38.\nFrota Alfa / veículo 039 / quilometragem 12663 / dias sem revisão 39.\nFrota Alfa / veículo 040 / quilometragem 12680 / dias sem revisão 40.\nFrota Alfa / veículo 041 / quilometragem 12697 / dias sem revisão 41.\nFrota Alfa / veículo 042 / quilometragem 12714 / dias sem revisão 42.\nFrota Alfa / veículo 043 / quilometragem 12731 / dias sem revisão 43.\nFrota Alfa / veículo 044 / quilometragem 12748 / dias sem revisão 44.\nFrota Alfa / veículo 045 / quilometragem 12765 / dias sem revisão 45.\nFrota Alfa / veículo 046 / quilometragem 12782 / dias sem revisão 46.\nFrota Alfa / veículo 047 / quilometragem 12799 / dias sem revisão 47.\nFrota Alfa / veículo 048 / quilometragem 12816 / dias sem revisão 48.\nFrota Alfa / veículo 049 / quilometragem 12833 / dias sem revisão 49.\nFrota Alfa / veículo 050 / quilometragem 12850 / dias sem revisão 50.\nFrota Alfa / veículo 051 / quilometragem 12867 / dias sem revisão 51.\nFrota Alfa / veículo 052 / quilometragem 12884 / dias sem revisão 52.\nFrota Alfa / veículo 053 / quilometragem 12901 / dias sem revisão 53.\nFrota Alfa / veículo 054 / quilometragem 12918 / dias sem revisão 54.\nFrota Alfa / veículo 055 / quilometragem 12935 / dias sem revisão 55.\nFrota Alfa / veículo 056 / quilometragem 12952 / dias sem revisão 56.\nFrota Alfa / veículo 057 / quilometragem 12969 / dias sem revisão 57.\nFrota Alfa / veículo 058 / quilometragem 12986 / dias sem revisão 58.\nFrota Alfa / veículo 059 / quilometragem 13003 / dias sem revisão 59.\nFrota Alfa / veículo 060 / quilometragem 13020 / dias sem revisão 60.\nFrota Alfa / veículo 061 / quilometragem 13037 / dias sem revisão 61.\nFrota Alfa / veículo 062 / quilometragem 13054 / dias sem revisão 62.\nFrota Alfa / veículo 063 / quilometragem 13071 / dias sem revisão 63.\nFrota Alfa / veículo 064 / quilometragem 13088 / dias sem revisão 64.\nFrota Alfa / veículo 065 / quilometragem 13105 / dias sem revisão 65.\nFrota Alfa / veículo 066 / quilometragem 13122 / dias sem revisão 66.\nFrota Alfa / veículo 067 / quilometragem 13139 / dias sem revisão 0.\nFrota Alfa / veículo 068 / quilometragem 13156 / dias sem revisão 1.\nFrota Alfa / veículo 069 / quilometragem 13173 / dias sem revisão 2.\nFrota Alfa / veículo 070 / quilometragem 13190 / dias sem revisão 3.\nFrota Alfa / veículo 071 / quilometragem 13207 / dias sem revisão 4.\nFrota Alfa / veículo 072 / quilometragem 13224 / dias sem revisão 5.\nFrota Alfa / veículo 073 / quilometragem 13241 / dias sem revisão 6.\nFrota Alfa / veículo 074 / quilometragem 13258 / dias sem revisão 7.\nFrota Alfa / veículo 075 / quilometragem 13275 / dias sem revisão 8.\nFrota Alfa / veículo 076 / quilometragem 13292 / dias sem revisão 9.\nFrota Alfa / veículo 077 / quilometragem 13309 / dias sem revisão 10.\nFrota Alfa / veículo 078 / quilometragem 13326 / dias sem revisão 11.\nFrota Alfa / veículo 079 / quilometragem 13343 / dias sem revisão 12.\nFrota Alfa / veículo 080 / quilometragem 13360 / dias sem revisão 13.\nFrota Alfa / veículo 081 / quilometragem 13377 / dias sem revisão 14.\nFrota Alfa / veículo 082 / quilometragem 13394 / dias sem revisão 15.\nFrota Alfa / veículo 083 / quilometragem 13411 / dias sem revisão 16.\nFrota Alfa / veículo 084 / quilometragem 13428 / dias sem revisão 17.\nFrota Alfa / veículo 085 / quilometragem 13445 / dias sem revisão 18.\nFrota Alfa / veículo 086 / quilometragem 13462 / dias sem revisão 19.\nFrota Alfa / veículo 087 / quilometragem 13479 / dias sem revisão 20.\nFrota Alfa / veículo 088 / quilometragem 13496 / dias sem revisão 21.\nFrota Alfa / veículo 089 / quilometragem 13513 / dias sem revisão 22.\nFrota Alfa / veículo 090 / quilometragem 13530 / dias sem revisão 23.\nFrota Alfa / veículo 091 / quilometragem 13547 / dias sem revisão 24.\nFrota Alfa / veículo 092 / quilometragem 13564 / dias sem revisão 25.\nFrota Alfa / veículo 093 / quilometragem 13581 / dias sem revisão 26.\nFrota Alfa / veículo 094 / quilometragem 13598 / dias sem revisão 27.\nRedija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "short",
    "key": 1,
    "prompt": "Bravo: Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "long",
    "key": 1,
    "prompt": "Bravo\nUse os dados a seguir como referência.\nFrota Bravo / veículo 001 / quilometragem 12024 / dias sem revisão 1.\nFrota Bravo / veículo 002 / quilometragem 12041 / dias sem revisão 2.\nFrota Bravo / veículo 003 / quilometragem 12058 / dias sem revisão 3.\nFrota Bravo / veículo 004 / quilometragem 12075 / dias sem revisão 4.\nFrota Bravo / veículo 005 / quilometragem 12092 / dias sem revisão 5.\nFrota Bravo / veículo 006 / quilometragem 12109 / dias sem revisão 6.\nFrota Bravo / veículo 007 / quilometragem 12126 / dias sem revisão 7.\nFrota Bravo / veículo 008 / quilometragem 12143 / dias sem revisão 8.\nFrota Bravo / veículo 009 / quilometragem 12160 / dias sem revisão 9.\nFrota Bravo / veículo 010 / quilometragem 12177 / dias sem revisão 10.\nFrota Bravo / veículo 011 / quilometragem 12194 / dias sem revisão 11.\nFrota Bravo / veículo 012 / quilometragem 12211 / dias sem revisão 12.\nFrota Bravo / veículo 013 / quilometragem 12228 / dias sem revisão 13.\nFrota Bravo / veículo 014 / quilometragem 12245 / dias sem revisão 14.\nFrota Bravo / veículo 015 / quilometragem 12262 / dias sem revisão 15.\nFrota Bravo / veículo 016 / quilometragem 12279 / dias sem revisão 16.\nFrota Bravo / veículo 017 / quilometragem 12296 / dias sem revisão 17.\nFrota Bravo / veículo 018 / quilometragem 12313 / dias sem revisão 18.\nFrota Bravo / veículo 019 / quilometragem 12330 / dias sem revisão 19.\nFrota Bravo / veículo 020 / quilometragem 12347 / dias sem revisão 20.\nFrota Bravo / veículo 021 / quilometragem 12364 / dias sem revisão 21.\nFrota Bravo / veículo 022 / quilometragem 12381 / dias sem revisão 22.\nFrota Bravo / veículo 023 / quilometragem 12398 / dias sem revisão 23.\nFrota Bravo / veículo 024 / quilometragem 12415 / dias sem revisão 24.\nFrota Bravo / veículo 025 / quilometragem 12432 / dias sem revisão 25.\nFrota Bravo / veículo 026 / quilometragem 12449 / dias sem revisão 26.\nFrota Bravo / veículo 027 / quilometragem 12466 / dias sem revisão 27.\nFrota Bravo / veículo 028 / quilometragem 12483 / dias sem revisão 28.\nFrota Bravo / veículo 029 / quilometragem 12500 / dias sem revisão 29.\nFrota Bravo / veículo 030 / quilometragem 12517 / dias sem revisão 30.\nFrota Bravo / veículo 031 / quilometragem 12534 / dias sem revisão 31.\nFrota Bravo / veículo 032 / quilometragem 12551 / dias sem revisão 32.\nFrota Bravo / veículo 033 / quilometragem 12568 / dias sem revisão 33.\nFrota Bravo / veículo 034 / quilometragem 12585 / dias sem revisão 34.\nFrota Bravo / veículo 035 / quilometragem 12602 / dias sem revisão 35.\nFrota Bravo / veículo 036 / quilometragem 12619 / dias sem revisão 36.\nFrota Bravo / veículo 037 / quilometragem 12636 / dias sem revisão 37.\nFrota Bravo / veículo 038 / quilometragem 12653 / dias sem revisão 38.\nFrota Bravo / veículo 039 / quilometragem 12670 / dias sem revisão 39.\nFrota Bravo / veículo 040 / quilometragem 12687 / dias sem revisão 40.\nFrota Bravo / veículo 041 / quilometragem 12704 / dias sem revisão 41.\nFrota Bravo / veículo 042 / quilometragem 12721 / dias sem revisão 42.\nFrota Bravo / veículo 043 / quilometragem 12738 / dias sem revisão 43.\nFrota Bravo / veículo 044 / quilometragem 12755 / dias sem revisão 44.\nFrota Bravo / veículo 045 / quilometragem 12772 / dias sem revisão 45.\nFrota Bravo / veículo 046 / quilometragem 12789 / dias sem revisão 46.\nFrota Bravo / veículo 047 / quilometragem 12806 / dias sem revisão 47.\nFrota Bravo / veículo 048 / quilometragem 12823 / dias sem revisão 48.\nFrota Bravo / veículo 049 / quilometragem 12840 / dias sem revisão 49.\nFrota Bravo / veículo 050 / quilometragem 12857 / dias sem revisão 50.\nFrota Bravo / veículo 051 / quilometragem 12874 / dias sem revisão 51.\nFrota Bravo / veículo 052 / quilometragem 12891 / dias sem revisão 52.\nFrota Bravo / veículo 053 / quilometragem 12908 / dias sem revisão 53.\nFrota Bravo / veículo 054 / quilometragem 12925 / dias sem revisão 54.\nFrota Bravo / veículo 055 / quilometragem 12942 / dias sem revisão 55.\nFrota Bravo / veículo 056 / quilometragem 12959 / dias sem revisão 56.\nFrota Bravo / veículo 057 / quilometragem 12976 / dias sem revisão 57.\nFrota Bravo / veículo 058 / quilometragem 12993 / dias sem revisão 58.\nFrota Bravo / veículo 059 / quilometragem 13010 / dias sem revisão 59.\nFrota Bravo / veículo 060 / quilometragem 13027 / dias sem revisão 60.\nFrota Bravo / veículo 061 / quilometragem 13044 / dias sem revisão 61.\nFrota Bravo / veículo 062 / quilometragem 13061 / dias sem revisão 62.\nFrota Bravo / veículo 063 / quilometragem 13078 / dias sem revisão 63.\nFrota Bravo / veículo 064 / quilometragem 13095 / dias sem revisão 64.\nFrota Bravo / veículo 065 / quilometragem 13112 / dias sem revisão 65.\nFrota Bravo / veículo 066 / quilometragem 13129 / dias sem revisão 66.\nFrota Bravo / veículo 067 / quilometragem 13146 / dias sem revisão 0.\nFrota Bravo / veículo 068 / quilometragem 13163 / dias sem revisão 1.\nFrota Bravo / veículo 069 / quilometragem 13180 / dias sem revisão 2.\nFrota Bravo / veículo 070 / quilometragem 13197 / dias sem revisão 3.\nFrota Bravo / veículo 071 / quilometragem 13214 / dias sem revisão 4.\nFrota Bravo / veículo 072 / quilometragem 13231 / dias sem revisão 5.\nFrota Bravo / veículo 073 / quilometragem 13248 / dias sem revisão 6.\nFrota Bravo / veículo 074 / quilometragem 13265 / dias sem revisão 7.\nFrota Bravo / veículo 075 / quilometragem 13282 / dias sem revisão 8.\nFrota Bravo / veículo 076 / quilometragem 13299 / dias sem revisão 9.\nFrota Bravo / veículo 077 / quilometragem 13316 / dias sem revisão 10.\nFrota Bravo / veículo 078 / quilometragem 13333 / dias sem revisão 11.\nFrota Bravo / veículo 079 / quilometragem 13350 / dias sem revisão 12.\nFrota Bravo / veículo 080 / quilometragem 13367 / dias sem revisão 13.\nFrota Bravo / veículo 081 / quilometragem 13384 / dias sem revisão 14.\nFrota Bravo / veículo 082 / quilometragem 13401 / dias sem revisão 15.\nFrota Bravo / veículo 083 / quilometragem 13418 / dias sem revisão 16.\nFrota Bravo / veículo 084 / quilometragem 13435 / dias sem revisão 17.\nFrota Bravo / veículo 085 / quilometragem 13452 / dias sem revisão 18.\nFrota Bravo / veículo 086 / quilometragem 13469 / dias sem revisão 19.\nFrota Bravo / veículo 087 / quilometragem 13486 / dias sem revisão 20.\nFrota Bravo / veículo 088 / quilometragem 13503 / dias sem revisão 21.\nFrota Bravo / veículo 089 / quilometragem 13520 / dias sem revisão 22.\nFrota Bravo / veículo 090 / quilometragem 13537 / dias sem revisão 23.\nFrota Bravo / veículo 091 / quilometragem 13554 / dias sem revisão 24.\nFrota Bravo / veículo 092 / quilometragem 13571 / dias sem revisão 25.\nFrota Bravo / veículo 093 / quilometragem 13588 / dias sem revisão 26.\nFrota Bravo / veículo 094 / quilometragem 13605 / dias sem revisão 27.\nRedija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "short",
    "key": 2,
    "prompt": "Cobre: Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "long",
    "key": 2,
    "prompt": "Cobre\nUse os dados a seguir como referência.\nFrota Cobre / veículo 001 / quilometragem 12031 / dias sem revisão 1.\nFrota Cobre / veículo 002 / quilometragem 12048 / dias sem revisão 2.\nFrota Cobre / veículo 003 / quilometragem 12065 / dias sem revisão 3.\nFrota Cobre / veículo 004 / quilometragem 12082 / dias sem revisão 4.\nFrota Cobre / veículo 005 / quilometragem 12099 / dias sem revisão 5.\nFrota Cobre / veículo 006 / quilometragem 12116 / dias sem revisão 6.\nFrota Cobre / veículo 007 / quilometragem 12133 / dias sem revisão 7.\nFrota Cobre / veículo 008 / quilometragem 12150 / dias sem revisão 8.\nFrota Cobre / veículo 009 / quilometragem 12167 / dias sem revisão 9.\nFrota Cobre / veículo 010 / quilometragem 12184 / dias sem revisão 10.\nFrota Cobre / veículo 011 / quilometragem 12201 / dias sem revisão 11.\nFrota Cobre / veículo 012 / quilometragem 12218 / dias sem revisão 12.\nFrota Cobre / veículo 013 / quilometragem 12235 / dias sem revisão 13.\nFrota Cobre / veículo 014 / quilometragem 12252 / dias sem revisão 14.\nFrota Cobre / veículo 015 / quilometragem 12269 / dias sem revisão 15.\nFrota Cobre / veículo 016 / quilometragem 12286 / dias sem revisão 16.\nFrota Cobre / veículo 017 / quilometragem 12303 / dias sem revisão 17.\nFrota Cobre / veículo 018 / quilometragem 12320 / dias sem revisão 18.\nFrota Cobre / veículo 019 / quilometragem 12337 / dias sem revisão 19.\nFrota Cobre / veículo 020 / quilometragem 12354 / dias sem revisão 20.\nFrota Cobre / veículo 021 / quilometragem 12371 / dias sem revisão 21.\nFrota Cobre / veículo 022 / quilometragem 12388 / dias sem revisão 22.\nFrota Cobre / veículo 023 / quilometragem 12405 / dias sem revisão 23.\nFrota Cobre / veículo 024 / quilometragem 12422 / dias sem revisão 24.\nFrota Cobre / veículo 025 / quilometragem 12439 / dias sem revisão 25.\nFrota Cobre / veículo 026 / quilometragem 12456 / dias sem revisão 26.\nFrota Cobre / veículo 027 / quilometragem 12473 / dias sem revisão 27.\nFrota Cobre / veículo 028 / quilometragem 12490 / dias sem revisão 28.\nFrota Cobre / veículo 029 / quilometragem 12507 / dias sem revisão 29.\nFrota Cobre / veículo 030 / quilometragem 12524 / dias sem revisão 30.\nFrota Cobre / veículo 031 / quilometragem 12541 / dias sem revisão 31.\nFrota Cobre / veículo 032 / quilometragem 12558 / dias sem revisão 32.\nFrota Cobre / veículo 033 / quilometragem 12575 / dias sem revisão 33.\nFrota Cobre / veículo 034 / quilometragem 12592 / dias sem revisão 34.\nFrota Cobre / veículo 035 / quilometragem 12609 / dias sem revisão 35.\nFrota Cobre / veículo 036 / quilometragem 12626 / dias sem revisão 36.\nFrota Cobre / veículo 037 / quilometragem 12643 / dias sem revisão 37.\nFrota Cobre / veículo 038 / quilometragem 12660 / dias sem revisão 38.\nFrota Cobre / veículo 039 / quilometragem 12677 / dias sem revisão 39.\nFrota Cobre / veículo 040 / quilometragem 12694 / dias sem revisão 40.\nFrota Cobre / veículo 041 / quilometragem 12711 / dias sem revisão 41.\nFrota Cobre / veículo 042 / quilometragem 12728 / dias sem revisão 42.\nFrota Cobre / veículo 043 / quilometragem 12745 / dias sem revisão 43.\nFrota Cobre / veículo 044 / quilometragem 12762 / dias sem revisão 44.\nFrota Cobre / veículo 045 / quilometragem 12779 / dias sem revisão 45.\nFrota Cobre / veículo 046 / quilometragem 12796 / dias sem revisão 46.\nFrota Cobre / veículo 047 / quilometragem 12813 / dias sem revisão 47.\nFrota Cobre / veículo 048 / quilometragem 12830 / dias sem revisão 48.\nFrota Cobre / veículo 049 / quilometragem 12847 / dias sem revisão 49.\nFrota Cobre / veículo 050 / quilometragem 12864 / dias sem revisão 50.\nFrota Cobre / veículo 051 / quilometragem 12881 / dias sem revisão 51.\nFrota Cobre / veículo 052 / quilometragem 12898 / dias sem revisão 52.\nFrota Cobre / veículo 053 / quilometragem 12915 / dias sem revisão 53.\nFrota Cobre / veículo 054 / quilometragem 12932 / dias sem revisão 54.\nFrota Cobre / veículo 055 / quilometragem 12949 / dias sem revisão 55.\nFrota Cobre / veículo 056 / quilometragem 12966 / dias sem revisão 56.\nFrota Cobre / veículo 057 / quilometragem 12983 / dias sem revisão 57.\nFrota Cobre / veículo 058 / quilometragem 13000 / dias sem revisão 58.\nFrota Cobre / veículo 059 / quilometragem 13017 / dias sem revisão 59.\nFrota Cobre / veículo 060 / quilometragem 13034 / dias sem revisão 60.\nFrota Cobre / veículo 061 / quilometragem 13051 / dias sem revisão 61.\nFrota Cobre / veículo 062 / quilometragem 13068 / dias sem revisão 62.\nFrota Cobre / veículo 063 / quilometragem 13085 / dias sem revisão 63.\nFrota Cobre / veículo 064 / quilometragem 13102 / dias sem revisão 64.\nFrota Cobre / veículo 065 / quilometragem 13119 / dias sem revisão 65.\nFrota Cobre / veículo 066 / quilometragem 13136 / dias sem revisão 66.\nFrota Cobre / veículo 067 / quilometragem 13153 / dias sem revisão 0.\nFrota Cobre / veículo 068 / quilometragem 13170 / dias sem revisão 1.\nFrota Cobre / veículo 069 / quilometragem 13187 / dias sem revisão 2.\nFrota Cobre / veículo 070 / quilometragem 13204 / dias sem revisão 3.\nFrota Cobre / veículo 071 / quilometragem 13221 / dias sem revisão 4.\nFrota Cobre / veículo 072 / quilometragem 13238 / dias sem revisão 5.\nFrota Cobre / veículo 073 / quilometragem 13255 / dias sem revisão 6.\nFrota Cobre / veículo 074 / quilometragem 13272 / dias sem revisão 7.\nFrota Cobre / veículo 075 / quilometragem 13289 / dias sem revisão 8.\nFrota Cobre / veículo 076 / quilometragem 13306 / dias sem revisão 9.\nFrota Cobre / veículo 077 / quilometragem 13323 / dias sem revisão 10.\nFrota Cobre / veículo 078 / quilometragem 13340 / dias sem revisão 11.\nFrota Cobre / veículo 079 / quilometragem 13357 / dias sem revisão 12.\nFrota Cobre / veículo 080 / quilometragem 13374 / dias sem revisão 13.\nFrota Cobre / veículo 081 / quilometragem 13391 / dias sem revisão 14.\nFrota Cobre / veículo 082 / quilometragem 13408 / dias sem revisão 15.\nFrota Cobre / veículo 083 / quilometragem 13425 / dias sem revisão 16.\nFrota Cobre / veículo 084 / quilometragem 13442 / dias sem revisão 17.\nFrota Cobre / veículo 085 / quilometragem 13459 / dias sem revisão 18.\nFrota Cobre / veículo 086 / quilometragem 13476 / dias sem revisão 19.\nFrota Cobre / veículo 087 / quilometragem 13493 / dias sem revisão 20.\nFrota Cobre / veículo 088 / quilometragem 13510 / dias sem revisão 21.\nFrota Cobre / veículo 089 / quilometragem 13527 / dias sem revisão 22.\nFrota Cobre / veículo 090 / quilometragem 13544 / dias sem revisão 23.\nFrota Cobre / veículo 091 / quilometragem 13561 / dias sem revisão 24.\nFrota Cobre / veículo 092 / quilometragem 13578 / dias sem revisão 25.\nFrota Cobre / veículo 093 / quilometragem 13595 / dias sem revisão 26.\nFrota Cobre / veículo 094 / quilometragem 13612 / dias sem revisão 27.\nRedija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "short",
    "key": 3,
    "prompt": "Delta: Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "long",
    "key": 3,
    "prompt": "Delta\nUse os dados a seguir como referência.\nFrota Delta / veículo 001 / quilometragem 12038 / dias sem revisão 1.\nFrota Delta / veículo 002 / quilometragem 12055 / dias sem revisão 2.\nFrota Delta / veículo 003 / quilometragem 12072 / dias sem revisão 3.\nFrota Delta / veículo 004 / quilometragem 12089 / dias sem revisão 4.\nFrota Delta / veículo 005 / quilometragem 12106 / dias sem revisão 5.\nFrota Delta / veículo 006 / quilometragem 12123 / dias sem revisão 6.\nFrota Delta / veículo 007 / quilometragem 12140 / dias sem revisão 7.\nFrota Delta / veículo 008 / quilometragem 12157 / dias sem revisão 8.\nFrota Delta / veículo 009 / quilometragem 12174 / dias sem revisão 9.\nFrota Delta / veículo 010 / quilometragem 12191 / dias sem revisão 10.\nFrota Delta / veículo 011 / quilometragem 12208 / dias sem revisão 11.\nFrota Delta / veículo 012 / quilometragem 12225 / dias sem revisão 12.\nFrota Delta / veículo 013 / quilometragem 12242 / dias sem revisão 13.\nFrota Delta / veículo 014 / quilometragem 12259 / dias sem revisão 14.\nFrota Delta / veículo 015 / quilometragem 12276 / dias sem revisão 15.\nFrota Delta / veículo 016 / quilometragem 12293 / dias sem revisão 16.\nFrota Delta / veículo 017 / quilometragem 12310 / dias sem revisão 17.\nFrota Delta / veículo 018 / quilometragem 12327 / dias sem revisão 18.\nFrota Delta / veículo 019 / quilometragem 12344 / dias sem revisão 19.\nFrota Delta / veículo 020 / quilometragem 12361 / dias sem revisão 20.\nFrota Delta / veículo 021 / quilometragem 12378 / dias sem revisão 21.\nFrota Delta / veículo 022 / quilometragem 12395 / dias sem revisão 22.\nFrota Delta / veículo 023 / quilometragem 12412 / dias sem revisão 23.\nFrota Delta / veículo 024 / quilometragem 12429 / dias sem revisão 24.\nFrota Delta / veículo 025 / quilometragem 12446 / dias sem revisão 25.\nFrota Delta / veículo 026 / quilometragem 12463 / dias sem revisão 26.\nFrota Delta / veículo 027 / quilometragem 12480 / dias sem revisão 27.\nFrota Delta / veículo 028 / quilometragem 12497 / dias sem revisão 28.\nFrota Delta / veículo 029 / quilometragem 12514 / dias sem revisão 29.\nFrota Delta / veículo 030 / quilometragem 12531 / dias sem revisão 30.\nFrota Delta / veículo 031 / quilometragem 12548 / dias sem revisão 31.\nFrota Delta / veículo 032 / quilometragem 12565 / dias sem revisão 32.\nFrota Delta / veículo 033 / quilometragem 12582 / dias sem revisão 33.\nFrota Delta / veículo 034 / quilometragem 12599 / dias sem revisão 34.\nFrota Delta / veículo 035 / quilometragem 12616 / dias sem revisão 35.\nFrota Delta / veículo 036 / quilometragem 12633 / dias sem revisão 36.\nFrota Delta / veículo 037 / quilometragem 12650 / dias sem revisão 37.\nFrota Delta / veículo 038 / quilometragem 12667 / dias sem revisão 38.\nFrota Delta / veículo 039 / quilometragem 12684 / dias sem revisão 39.\nFrota Delta / veículo 040 / quilometragem 12701 / dias sem revisão 40.\nFrota Delta / veículo 041 / quilometragem 12718 / dias sem revisão 41.\nFrota Delta / veículo 042 / quilometragem 12735 / dias sem revisão 42.\nFrota Delta / veículo 043 / quilometragem 12752 / dias sem revisão 43.\nFrota Delta / veículo 044 / quilometragem 12769 / dias sem revisão 44.\nFrota Delta / veículo 045 / quilometragem 12786 / dias sem revisão 45.\nFrota Delta / veículo 046 / quilometragem 12803 / dias sem revisão 46.\nFrota Delta / veículo 047 / quilometragem 12820 / dias sem revisão 47.\nFrota Delta / veículo 048 / quilometragem 12837 / dias sem revisão 48.\nFrota Delta / veículo 049 / quilometragem 12854 / dias sem revisão 49.\nFrota Delta / veículo 050 / quilometragem 12871 / dias sem revisão 50.\nFrota Delta / veículo 051 / quilometragem 12888 / dias sem revisão 51.\nFrota Delta / veículo 052 / quilometragem 12905 / dias sem revisão 52.\nFrota Delta / veículo 053 / quilometragem 12922 / dias sem revisão 53.\nFrota Delta / veículo 054 / quilometragem 12939 / dias sem revisão 54.\nFrota Delta / veículo 055 / quilometragem 12956 / dias sem revisão 55.\nFrota Delta / veículo 056 / quilometragem 12973 / dias sem revisão 56.\nFrota Delta / veículo 057 / quilometragem 12990 / dias sem revisão 57.\nFrota Delta / veículo 058 / quilometragem 13007 / dias sem revisão 58.\nFrota Delta / veículo 059 / quilometragem 13024 / dias sem revisão 59.\nFrota Delta / veículo 060 / quilometragem 13041 / dias sem revisão 60.\nFrota Delta / veículo 061 / quilometragem 13058 / dias sem revisão 61.\nFrota Delta / veículo 062 / quilometragem 13075 / dias sem revisão 62.\nFrota Delta / veículo 063 / quilometragem 13092 / dias sem revisão 63.\nFrota Delta / veículo 064 / quilometragem 13109 / dias sem revisão 64.\nFrota Delta / veículo 065 / quilometragem 13126 / dias sem revisão 65.\nFrota Delta / veículo 066 / quilometragem 13143 / dias sem revisão 66.\nFrota Delta / veículo 067 / quilometragem 13160 / dias sem revisão 0.\nFrota Delta / veículo 068 / quilometragem 13177 / dias sem revisão 1.\nFrota Delta / veículo 069 / quilometragem 13194 / dias sem revisão 2.\nFrota Delta / veículo 070 / quilometragem 13211 / dias sem revisão 3.\nFrota Delta / veículo 071 / quilometragem 13228 / dias sem revisão 4.\nFrota Delta / veículo 072 / quilometragem 13245 / dias sem revisão 5.\nFrota Delta / veículo 073 / quilometragem 13262 / dias sem revisão 6.\nFrota Delta / veículo 074 / quilometragem 13279 / dias sem revisão 7.\nFrota Delta / veículo 075 / quilometragem 13296 / dias sem revisão 8.\nFrota Delta / veículo 076 / quilometragem 13313 / dias sem revisão 9.\nFrota Delta / veículo 077 / quilometragem 13330 / dias sem revisão 10.\nFrota Delta / veículo 078 / quilometragem 13347 / dias sem revisão 11.\nFrota Delta / veículo 079 / quilometragem 13364 / dias sem revisão 12.\nFrota Delta / veículo 080 / quilometragem 13381 / dias sem revisão 13.\nFrota Delta / veículo 081 / quilometragem 13398 / dias sem revisão 14.\nFrota Delta / veículo 082 / quilometragem 13415 / dias sem revisão 15.\nFrota Delta / veículo 083 / quilometragem 13432 / dias sem revisão 16.\nFrota Delta / veículo 084 / quilometragem 13449 / dias sem revisão 17.\nFrota Delta / veículo 085 / quilometragem 13466 / dias sem revisão 18.\nFrota Delta / veículo 086 / quilometragem 13483 / dias sem revisão 19.\nFrota Delta / veículo 087 / quilometragem 13500 / dias sem revisão 20.\nFrota Delta / veículo 088 / quilometragem 13517 / dias sem revisão 21.\nFrota Delta / veículo 089 / quilometragem 13534 / dias sem revisão 22.\nFrota Delta / veículo 090 / quilometragem 13551 / dias sem revisão 23.\nFrota Delta / veículo 091 / quilometragem 13568 / dias sem revisão 24.\nFrota Delta / veículo 092 / quilometragem 13585 / dias sem revisão 25.\nFrota Delta / veículo 093 / quilometragem 13602 / dias sem revisão 26.\nFrota Delta / veículo 094 / quilometragem 13619 / dias sem revisão 27.\nRedija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "short",
    "key": 4,
    "prompt": "Eco: Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "long",
    "key": 4,
    "prompt": "Eco\nUse os dados a seguir como referência.\nFrota Eco / veículo 001 / quilometragem 12045 / dias sem revisão 1.\nFrota Eco / veículo 002 / quilometragem 12062 / dias sem revisão 2.\nFrota Eco / veículo 003 / quilometragem 12079 / dias sem revisão 3.\nFrota Eco / veículo 004 / quilometragem 12096 / dias sem revisão 4.\nFrota Eco / veículo 005 / quilometragem 12113 / dias sem revisão 5.\nFrota Eco / veículo 006 / quilometragem 12130 / dias sem revisão 6.\nFrota Eco / veículo 007 / quilometragem 12147 / dias sem revisão 7.\nFrota Eco / veículo 008 / quilometragem 12164 / dias sem revisão 8.\nFrota Eco / veículo 009 / quilometragem 12181 / dias sem revisão 9.\nFrota Eco / veículo 010 / quilometragem 12198 / dias sem revisão 10.\nFrota Eco / veículo 011 / quilometragem 12215 / dias sem revisão 11.\nFrota Eco / veículo 012 / quilometragem 12232 / dias sem revisão 12.\nFrota Eco / veículo 013 / quilometragem 12249 / dias sem revisão 13.\nFrota Eco / veículo 014 / quilometragem 12266 / dias sem revisão 14.\nFrota Eco / veículo 015 / quilometragem 12283 / dias sem revisão 15.\nFrota Eco / veículo 016 / quilometragem 12300 / dias sem revisão 16.\nFrota Eco / veículo 017 / quilometragem 12317 / dias sem revisão 17.\nFrota Eco / veículo 018 / quilometragem 12334 / dias sem revisão 18.\nFrota Eco / veículo 019 / quilometragem 12351 / dias sem revisão 19.\nFrota Eco / veículo 020 / quilometragem 12368 / dias sem revisão 20.\nFrota Eco / veículo 021 / quilometragem 12385 / dias sem revisão 21.\nFrota Eco / veículo 022 / quilometragem 12402 / dias sem revisão 22.\nFrota Eco / veículo 023 / quilometragem 12419 / dias sem revisão 23.\nFrota Eco / veículo 024 / quilometragem 12436 / dias sem revisão 24.\nFrota Eco / veículo 025 / quilometragem 12453 / dias sem revisão 25.\nFrota Eco / veículo 026 / quilometragem 12470 / dias sem revisão 26.\nFrota Eco / veículo 027 / quilometragem 12487 / dias sem revisão 27.\nFrota Eco / veículo 028 / quilometragem 12504 / dias sem revisão 28.\nFrota Eco / veículo 029 / quilometragem 12521 / dias sem revisão 29.\nFrota Eco / veículo 030 / quilometragem 12538 / dias sem revisão 30.\nFrota Eco / veículo 031 / quilometragem 12555 / dias sem revisão 31.\nFrota Eco / veículo 032 / quilometragem 12572 / dias sem revisão 32.\nFrota Eco / veículo 033 / quilometragem 12589 / dias sem revisão 33.\nFrota Eco / veículo 034 / quilometragem 12606 / dias sem revisão 34.\nFrota Eco / veículo 035 / quilometragem 12623 / dias sem revisão 35.\nFrota Eco / veículo 036 / quilometragem 12640 / dias sem revisão 36.\nFrota Eco / veículo 037 / quilometragem 12657 / dias sem revisão 37.\nFrota Eco / veículo 038 / quilometragem 12674 / dias sem revisão 38.\nFrota Eco / veículo 039 / quilometragem 12691 / dias sem revisão 39.\nFrota Eco / veículo 040 / quilometragem 12708 / dias sem revisão 40.\nFrota Eco / veículo 041 / quilometragem 12725 / dias sem revisão 41.\nFrota Eco / veículo 042 / quilometragem 12742 / dias sem revisão 42.\nFrota Eco / veículo 043 / quilometragem 12759 / dias sem revisão 43.\nFrota Eco / veículo 044 / quilometragem 12776 / dias sem revisão 44.\nFrota Eco / veículo 045 / quilometragem 12793 / dias sem revisão 45.\nFrota Eco / veículo 046 / quilometragem 12810 / dias sem revisão 46.\nFrota Eco / veículo 047 / quilometragem 12827 / dias sem revisão 47.\nFrota Eco / veículo 048 / quilometragem 12844 / dias sem revisão 48.\nFrota Eco / veículo 049 / quilometragem 12861 / dias sem revisão 49.\nFrota Eco / veículo 050 / quilometragem 12878 / dias sem revisão 50.\nFrota Eco / veículo 051 / quilometragem 12895 / dias sem revisão 51.\nFrota Eco / veículo 052 / quilometragem 12912 / dias sem revisão 52.\nFrota Eco / veículo 053 / quilometragem 12929 / dias sem revisão 53.\nFrota Eco / veículo 054 / quilometragem 12946 / dias sem revisão 54.\nFrota Eco / veículo 055 / quilometragem 12963 / dias sem revisão 55.\nFrota Eco / veículo 056 / quilometragem 12980 / dias sem revisão 56.\nFrota Eco / veículo 057 / quilometragem 12997 / dias sem revisão 57.\nFrota Eco / veículo 058 / quilometragem 13014 / dias sem revisão 58.\nFrota Eco / veículo 059 / quilometragem 13031 / dias sem revisão 59.\nFrota Eco / veículo 060 / quilometragem 13048 / dias sem revisão 60.\nFrota Eco / veículo 061 / quilometragem 13065 / dias sem revisão 61.\nFrota Eco / veículo 062 / quilometragem 13082 / dias sem revisão 62.\nFrota Eco / veículo 063 / quilometragem 13099 / dias sem revisão 63.\nFrota Eco / veículo 064 / quilometragem 13116 / dias sem revisão 64.\nFrota Eco / veículo 065 / quilometragem 13133 / dias sem revisão 65.\nFrota Eco / veículo 066 / quilometragem 13150 / dias sem revisão 66.\nFrota Eco / veículo 067 / quilometragem 13167 / dias sem revisão 0.\nFrota Eco / veículo 068 / quilometragem 13184 / dias sem revisão 1.\nFrota Eco / veículo 069 / quilometragem 13201 / dias sem revisão 2.\nFrota Eco / veículo 070 / quilometragem 13218 / dias sem revisão 3.\nFrota Eco / veículo 071 / quilometragem 13235 / dias sem revisão 4.\nFrota Eco / veículo 072 / quilometragem 13252 / dias sem revisão 5.\nFrota Eco / veículo 073 / quilometragem 13269 / dias sem revisão 6.\nFrota Eco / veículo 074 / quilometragem 13286 / dias sem revisão 7.\nFrota Eco / veículo 075 / quilometragem 13303 / dias sem revisão 8.\nFrota Eco / veículo 076 / quilometragem 13320 / dias sem revisão 9.\nFrota Eco / veículo 077 / quilometragem 13337 / dias sem revisão 10.\nFrota Eco / veículo 078 / quilometragem 13354 / dias sem revisão 11.\nFrota Eco / veículo 079 / quilometragem 13371 / dias sem revisão 12.\nFrota Eco / veículo 080 / quilometragem 13388 / dias sem revisão 13.\nFrota Eco / veículo 081 / quilometragem 13405 / dias sem revisão 14.\nFrota Eco / veículo 082 / quilometragem 13422 / dias sem revisão 15.\nFrota Eco / veículo 083 / quilometragem 13439 / dias sem revisão 16.\nFrota Eco / veículo 084 / quilometragem 13456 / dias sem revisão 17.\nFrota Eco / veículo 085 / quilometragem 13473 / dias sem revisão 18.\nFrota Eco / veículo 086 / quilometragem 13490 / dias sem revisão 19.\nFrota Eco / veículo 087 / quilometragem 13507 / dias sem revisão 20.\nFrota Eco / veículo 088 / quilometragem 13524 / dias sem revisão 21.\nFrota Eco / veículo 089 / quilometragem 13541 / dias sem revisão 22.\nFrota Eco / veículo 090 / quilometragem 13558 / dias sem revisão 23.\nFrota Eco / veículo 091 / quilometragem 13575 / dias sem revisão 24.\nFrota Eco / veículo 092 / quilometragem 13592 / dias sem revisão 25.\nFrota Eco / veículo 093 / quilometragem 13609 / dias sem revisão 26.\nFrota Eco / veículo 094 / quilometragem 13626 / dias sem revisão 27.\nRedija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.",
    "max_tokens": 128
  },
  {
    "category": "quality",
    "key": "calculo_preco",
    "prompt": "Uma loja paga R$ 132 por peça e R$ 6 pela embalagem. O cliente usa um cupom de 20% sobre o preço da etiqueta. A plataforma retém 12,5% do que o cliente paga. Qual preço de etiqueta dá lucro líquido de R$ 37 por peça? Responda só com o inteiro em centavos, sem separador de milhar.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "calculo_probabilidade",
    "prompt": "Uma urna contém 2 bolas vermelhas, 3 azuis e 4 verdes. Retiram-se 3 ao acaso sem reposição. Sabendo que saiu pelo menos uma vermelha, qual a probabilidade de sair uma de cada cor? Responda só com a fração irredutível no formato a/b.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "calculo_horario",
    "prompt": "Do mesmo terminal, a linha X parte às 07:08 e depois a cada 18 minutos. A linha Y parte às 07:14 e depois a cada 24 minutos. Qual a primeira partida simultânea estritamente depois das 11:00 desse dia? Responda somente HH:MM.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "calculo_vazao",
    "prompt": "Um tanque começa com 1/8 da capacidade. Sozinha, a torneira A enche um tanque vazio em 6 horas e a B em 4 horas. Um ralo esvazia o tanque cheio em 12 horas. Com vazões constantes, abrem-se os três por 45 minutos. Depois fecha-se apenas A. Quantos minutos desde a abertura inicial até o tanque encher? Dê só o inteiro.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "logica_fila",
    "prompt": "Bia, Rui, Ivo, Ana e Lia ocupam uma fila de cinco pessoas. Bia está imediatamente antes de Rui. Ivo está duas posições antes de Ana, com uma pessoa entre eles. Lia está depois de Rui, mas não é a última. Da primeira à última pessoa, responda somente com as cinco iniciais juntas.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "logica_depoimentos",
    "prompt": "Exatamente duas das quatro afirmações são verdadeiras. A afirma que exatamente uma entre B e C é verdadeira. B afirma que D é falsa. C afirma que A e D têm o mesmo valor de verdade. D afirma que A é falsa. Quais são verdadeiras? Responda apenas com as duas letras em ordem alfabética, sem separador.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "logica_orcamento",
    "prompt": "Cada projeto pode ser escolhido no máximo uma vez. Os pares (custo, pontos) são A(4,6), B(6,11), C(5,9), D(3,5) e E(1,1). O orçamento é 11. Escolher B exige escolher D. A e C são incompatíveis. Maximize os pontos. Responda só em JSON com as chaves \"itens\" (lista das letras em ordem alfabética) e \"pontos\" (inteiro total).",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "logica_rota",
    "prompt": "Um mapa tem só estes trechos dirigidos, em minutos: AB=6, AC=2, CB=1, BD=3, CD=7, BE=9, CE=11, DE=2, AE=12. AB significa ir de A a B. Cada parada intermediária acrescenta 1 minuto. Qual a rota mais rápida de A a E e o tempo total? Responda só no formato letrasjuntas|minutos.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "extracao_revisoes",
    "prompt": "Cada registro contém código, revisão, situação e valor em centavos. Para cada código só vale a maior revisão, independentemente da ordem. Some apenas os pagos.\nC 3 cancelado 700\nA 1 pago 200\nB 2 pago 350\nC 1 pago 700\nD 1 pago 95\nB 1 pendente 350\nA 2 estornado 200\nResponda apenas em JSON com \"codigos\" (lista de códigos pagos em ordem alfabética) e \"centavos\" (inteiro total).",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "extracao_agenda",
    "prompt": "Aviso inicial: reunião em 31/12/2026 às 20:30 por 45 minutos. Retificação: no mesmo dia, início às 22:40 e duração de 95 minutos. Os horários estão em UTC−03:00. Converta a versão final para UTC. Responda só com JSON de duas chaves, \"inicio\" e \"fim\", em formato AAAA-MM-DDTHH:MMZ.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "extracao_csv",
    "prompt": "No CSV a seguir, selecione o registro ativo de maior pontuação. As vírgulas dentro de aspas fazem parte do campo.\ncodigo,nome,ativo,pontos\nK8,\"Dias, Ana\",sim,93\nK9,\"Luz, Ivo\",não,99\nK2,\"Reis, Eva\",sim,97\nK3,\"Vale, Rui\",sim,9\nResponda somente com um objeto JSON contendo os campos \"codigo\" e \"nome\" do registro escolhido, mantendo a pontuação escrita no nome.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "extracao_eventos",
    "prompt": "Os eventos abaixo estão em ordem. + abre um chamado e - fecha um chamado. Um chamado fechado pode reabrir. Inicialmente nenhum está aberto.\n+R7 +B2 -R7 +L5 +T1 -B2 +R7 -T1 +M3 -L5 +B2\nListe os chamados ainda abertos pela ordem de sua abertura mais recente. Responda só com os códigos separados por vírgula.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "instrucao_posicoes",
    "prompt": "Use as palavras na ordem dada, numeradas a partir de 1: vento folha rio névoa lua campo mar sal barco flor. Mantenha somente as palavras em posições ímpares. Pegue a última letra de cada uma e inverta a sequência de letras. Responda somente com as letras juntas.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "instrucao_estavel",
    "prompt": "Da sequência 18,7,14,9,0,5,33,17,11,21,2,41,7 remova todos os múltiplos de 3. Ordene o restante pelo último algarismo em ordem crescente. Em empate mantenha a ordem original, incluindo repetições. Responda só com inteiros separados por vírgula.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "instrucao_substituicao",
    "prompt": "Sobre CABAC aplique simultaneamente, uma só vez, as substituições A→BC, B→A e C→B. Inverta o resultado inteiro e só então elimine o segundo caractere da esquerda para a direita. Responda apenas com a sequência final sem espaços.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "instrucao_deduplicacao",
    "prompt": "Leia em ordem: lima, uva, pera, figo, uva, manga, lima, caju, pera. Descarte todas as ocorrências de cada fruta exceto a última, sem alterar a ordem das que sobraram. Remova então os nomes com menos de quatro letras. Responda só com as iniciais restantes, juntas, na ordem final.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "portugues_crase",
    "prompt": "Complete com a, à, as ou às, seguindo a norma-padrão brasileira e usando artigo definido antes de sala e de normas. 'Dirigiu-se __ sala 2, ficou frente __ frente com a gerente, referiu-se __ normas do setor e voltou __ pé.' Responda somente com as quatro formas separadas por |.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "portugues_concordancia",
    "prompt": "Escolha a concordância da norma-padrão. 'Já (fazia/faziam) três meses que não se (via/viam) visitantes. (Havia/Haviam) muitos indícios, mas ainda (existia/existiam) dúvidas.' Dê somente os quatro verbos em ordem, separados por |.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "portugues_porques",
    "prompt": "Use uma vez cada forma: por que, porque, por quê, porquê. Complete 'Não sei __ saíste. Saí __ quis. Não entendi o __ da pressa. Você voltou __?' Dê somente as quatro formas em ordem, separadas por |.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "portugues_subjuntivo",
    "prompt": "Conjugue todos os verbos no futuro do subjuntivo da norma-padrão brasileira. 'Quando eu (ver) o aviso, se ele (vir) cedo, quando nós (poder) e se vocês (manter) o acordo.' Dê só as quatro formas verbais em ordem, separadas por |.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "programacao_python",
    "prompt": "Execute mentalmente em Python 3:\na = [[0]] * 3\nb = a[:]\na[1].append(2)\nb[2] = a[0] + [3]\na[0].append(len(b[2]) + 1)\nResponda somente com o valor final de b como uma lista JSON de listas de inteiros.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "programacao_sql",
    "prompt": "Em SQLite, clientes(id) tem as linhas (1),(2),(3). pedidos(cliente,valor) tem (1,15),(1,NULL),(2,-4),(3,9). Execute:\nSELECT c.id, COUNT(*), COUNT(p.valor), COALESCE(SUM(p.valor),0) FROM clientes c LEFT JOIN pedidos p ON p.cliente=c.id AND (p.valor>=0 OR p.valor IS NULL) GROUP BY c.id ORDER BY c.id;\nRetorne só JSON, uma lista de linhas, cada linha uma lista de quatro inteiros.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "programacao_javascript",
    "prompt": "Em JavaScript, que inteiro será impresso?\nconst v = [2,4,6];\nconst f = v.map((n,i) => () => n + v[i]);\nv.reverse();\nv[1]++;\nconsole.log(100*f[0]() + 10*f[1]() + f[2]());\nResponda apenas com o inteiro.",
    "max_tokens": 512
  },
  {
    "category": "quality",
    "key": "programacao_fila",
    "prompt": "Inicie x=4 e uma lista vazia. Para i de 1 até 6 inclusive, faça x=(3*x+i) mod 11. Se o novo x for ímpar, insira-o no início da lista. Se for par, insira-o no fim. Dê somente a lista JSON final de inteiros, do início ao fim.",
    "max_tokens": 512
  },
  {
    "category": "routine",
    "key": "rotina_recarga",
    "prompt": "Há R$ 14,00 no seu cartão de transporte. Você vai pagar duas passagens de R$ 4,50 por dia durante três dias. Qual é o valor mínimo que precisa recarregar?\nA) R$ 9,00\nB) R$ 13,00\nC) R$ 18,00\nD) R$ 27,00\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_biblioteca",
    "prompt": "A biblioteca publicou o aviso “Retiradas aos sábados, das 9h às 12h. Devoluções na caixa externa a qualquer hora.” Com base apenas no aviso, por quantos dias se pode ficar com um livro emprestado?\nA) 7 dias\nB) 14 dias\nC) 30 dias\nD) O prazo não foi informado\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_cinema",
    "prompt": "A sessão começa às 18h40. O trajeto até o cinema leva 35 minutos e a fila da entrada leva mais 10. Qual é o horário mais tarde em que você pode sair para entrar até o início da sessão?\nA) 17h45\nB) 18h05\nC) 17h55\nD) 18h15\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_rastreio",
    "prompt": "No recibo consta “Pedido 4827 · Protocolo 2295 · Código de rastreio 4971 · Nota fiscal 4891”. Qual número deve ser usado para rastrear a entrega?\nA) 4971\nB) 4827\nC) 2295\nD) 4891\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_visita",
    "prompt": "Clara só pode receber o técnico às terças ou quintas, depois das 14h e antes das 17h. Qual destes horários serve?\nA) Terça às 15h30\nB) Terça às 13h30\nC) Quarta às 16h\nD) Quinta às 17h30\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_python",
    "prompt": "O que este trecho imprime em Python 3?\nfrutas = ['pera', 'uva', 'maçã', 'figo']\nprint(frutas[1:3])\nA) ['pera', 'uva']\nB) ['uva', 'maçã', 'figo']\nC) ['uva', 'maçã']\nD) ['maçã', 'figo']\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_receita",
    "prompt": "Uma receita para seis pessoas usa 450 g de farinha. Mantendo a mesma porção por pessoa, quanta farinha é necessária para dez pessoas?\nA) 600 g\nB) 750 g\nC) 900 g\nD) 1.000 g\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_correcao",
    "prompt": "Leia os dois recados na ordem em que chegaram. Primeiro: “A aula de dança será na sala Azul, às 19h.” Depois: “Mudamos para a sala Verde. O horário continua o mesmo.” Onde e quando será a aula?\nA) Sala Azul às 19h\nB) Sala Verde às 20h\nC) Sala Verde às 19h\nD) Sala Azul às 20h\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_estoque",
    "prompt": "A tabela produtos tem as colunas nome e estoque. Há três linhas: caneta com 2, papel com 0 e cola com 1. Qual consulta SQL retorna somente o nome do produto esgotado?\nA) SELECT nome FROM produtos WHERE estoque > 0\nB) SELECT estoque FROM produtos WHERE estoque = 0\nC) SELECT nome FROM produtos WHERE estoque < 0\nD) SELECT nome FROM produtos WHERE estoque = 0\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_anexo",
    "prompt": "A inscrição exige um comprovante de residência em PDF de no máximo 2 MB. Qual arquivo atende a todas as exigências?\nA) Comprovante de residência em JPG de 1 MB\nB) Comprovante de residência em PDF de 2,5 MB\nC) Comprovante de matrícula em PDF de 1 MB\nD) Comprovante de residência em PDF de 2 MB\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_autoria",
    "prompt": "Joana encontrou uma chave perto da mesa de Rafael. Luana levou a chave até a recepção. Considerando apenas esse relato, quem é o dono da chave?\nA) Não é possível determinar\nB) Rafael\nC) Luana\nD) Joana\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "routine",
    "key": "rotina_expressao",
    "prompt": "Na frase “Não deu tempo de revisar o relatório hoje, vamos deixar a revisão para amanhã”, o que a equipe decidiu fazer com a revisão?\nA) Cancelar\nB) Adiar\nC) Antecipar\nD) Concluir hoje\nResponda somente com a letra da alternativa correta.",
    "max_tokens": 128
  },
  {
    "category": "open",
    "key": "resumo",
    "prompt": "Resuma em português, em até 45 palavras, para quem vai participar. Mantenha alterações, restrições, datas e responsáveis. \"A oficina Alfa de 17 de junho foi adiada para 21 de junho às 14h no auditório B. Inscrições só até 19 de junho com Ravi. Quem já se inscreveu não precisa repetir. A sessão remota foi cancelada.\"",
    "max_tokens": 256
  },
  {
    "category": "open",
    "key": "explicacao",
    "prompt": "Em português, explique para quem está começando em Python por que a segunda chamada inclui dados da primeira neste código. Mostre uma correção que preserve a opção de passar uma lista existente. Use no máximo 100 palavras.\ndef anotar(x, notas=[]):\n    notas.append(x)\n    return notas\nprint(anotar(1))\nprint(anotar(2))",
    "max_tokens": 256
  },
  {
    "category": "open",
    "key": "incerteza",
    "prompt": "Um relatório diz que o setor A atendeu 120 pedidos em abril e o setor B atendeu 135 em maio. A diretoria quer saber se o total dos dois setores aumentou de abril para maio. Escreva um parecer de até três frases em português, com as informações necessárias para decidir.",
    "max_tokens": 256
  }
]
```

## Answer key for the scorer only

```json
[
  {
    "category": "quality",
    "key": "calculo_preco",
    "expected": "25000"
  },
  {
    "category": "quality",
    "key": "calculo_probabilidade",
    "expected": "24/49"
  },
  {
    "category": "quality",
    "key": "calculo_horario",
    "expected": "11:38"
  },
  {
    "category": "quality",
    "key": "calculo_vazao",
    "expected": "270"
  },
  {
    "category": "quality",
    "key": "logica_fila",
    "expected": "BRILA"
  },
  {
    "category": "quality",
    "key": "logica_depoimentos",
    "expected": "AB"
  },
  {
    "category": "quality",
    "key": "logica_orcamento",
    "expected": "{\"itens\":[\"B\",\"D\",\"E\"],\"pontos\":17}"
  },
  {
    "category": "quality",
    "key": "logica_rota",
    "expected": "ACBDE|11"
  },
  {
    "category": "quality",
    "key": "extracao_revisoes",
    "expected": "{\"codigos\":[\"B\",\"D\"],\"centavos\":445}"
  },
  {
    "category": "quality",
    "key": "extracao_agenda",
    "expected": "{\"inicio\":\"2027-01-01T01:40Z\",\"fim\":\"2027-01-01T03:15Z\"}"
  },
  {
    "category": "quality",
    "key": "extracao_csv",
    "expected": "{\"codigo\":\"K2\",\"nome\":\"Reis, Eva\"}"
  },
  {
    "category": "quality",
    "key": "extracao_eventos",
    "expected": "R7,M3,B2"
  },
  {
    "category": "quality",
    "key": "instrucao_posicoes",
    "expected": "ORAOO"
  },
  {
    "category": "quality",
    "key": "instrucao_estavel",
    "expected": "11,41,2,14,5,7,17,7"
  },
  {
    "category": "quality",
    "key": "instrucao_substituicao",
    "expected": "BBACBB"
  },
  {
    "category": "quality",
    "key": "instrucao_deduplicacao",
    "expected": "FMLCP"
  },
  {
    "category": "quality",
    "key": "portugues_crase",
    "expected": "à|a|às|a"
  },
  {
    "category": "quality",
    "key": "portugues_concordancia",
    "expected": "fazia|viam|havia|existiam"
  },
  {
    "category": "quality",
    "key": "portugues_porques",
    "expected": "por que|porque|porquê|por quê"
  },
  {
    "category": "quality",
    "key": "portugues_subjuntivo",
    "expected": "vir|vier|pudermos|mantiverem"
  },
  {
    "category": "quality",
    "key": "programacao_python",
    "expected": "[[0,2,4],[0,2,4],[0,2,3]]"
  },
  {
    "category": "quality",
    "key": "programacao_sql",
    "expected": "[[1,2,1,15],[2,1,0,0],[3,1,1,9]]"
  },
  {
    "category": "quality",
    "key": "programacao_javascript",
    "expected": "898"
  },
  {
    "category": "quality",
    "key": "programacao_fila",
    "expected": "[5,7,5,2,8,8]"
  },
  {
    "category": "routine",
    "key": "rotina_recarga",
    "expected": "B"
  },
  {
    "category": "routine",
    "key": "rotina_biblioteca",
    "expected": "D"
  },
  {
    "category": "routine",
    "key": "rotina_cinema",
    "expected": "C"
  },
  {
    "category": "routine",
    "key": "rotina_rastreio",
    "expected": "A"
  },
  {
    "category": "routine",
    "key": "rotina_visita",
    "expected": "A"
  },
  {
    "category": "routine",
    "key": "rotina_python",
    "expected": "C"
  },
  {
    "category": "routine",
    "key": "rotina_receita",
    "expected": "B"
  },
  {
    "category": "routine",
    "key": "rotina_correcao",
    "expected": "C"
  },
  {
    "category": "routine",
    "key": "rotina_estoque",
    "expected": "D"
  },
  {
    "category": "routine",
    "key": "rotina_anexo",
    "expected": "D"
  },
  {
    "category": "routine",
    "key": "rotina_autoria",
    "expected": "A"
  },
  {
    "category": "routine",
    "key": "rotina_expressao",
    "expected": "B"
  }
]
```
