# Muse Glimmer 1.5 as an MoE on the RTX 5070

English · [Português (Brasil)](muse-moe-rtx5070.pt-BR.md)

Local experiment on December 19, 2026, using Windows x64, a 12 GB RTX 5070, an i5-11400F and 32 GB of RAM. MLX Pilot continues to use its Qwen4 profile. Dense IQ2_XXS remains the recommended Muse variant.

## Results and limits

The experimental GGUF `scripts/muse-rtx5070/moe/pair-stable.gguf` has **52 conditionally routed FFNs** and occupies 10,743,366,496 bytes. The conversion runs the full text model. The original 10,740,580,128 bytes of IQ2_XXS weights remain intact. The additional 2,786,368 bytes include routers, biases and metadata.

Training covered the routers and the per-channel gains of the post-FFN normalization layers. Expert specialization comes from grouping FFN blocks by activation and selecting them per token. The quantized projection matrices stayed frozen. The experiment included no continued pretraining of the 30B model and gives no guarantee of semantic specialization, such as one expert for code and another for Portuguese.

## Design rationale

[Sparse Upcycling](https://arxiv.org/abs/2212.05055) starts with a dense checkpoint, replicates FFNs and continues training. [NVIDIA’s upcycling study](https://arxiv.org/abs/2410.07524) also investigates granularity, scaling and initialization. Duplicating projections increases the size of the resident weights even with few active routes. On this computer, the dense weights already use more than 10 GiB. Skipping computations saves operations, but the next token may need another expert. Moving those weights off the GPU would introduce additional PCIe traffic.

I followed [MoEfication](https://arxiv.org/abs/2110.01786) and the GLU activation analysis in [ExpertWeaver](https://arxiv.org/abs/2602.15521). I wrote a custom implementation for the quantized blocks of this Muse model. The output of a down projection can be expressed as the sum of contributions from subsets of channels. For each block of 256 channels, I moved the gate and up rows together with the down columns. I kept the original quantization of the blocks. The router selects the contributions, and normalization follows the sum. A softmax-weighted average here would change the scale and meaning of the terms.

I started with the [Muse implementation in llama.cpp b13514](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp). The local patch requires the `pilot.muse.additive_partition` key, validates the layout, loads the three-dimensional expert weights and uses `ggml_argsort_top_k`, `ggml_mul_mat_id` and SwiGLU. The load log and route ID callback allow verification that conditional computation took place. I checked the MSVC-built DLL against the distribution’s 285 exported symbols. The CUDA kernels come from GGML. I did not develop a fused CUDA kernel.

## Training and validation

1. I captured actual IQ2_XXS activations in all 52 layers of width 6,656. Each FFN has 19,968 channels, or 78 blocks. Ten documents from commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` supplied 512 positions each, with the KV cache cleared between documents. I used 3,584 positions for fitting, 512 for validation and 1,024 for testing. The list and hashes are in `capture/sources.csv`.
2. In the first conversion, I learned a balanced permutation into 13 groups of six blocks. I trained a regression model per layer to predict each group’s share of post-SwiGLU energy. Selecting 12/13 in all layers reduced omitted energy on the test set from 6.476% with a fixed contiguous selection to 5.560%. Two training runs produced the same 160 files. The flexible variant applies 12/13 only to layers 0, 2, 3, 4, 47, 48, 49 and 50, selected during validation. The remaining layers compute all experts.
3. I fitted 52 × 6,656 post-FFN scales by regularized regression between dense and student outputs. The first distillation reduced squared error on the frozen activations by 6.05%, but attenuated the residuals and **made the reassembled network worse**. The second preserved aggregate training energy per layer and used validation to set the correction strength. The tables below report fresh inference measurements.
4. To keep routing active in all 52 layers with less loss, I trained another architecture. In each layer, the common path uses 76 blocks and a router picks one of the remaining two. Validation selected the pair from the 13 blocks with the lowest training energy and also selected the epoch and averaging weight. Omitted energy fell from 0.9254% with the best fixed decision on the training set to 0.8653% with the router. I repeated both distillation stages for this student. The final configuration uses **77/78 of the channels**. The theoretical savings in FFN projections are only 1.28% before routing costs.

### Distribution fidelity

I used `llama-perplexity` with eight blocks of 512 tokens, one sequence and 2,040 predictions compared per corpus. The first corpus interleaves the Portuguese README and Rust from hardware-fit. I used it to compare architectures. The paired reference comes from stored logits with internal rounding. This explains why its perplexity of 5.5603 differs from the direct estimate of 5.5668. KL divergence is approximate. The [evaluator](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/perplexity.cpp) compares the argmax values in the `Same top p` field. Agreement measures how often the model imitates the dense model, without establishing whether that model solved the task correctly.

| Development | Perplexity ↓ | Mean KL ↓ | Top-1 agreement ↑ |
|---|---:|---:|---:|
| IQ2_XXS reference | 5.5603 | — | — |
| 13/13, reordering control | 5.5723 | 0.000631 | 98.971% |
| 12/13 in all 52 layers | 6.0378 | 0.103245 | 86.373% |
| 12/13 with simple distillation | 6.0911 | 0.121830 | 86.029% |
| 12/13 with energy preservation | 5.9920 | 0.102797 | 87.059% |
| Flexible, eight conditional layers | 5.6169 | 0.015522 | 96.373% |
| Flexible with energy preservation | 5.6118 | 0.015622 | 95.980% |
| Shared + 1/2 | 5.6661 | 0.015003 | 94.902% |
| Shared + 1/2 with energy preservation | 5.6601 | 0.014810 | 94.804% |

The control sums every part. The residual difference is consistent with changes in kernels, blocks and arithmetic order. Bitwise equivalence remains unproven. For the generation test I chose the lowest KL among variants that route a subset in all 52 layers. The flexible version achieved better top-1 agreement on the first corpus with partial routing in eight layers.

The second corpus concatenates `docs/workflows.pt-BR.md` and `crates/engine-builder/src/compiler.rs` from the same commit, preserving the bytes stored in Git. It is separate from the calibration data and the first corpus.

| Second corpus | Perplexity | Change | Mean KL | Top-1 agreement |
|---|---:|---:|---:|---:|
| IQ2_XXS | 3.4809 | — | — | — |
| 12/13 with energy preservation | 3.9229 | +12.70% | 0.117059 | 85.882% |
| Shared + 1/2 | 3.5412 | +1.73% | 0.020458 | 94.020% |
| Shared + 1/2 with energy preservation | 3.5470 | +1.90% | 0.020131 | 94.167% |

Preserving more channels yielded the largest fidelity gain. The second distillation slightly reduced KL on both corpora, with small changes in perplexity and top-1 agreement in different directions. On the second corpus, the evaluator estimated a standard error of 0.52 percentage points for agreement after adjustment. The increase of 0.15 percentage points does not establish a generalizable recovery. Tokens from the same text are correlated, and the sample covers few domains.

After applying the gains, I captured the activations again with the changes propagated through all 52 layers. Aggregate relative L2 on the test set against the dense model fell from 0.157826 to 0.156817, equivalent to 1.27% less squared error. Compare the `relative_l2_before` column in `train/stable-pair/summary.csv` and `train/check-propagated/summary.csv`. The latter file also measures a hypothetical additional correction excluded from the model. All 52 layers switched between both experts in the actual test. Individual counts ranged from 143 to 881 out of 1,024 positions. See `final-z/routes.csv` and `final-z/capture.err`.

## Generation comparison

The same local `llama-server` and DLL ran the dense model and the MoE, one at a time. The text-only binary runs on loopback with `--no-agent`, a 4,096-token context, one sequence, b256/ub128, prompt caching off, F16 KV, Flash Attention, six threads, low reasoning, zero temperature and seed 42. Logs confirm 53/53 layers on the GPU with the input embedding on CUDA0. The Rust client validated streaming, prompt hashes, limits, input tokens and the absence of cached tokens.

An initial dense run ended with connection error 10053. I disabled idle connection reuse in the client and repeated the full series. The comparison uses only two complete runs, dense followed by MoE, each with one discarded warmup and 24 measured responses. The order was fixed. Artifacts were being written to disk during part of the reference run. There were no independent repetitions under separate thermal conditions.

| Scenario | N per model | Dense → MoE decode (tok/s) | Change | Dense → MoE prefill (tok/s) | Dense → MoE TTFT (ms) |
|---|---:|---:|---:|---:|---:|
| Short | 5 | 47.86 → 45.44 | −5.06% | 690.56 → 631.37 | 339 → 372 |
| Long | 5 | 46.36 → 44.33 | −4.38% | 1,226.32 → 1,138.25 | 1,843 → 1,984 |
| Code | 1 | 47.45 → 45.20 | −4.74% | 669.61 → 621.49 | 342 → 370 |
| Unseen | 1 | 47.54 → 45.23 | −4.86% | 656.31 → 632.50 | 345 → 359 |
| JSON, ten products | 3 | 47.51 → 45.08 | −5.11% | 755.06 → 686.80 | 340 → 371 |
| Verifiable answers | 9 | 47.40 → 45.13 | −4.79% | 819.12 → 744.02 | 350 → 385 |

Values are medians by group. Both models answered 9/9 verifiable questions correctly and passed 3/3 JSON list validations. Each list requests ten products. Open-ended responses received no automatic score. With a 128-token limit on long inputs, the dense model produced a visible response in 2/5 cases and the MoE in 1/5. Reasoning consumed the budget in the remaining cases. TTFT measures the time to the first token received, including reasoning. See `results.csv` for time to visible text, duration, tokens and end-to-end throughput. The evidence cannot establish broad quality parity.

| Observed peak | Dense | MoE |
|---|---:|---:|
| Dedicated process VRAM | 10,594 MiB | 10,706 MiB |
| Card VRAM, including the desktop | 10,966 MiB | 11,078 MiB |
| Resident server RAM | 800 MiB | 1,043 MiB |
| Committed private memory | 11,603 MiB | 11,988 MiB |
| GPU temperature | 81.77 °C | 81.85 °C |

The peaks are sampled values. Time until the server was healthy was 12.65 s versus 4.08 s, affected by Windows caching and disk activity. The weight buffer changed from 10,230.49 to 10,233.14 MiB. Dedicated process memory increased by 112 MiB. Additional buffers and the cost of selection, indexed multiplications and summation may explain the regression. Only per-kernel profiling can quantify each contribution.

## Local use and audit

The working folder is `scripts/muse-rtx5070/moe`. The separate launcher `Abrir-Muse-MoE.ps1` starts the adjusted GGUF with the local DLL. It leaves services and MLX Pilot unchanged and stops with Ctrl+C. Use PowerShell 7.4 or later with the other models unloaded. Wait for the model to load and open http://127.0.0.1:18087. Do not expose the port to the network.

```powershell
Set-Location scripts\muse-rtx5070\moe
.\Abrir-Muse-MoE.ps1
```

The format requires the local patch. I kept the GGUF out of the application catalog. Vision, tools, DFlash, adapters and other backends remain unvalidated. This is a local text experiment. The dense model remains available through the previous launcher, `../Abrir-Muse-VRAM.ps1`.

- `hashes.sha256` records the IQ2_XXS and Qwen4 profile hashes, verified against the originals. The SHA-256 of `pair-stable.gguf` is `286ec85f7eb10bdbd591f0bebc0f8052342edd3c6954386b3a3bbf60cfa3dc55`.
- `muse.patch` contains the llama.cpp graph change. `build-tools` uses the release’s native dependencies. `build/manifest.json` identifies the DLL and symbols. `pack.rs` validates the layout and creates a new file. It accepts only the structure of this GGUF variant. Check the file hash before packing.
- `capture/README.md`, `train/README.md` and `train/PAIR.md` document inputs, training, corrections and controls. The training and conversion programs use Rust without external crates. Inference uses the C++ and CUDA runtime. PowerShell scripts coordinate the experiments. They use no Node.js.
- `eval`, `holdout`, `dense-main` and `pair-stable-main` store measurements and arguments. The first layout’s control and preliminary variants were evaluated before the second layout was added to the DLL. The second corpus and both complete series use the same final build.
- `verify.ps1` rechecks the series and routes offline. `tests.log` records 20 passing Rust test executions, including three fit tests repeated in pair, along with formatting and Clippy checks. The patch passed `git apply --reverse --check` in the modified tree.

## Reproduction

The [source kit](../scripts/muse-rtx5070/README.md) includes the runtime patch, Rust converter and training programs. The [public results](benchmarks/muse-moe-rtx5070/README.md) include per-layer and per-request metrics. The GGUF files, trained coefficients, binaries and activations remain outside Git. To start a new training run, use a clean working copy, the same GGUF and fresh output directories. Keep weights from different students separate. Collection requires tens of GiB of temporary storage.

1. Follow the [Windows setup instructions](../scripts/muse-rtx5070/README.md). Extract the [b13514 sources](https://codeload.github.com/ggml-org/llama.cpp/zip/refs/tags/b13514) into `scripts/muse-rtx5070/moe/llama.cpp`. In the clean llama.cpp tree, run `git apply --check ../muse.patch` and `git apply ../muse.patch`. If you extracted a tree without Git inside Pilot, apply the patch with `git apply --directory=scripts/muse-rtx5070/moe/llama.cpp scripts/muse-rtx5070/moe/muse.patch` from the Pilot root. Use MSVC x64, CMake, Ninja, Rust 1.100.1 and PowerShell 7.4+.
2. In `scripts/muse-rtx5070/moe`, verify the source and run the steps below one at a time, checking that each command succeeds. The capture program uses texts from the commit identified in the training section. The first DLL is the official build. The second includes the patch.

```powershell
$base="$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf"
if((Get-FileHash $base).Hash -ne 'e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339'){throw 'Confira o IQ2_XXS'}
.\build-tools\rebuild.ps1
.\capture\build.ps1
.\capture\corpus.ps1
.\capture\run.ps1
.\capture\run-z.ps1 -Runtime ..\llama -Model $base -Dest .\teacher
rustc --edition 2024 -O pack.rs
foreach($program in 'pair','distill','stable'){
    rustc --edition 2024 -O -C codegen-units=1 -C target-cpu=native "train/$program.rs" -o "train/$program.exe"
    if($LASTEXITCODE){throw $program}
}
.\train\pair.exe capture train/pair-model
.\pack.exe $base train/pair-model pair.gguf pair 52
.\capture\run-z.ps1 -Runtime .\bin -Model .\pair.gguf -Dest .\pair-z
.\train\distill.exe teacher pair-z train/gains-pair
.\train\stable.exe teacher pair-z train/gains-pair train/stable-pair
.\pack.exe $base train/pair-model pair-stable.gguf pair 52 train/stable-pair
```

3. For the other conversions, follow the [capture](../scripts/muse-rtx5070/moe/capture/README.md), [training](../scripts/muse-rtx5070/moe/train/README.md) and [pair selection](../scripts/muse-rtx5070/moe/train/PAIR.md) guides. Use the routers from `train/model` and replace `pair 52` with `13 0`, `12 52` or `12 8`. Use the gains corresponding to each student. Results may vary with the compiler, CPU and backend.
4. The evaluation folders contain the `corpus.txt` files. To reconstruct the logits and compare the final model in the clean copy, run the commands below with no other inference server on the GPU. Cargo writes to the `target` directory at the Pilot root.

```powershell
.\evaluate.ps1 -Variants dense,pair-stable
.\evaluate.ps1 -Set holdout -Variants dense,pair-stable
$env:CARGO_TARGET_DIR=(Resolve-Path '../../..').Path + '\target'
cargo build --locked --manifest-path ../runner/Cargo.toml
.\Abrir-Muse-MoE.ps1 -Model dense -Suite main
.\Abrir-Muse-MoE.ps1 -Model pair-stable -Suite main
.\capture\run-z.ps1 -Runtime .\bin -Model .\pair-stable.gguf -Dest .\final-z
.\verify.ps1
```

## Cleanup and next steps

The 111.35 GiB removed comprise seven intermediate GGUF files, two logits files and 728 large binary vectors generated during this run. This is the volume of temporary files removed before accounting for newly retained files. The final experimental GGUF occupies approximately 10.01 GiB. It stayed out of the Pilot catalog. I kept Q4_K_XL and its DFlash2 because Q4 remains a higher-fidelity reference in the [previous test](muse-glimmer-vram-moe-rtx5070.md). Automatic review blocked removal of approximately 143 MiB of earlier caches and 17 MiB from the training cross-check.

The priority for a future run is a measurable gain from greater sparsity. Training a predictor for the error after the down projection would target the error more directly than relying on SwiGLU energy alone. A later experiment could freeze the base, tune low-rank adapters per expert with diverse data and logit distillation, retest the 13 groups in long contexts, and measure kernels and memory traffic. Any gain must hold up on external prompts, in alternating comparisons and after accounting for the cost of quantizing or applying adapters. The evidence from this run does not justify replacing the primary model.
