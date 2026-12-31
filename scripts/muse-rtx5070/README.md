# RTX 5070 inference lab

[Português (Brasil)](README.pt-BR.md) · [Independent Strata CUDA runner](../../docs/integration/rtx5070-synthetic.md) · [Historical prefill measurements](../../docs/integration/rtx5070-prefill.md)

These local experiments run separately from MLX Pilot's distributed Chat and Agent. They use local text and never execute model-generated code.

- [Next Mac mini run](mac/PROXIMA-RODADA.en.md) and [cross-platform Rust client](runner/README.md).
- [Strata 0.2.32 and 0.2.37 with identical Qwen4 weights](../../docs/strata-0.2.37-rtx5070.md), covering prefill, first token, first visible answer and generation with MTP 3 or DFlash 2.
- [Qwen4 and Muse Q4](../../docs/muse-glimmer-vs-qwen4-rtx5070.md), [IQ2_XS and IQ2_XXS](../../docs/muse-glimmer-vram-moe-rtx5070.md) and [21 series](../../docs/benchmarks/muse-rtx5070-2026-12-19/README.md).
- [52-layer MoE](../../docs/muse-moe-rtx5070.md), [graph patch](moe/muse.patch) and [paired results](../../docs/benchmarks/muse-moe-rtx5070/README.md).

## Shared historical protocol

[Mac mini instructions in English](mac/PROMPT-MAC-MINI.en.md) · [Qwen4 M4 instructions in English](mac/PROMPT-QWEN4-MAC-M4.en.md)

Use the original protocol files when verifying historical hashes. The English editions explain those experiments and preserve the original test inputs.

The Mac directory holds nine files unpacked from `Muse-Qwen4-Mac-mini.zip` and the next run plan. The initial [PR #84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) used the historical suite. The [Windows suite](mac/suite.json) fixes 25 main and four probe requests including one warm-up each. Its SHA-256 is `c03ad2e92e06735272ed269edf7da2621e2912b965675ad8aa195f323619e462`. Texts and answer keys are synthetic or public. Keep answer keys out of prompts.

Run from the Pilot root with Rust and PowerShell 7.4+.

```sh
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
pwsh -NoProfile -File scripts/muse-rtx5070/moe/verify.ps1 -Published
```

## Historical Windows setup

Use a clean Git checkout with history, Rust, PowerShell 7.4+, NVIDIA drivers and nvidia-smi. For these older collectors set `MLX_PILOT_DATA_DIR` to the absolute Pilot data folder. Verify machine-specific paths and hashes first. The independent synthetic runner uses its own isolated copy.

- Extract DLLs and executables from both CUDA 13.5 archives of [b13514](https://github.com/ggml-org/llama.cpp/releases/tag/b13514) into `scripts/muse-rtx5070/llama/`. Check [llama.json](llama.json).
- Review [weights](weights.json), [drafter](draft.json), [IQ2_XS](small/IQ2_XS.json) and [IQ2_XXS](small/IQ2_XXS.json). GGUF files belong under `models/muse-glimmer-1.5-30b-ud-<lowercase-quant>/` in the data folder. Place the Q4 helper in `scripts/muse-rtx5070/drafter/`.
- Collectors expect `target/debug/compare-muse.exe`. Set `$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'` and run `cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml`.
- The historical Qwen4 baseline needs Strata 0.2.32 with Control and its bundled Python. Run `qwen/session.ps1 -CheckOnly`. Failure means profile or engine equivalence cannot be established. Preserve the user's profile.
- Choose fresh run names. Keep sessions, responses, large files and logs outside Git. Logs may contain private paths. Sources exclude weights, trained parameters, caches, binaries and keys.

The [first FFN CPU experiment](small/layer/README.md) preceded full network testing. The [experimental patch](moe/muse.patch) uses llama.cpp under its [original license](moe/LICENSE.llama.cpp). Both corpus files preserve Pilot bytes as described in the MoE report.
