# Specializing 52 FFNs and applying diagonal distillation to Muse

English · [Português (Brasil)](README.pt-BR.md)

This local experiment uses Rust 2024 without external crates or CUDA during fitting. Activations come from a capture of the Muse IQ2_XXS model. The inventory is in `../capture/sources.csv`. Fitting uses FP32 with FP64 accumulators for distillation statistics. The FFN projection weights remain quantized and frozen.

## Samples

The first seven training documents supply 3,584 positions for fitting. The eighth document’s 512 positions are reserved for parameter selection. Two separate documents supply 1,024 test positions. The samples contain documentation and code, with correlated positions within each text. Coverage is insufficient to extrapolate to all domains.

Each capture directory contains `train` and `test`. Binary files store one vector per token in little-endian FP32 without a header. Paired captures must have identical ordering. The program checks lengths and finite values. Verify the source of each excerpt before comparing captures.

| Input | Dimension per position | Meaning |
|---|---:|---|
| `x-i.bin` | 6,656 | Normalized input to the FFN in layer i |
| `y-i.bin` | 78 | Sum of squares after SwiGLU in each contiguous block of 256 channels |
| `z-i.bin` | 6,656 | Output after FFN normalization and before residual addition |

## Specialization and routing

1. `fit.rs` divides each block’s energy by the energy of the position. It compares activation profiles using the square roots of the fractions, centered within each token. It maximizes the sum of within-group affinities by swapping blocks between groups, with five deterministic initializations. Each group receives exactly six blocks. Grouping preserves the 256-channel quantization blocks.
2. The 13 groups of 1,536 channels form the experts. Each expert’s target is the sum of the original fractions of its constituent blocks. Supervised linear regression trains the coefficients with updates normalized by the squared input norm plus 0.25. The learning rate is 0.43 divided by the square root of the epoch. The bias in centered space corresponds to the mean target per group. The exported coefficients incorporate centering and scaling.
3. Validation selects among epochs 1, 3 and 5 and multiplies the learned component by 0.25, 0.5, 1, 1.5 or 2. It minimizes twice the fraction discarded at top-12 plus the fraction discarded at top-11. Ranking keeps the highest scores. Sensitivity values use only validation positions.
4. The program reloads the exported coefficients before evaluating the test set. The metric is the fraction of SwiGLU energy lost per token, averaged arithmetically across positions and layers. The oracle knows the dense activations at the same position and supplies an optimistic reference without reducing computation. The uniform selection value is the analytical expectation.

| Test strategy | Energy discarded with 12 active | With 11 active |
|---|---:|---:|
| Uniform selection in expectation | 7.6923% | 15.3846% |
| Contiguous groups, fixed selection by training mean | 6.4760% | 13.0884% |
| Learned groups, fixed selection by training mean | 5.9516% | 12.2032% |
| Learned groups and routers | 5.5597% | 11.3224% |
| Oracle with learned groups | 4.3864% | 9.1158% |

At top-12 the trained router improved on the fixed contiguous reference in 52 of 52 layers and on the fixed regrouped reference in 48. Each layer omitted between 5 and 13 distinct indices across the test set. These improvements cannot quantify output projection error, answer quality or generation time.

### Export contract

In `model`, layer indices range from 0 to 51. The permutation and parameters of each layer are little-endian binary files.

- `perm-i.bin` contains 78 u32 integers. New position j uses the original block at index `perm[j]`. Apply the same order to the up and gate rows and the down projection columns.
- `router-i.bin` contains 13 rows of 6,656 FP32 coefficients. `bias-i.bin` contains 13 FP32 biases. The score is the dot product of the original normalized input and the corresponding row, plus the bias. Fitting uses no softmax. The score selects experts without multiplying the output by a probability.
- `sensitivity.txt` lists the 52 mean fractions of energy discarded at top-12 on the validation set, in layer order. Lower values indicate lower loss on this metric.
- `metrics.csv`, `skipped-top12.csv` and `summary.csv` record per-layer results, omission frequencies and global means. The two runs with 4 and 3 threads produced the same 160 files byte for byte, verified against `checksums.sha256`.

## FFN output distillation

In `distill.rs`, T is the dense model’s activation and S is the routed model’s activation on the same tokens. For each layer and channel, the program minimizes squared error between T and gS with a quadratic penalty on g − 1. The regularized fit uses the following equations.

