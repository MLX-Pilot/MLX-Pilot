# Muse with 76 shared blocks and two experts

English · [Português (Brasil)](PAIR.pt-BR.md)

Each FFN has 78 blocks of 256 channels. The shared path processes 76 blocks, the router selects one of the remaining two, and the two down projections are added before normalization. This keeps 19,712 of 19,968 channels active. The theoretical reduction in FFN projection work is only 1.28%. The weights of all 78 blocks remain present, and routing adds work.

## Training and pair selection

`pair.rs` includes `fit.rs` to reuse data loading, normalization, linear regression and coefficient export. It uses the same documents and splits described in the [training report](README.md). The dense IQ2_XXS network supplies the reference activations.

1. For each layer, the 3,584 training positions identify the 13 blocks with the lowest mean share of energy after SwiGLU. The regression learns to estimate this share from the normalized FFN input. Quantized projections stay frozen.
2. On the 512 validation positions, the program compares all 78 pairs of these blocks after 1, 3 and 5 epochs. It also evaluates five multipliers of the mean estimated during training (0, 0.25, 0.5, 1 and 2). The winning combination minimizes mean omitted energy while requiring at least 5% of validation selections for each expert.
3. After writing and reloading the coefficients, the program measures discarded energy on the 1,024 test positions per layer. The test set contains only two documents. Positions are correlated.

## Results on fixed dense inputs

| Method | Mean discarded energy |
|---|---:|
| Always omit the block with the lowest training mean across all 78 | 0.92536% |
| Always omit the block with the lowest training mean in the selected pair | 0.94093% |
| Learned router | 0.86532% |
| Oracle with access to the actual energy of both blocks | 0.68721% |

The router’s loss was 6.49% lower than the first rule’s, with improvements in 43 of 52 layers. Against the second rule, the reduction was 8.04%, with improvements in 42 layers. The selection matched the oracle in 59.52% of positions across all layers. All 52 layers used both experts on the test set. The lowest frequency for an expert was 152 positions out of 1,024. These measurements characterize the router on teacher inputs. Evaluating error propagation, logit fidelity, speed and memory requires the full GGUF.

## Local reproduction

Run in `train`, keeping the `x-*.bin` and `y-*.bin` capture files and choosing a new output folder. The local fit used three CPU threads and took 12.91 seconds.

```powershell
rustfmt --edition 2024 --check pair.rs fit.rs
clippy-driver --edition 2024 -D warnings --emit=metadata pair.rs
rustc --edition 2024 --test pair.rs -o pair-tests.exe
.\pair-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O pair.rs -o pair.exe
.\pair.exe ..\capture pair-repeat
```

In `pair-model`, for each layer i from 0 to 51, `perm-i.bin` contains 78 little-endian u32 indices. The 76 shared blocks appear in ascending order, followed by A and B. The `router-i.bin` file contains two little-endian FP32 rows of 6,656 coefficients each. The `bias-i.bin` file contains the two FP32 biases. The higher score selects the active projection. The `sensitivity.txt` file records validation loss. The `metrics.csv` file records the pair’s original indices, training choices, validation loss, test counts and the four discarded energy fractions.
