# Activations for calibrating Muse 1.5

English · [Português (Brasil)](README.pt-BR.md)

The experiments use the IQ2_XXS GGUF with SHA-256 `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339` and llama.cpp b13514. Both captures from the dense teacher used the original DLLs on Windows x64 with an RTX 5070, 53 of 53 layers on CUDA and the input embedding on the host. See `capture.err` and `../teacher/capture.err` for the actual settings and allocations. The capture runs independently of the interactive server and text generation.

## Data

The `corpus.ps1` script reads documents from Pilot commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` through Git and records paths and hashes in `sources.csv`. Use PowerShell 7.4 or later to preserve the bytes. Each session uses the first 512 tokens of a document, with the initial special tokens defined by the vocabulary and without interpreting control markup in the text. The program clears the entire KV cache before each session and rejects duplicate full sequences.

Training uses 4,096 tokens in eight sessions.

1. `docs/local-runtime-doctor.pt-BR.md`
2. `docs/plugin-platform.pt-BR.md`
3. `docs/channel-bridge-protocol-v1.pt-BR.md`
4. `docs/agent_architecture.md`
5. `docs/ooda-runtime.md`
6. `crates/core/src/lib.rs`
7. `crates/providers/llamacpp/src/lib.rs`
8. `crates/daemon/src/runtime_doctor.rs`

The holdout uses 1,024 tokens in two sessions.

1. `docs/brand-identity.pt-BR.md`
2. `crates/daemon/src/lib.rs`

The holdout contains different documents from the same repository. It cannot assess generalization to other domains. If you use it to select hyperparameters, report it as validation.

## Format

Each binary file contains one row per token in document and position order, stored as little-endian FP32 without a header. For each of the 52 layers L from 0 to 51, the evaluation callbacks capture the following data.

- `x-L.bin` contains 6,656 elements per row of the `ffn_norm-L` input after FFN normalization.
- `y-L.bin` contains 78 elements per row. Each element is the sum of squares of 256 contiguous channels of `ffn_swiglu-L`, accumulated in FP64 and saved in FP32. This approximates group importance before the output projection and excludes interactions between projected contributions.
- The `run-z.ps1` mode makes another pass over the same tokens and writes `z-L.bin` with 6,656 elements per row of `ffn_post_norm-L` before the residual addition. The dense reference series is in `../teacher/{train,test}`. The student must use the teacher’s vocabulary and start-token policy.

The batch and microbatch each have 128 positions. All positions request output so that the final layer retains all 128 rows. Checks cover names, types, dimensions, contiguity, counts per batch, finite values, nonempty buffers and final sizes. Directories move out of `.pending` only after capture finishes.

Z mode also accepts a contiguous integer `pilot_route-L` tensor of shape k × 128 and counts selections of each expert in `routes.csv` by session group (train or test) and layer. For a routed layer, it checks that k is between 1 and 13, each token has distinct IDs in the range 0..12, the token count matches expectations and total selections equal k times that count. Layers without the callback appear with k equal to zero. The original teacher capture predates this routing instrumentation and has no CSV. Never use speed measurements taken during callbacks as benchmarks.

## Reproduction

Use PowerShell 7.4+, Git, MSVC x64 and the experiment’s local file layout under `scripts/muse-rtx5070/moe`. Start with a fresh working copy and prepare the original model, source tree and import libraries in advance.

```powershell
Set-Location scripts\muse-rtx5070\moe\capture
.\build.ps1
.\corpus.ps1
.\run.ps1
$gguf = "$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf"
.\run-z.ps1 -Runtime ..\..\llama -Model $gguf -Dest ..\teacher
.\run-z.ps1 -Runtime ..\bin -Model $modeloConvertido -Dest ..\student
```

Before the final call, set `$modeloConvertido` to the absolute path of the student GGUF. Use new destinations and only trusted local DLLs. The scripts install nothing globally. Raw training and test data are large and can be regenerated.