```text
E = mean across channels of sum(S²)
d = sum[S(T − S)] / [sum(S²) + λE]
g = 1 + α × clamp(d, −0.20, 0.20)
```

The sums run over the fitting tokens. The possible values of λ are 1, 0.2, 0.05 and 0.01. The factor α can be 0, 0.25, 0.5, 0.75 or 1. Each layer selects one pair for all its channels by minimizing squared error on the validation set. If no solution beats the identity, gains remain at 1. The test set is read only after writing and reloading the gains.

Each of the 52 `gains12/gain-i.bin` files contains 6,656 little-endian FP32 multipliers. Apply the multipliers exactly once to the original post-FFN scale before residual addition. A new capture from an already adjusted model produces gains relative to that model.

| Split with fixed inputs | Initial relative L2 | Relative L2 after gain | Reduction in sum of squared errors |
|---|---:|---:|---:|
| Fitting | 0.358360 | 0.346661 | 6.4225% |
| Validation | 0.391713 | 0.378275 | 6.7434% |
| Test | 0.385251 | 0.373411 | 6.0523% |

Global relative L2 is the square root of `sum[(T − gS)²] / sum[T²]` across all positions, channels and layers. All 52 layers reduced local error on the test set. The dense model compared against itself returned gains of exactly 1 for all channels and zero error. The comparison uses recorded activations. Changing a gain in one layer changes the distribution received by subsequent layers. Validate the reassembled network in a fresh pass and compare fidelity and generation against the dense reference.

## Reproduction in PowerShell

Run from this folder. Use new output directories. The experiment used rustc 1.100.1 on Windows x64. The compiler and CPU can affect rounding.

```powershell
rustfmt --edition 2024 --check fit.rs distill.rs
clippy-driver --edition 2024 -D warnings fit.rs --emit=metadata
clippy-driver --edition 2024 -D warnings distill.rs --emit=metadata
rustc --edition 2024 --test fit.rs -o check.exe
.\check.exe
rustc --edition 2024 --test distill.rs -o distill-tests.exe
.\distill-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O fit.rs -o fit.exe
.\fit.exe ..\capture model-repeat 4
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O distill.rs -o distill.exe
.\distill.exe ..\teacher ..\teacher identity-repeat
.\distill.exe ..\teacher ..\student gains12-repeat
```

Training and export ran on the CPU. Repeating the fit requires the raw capture data. Keep the capture source code and document manifest even when removing intermediate vectors.

## Energy-preserving distillation

The previous fit reduced error on the recorded activations but degraded the reassembled network. To avoid cumulative attenuation, `stable.rs` loads the gains from `distill.rs` and evaluates α in {0, 0.25, 0.5, 1} for each layer. It first interpolates `h = 1 + α(g − 1)`. It then computes `g′ = h × √(Σ ss / Σ h²ss)`, where `ss` is the student’s sum of squares in each channel over the first 3,584 training tokens. This preserves aggregate energy in each layer on that set. Normalization may exceed the original limits of individual channels. Among the options, including identity, the one with the lowest squared error on the 512 validation tokens wins. The 1,024 test tokens remain reserved for measuring the result.

```powershell
rustfmt --edition 2024 --check stable.rs
clippy-driver --edition 2024 -D warnings stable.rs --emit=metadata
rustc --edition 2024 --test stable.rs -o stable-tests.exe
.\stable-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O stable.rs -o stable.exe
.\stable.exe ..\teacher ..\student gains12 stable12-repeat
```

The argument order is teacher, student, gains for that student and new output directory. For a different expert distribution, capture the new student, train its own gains with `distill.exe` and use the two corresponding directories in `stable.exe`. Use exactly the same tokens and teacher.

In `stable12`, the CPU run took 3.1 s. Validation selected α = 1 in 46 layers and α = 0.5 in the other six. The maximum absolute deviation in `energy_ratio` was 2.44 × 10⁻⁸. Mean gain in layers 28 to 34 ranged from 0.954 to 0.977. On the fixed-activation test, relative L2 went from 0.385251 to 0.381800, a 1.7837% reduction in the sum of squared errors. Assessing fidelity in the full network requires fresh inference. The files `metrics.csv` and `summary.csv` record per-layer and global measurements.
