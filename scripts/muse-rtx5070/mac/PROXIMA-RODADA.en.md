# Next round on the M4 Mac mini

> **English reading edition.** The [original Portuguese follow-up plan](PROXIMA-RODADA.md) is the protocol source for this round. The commands, identifiers and references to benchmark inputs are unchanged.

In MLX-Pilot/MLX-Pilot, continue draft PR [#84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84). The goal is to compare Muse under the same conditions as on Windows and determine whether any variant improves the experience with 24 GB of unified memory. Work in Portuguese and record actual results, including failures.

## Sync without losing work

Follow AGENTS.md. Inspect the remote, status and worktrees before making any Git changes. Run `git fetch origin --prune`. If the working tree is clean and the branch still matches the open PR, use the commands below. Preserve any local changes and use a clean worktree if necessary. Never force a reset or push. If the PR has already been merged, use a new test branch based on the current main branch.

```sh
git switch feat/muse-qwen-m4
git pull --ff-only origin feat/muse-qwen-m4
git merge --no-edit origin/main
```

Read the [original protocol](PROMPT-MAC-MINI.md), the [suite](suite.json), the seven `windows-*` JSONL files, the three `docs/muse-*.md` reports and the `docs/benchmarks/muse-qwen-m4` folder. This plan supplements the earlier instructions and takes priority for the new round. After checking the files, update the outstanding ZIP item in the Mac report. The old M4 plan and the Windows series share eight pairs with identical text and limits, five short and three long. Matching text and limits do not guarantee the same template or reasoning mode. Preserve the previous series and keep new measurements separate.

## First, measure with the same protocol

1. Record the chip, GPU cores, RAM, macOS, runtime build and hashes of the GGUF files and template. Leave profiles, drivers and Pilot defaults unchanged. Record available memory, pressure, swap and disk space before and after. Finish downloads before measuring. Run one model at a time on loopback without tool access or execution of generated code. If pressure becomes critical, stop the workload and record the reason.
2. Prioritize [Muse 1.5 UD-IQ2_XXS](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf) with SHA-256 `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339`. Test llama.cpp b13514 arm64 with Metal. Inspect the log for CPU fallback and identify any operations or layers that cause it. Also compare with b13519 if available. Use the original template with low reasoning, without forcing a direct answer. Use context 4096, one sequence, F16 KV, temperature 0, seed 42, prompt caching off, batch 256, microbatch 128 and Flash Attention when available. Record deviations. Never use the Windows CUDA flags on the Mac.
3. Build the [Rust client](../runner/README.md) before taking measurements. Configure the local alias `muse` and a free port. Run the example from the repository root with the server already active on 18087.

```sh
manifest=scripts/muse-rtx5070/runner/Cargo.toml
cargo test --locked --manifest-path "$manifest"
cargo build --locked --manifest-path "$manifest"
cargo run --locked --manifest-path "$manifest" -- 18087 low probe m4-xxs-probe.jsonl
cargo run --locked --manifest-path "$manifest" -- 18087 low main m4-xxs-main-a.jsonl
```

4. Repeat the control with the same Mac Q4, first without DFlash2 and then with it set to three proposals. Keep quantizations and reasoning modes separate when attributing gains to drafting. Separate the direct-answer test from the low protocol. Run two independent rounds, reversing the finalists' order. Each `main` includes one discarded warm-up, five short inputs, five long inputs, code, a previously unseen prompt, three lists of ten products and nine verifiable questions. Use new output destinations. When visible answers are missing, run `visible` separately to measure the five long inputs with a 512-token output budget. Identify gains from kernels, weight precision or discarding reasoning separately.
5. For Qwen4, repeat Q2_K with and without MTP and 3-bit oMLX. Prioritize comparisons of time to a useful answer, accuracy and resource use. Use the client from PR #84 for the 23 historical cases. For the new suite, adapt the Rust client in isolation if necessary. The Windows client's qwen modes use Strata-specific ID and authentication. Never send credentials to external endpoints. Record any results that cannot be compared.

## Then investigate MoE on Metal

The Windows model retained all 78 weight blocks and computed 77 per token. It ran more slowly and saved no VRAM. Do not assume memory savings on the Mac. In b13514, check Metal support for `ggml_mul_mat_id` with the actual GGUF tensor types and for top-k selection. Run a small numerical test first. If the backend is compatible and there is enough room, build the [patch](../moe/muse.patch) in an isolated tree and follow the [full procedure](../../../docs/muse-moe-rtx5070.md). Adapt only the build and data collection for arm64. Do not load the Windows DLL. Git contains the sources and hashes and excludes trained weights. Treat a student model trained on the Mac as a new variant unless the final SHA matches.

Test the dense model and the control with all experts in the same build before comparing the student. Measure routing across all 52 layers and repeat paired perplexity, KL, top-1 agreement and the generation suite. If the backend falls back to the CPU, identify the operation, cost and impact. If lower resource use is the goal, prioritize dense quantization and separately test compatible quantized KV or partial loading with quality checks. If support or resources are insufficient, record the blocker and complete the dense tests.

## Publish

Record results in a new dated subfolder of `docs/benchmarks/muse-qwen-m4`. Publish a table, commands, versions, hashes, sanitized JSONL files, limits and failures. Show medians for prefill and decode, TTFT, time to first visible text, duration, tokens, correct answers, valid JSON, draft acceptance, pressure, peak memory and swap change. Deduct shared memory before adding RSS and Metal allocation. Distinguish short series from repeated measurements. Preserve the PR's original data. Exclude weights, private responses, caches, access tokens and personal paths from published material.

Run the relevant tests, formatting, Clippy and hash validation. Stop the lab processes. Commit and push only the working branch, update the draft PR and verify the remote SHA and CI. Do not merge the PR into main or publish a release. Return the links, usage recommendation and whether performance improved at the same quality level.
