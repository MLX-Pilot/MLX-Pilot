# Moving a Strata model and its manual profile

[Português (Brasil)](strata-profile-move.pt-BR.md) · [Independent CUDA prefill benchmark](rtx5070-synthetic.md)

Before moving the model, **open it once through the updated daemon in its original location with automatic drafting**. Confirm that Strata used the manual profile, then close the session. Keep the `strata/profiles` directory, including hidden files. If you already moved the model and only have an older JSON file without an identity record, the daemon cannot infer its origin. Reopen the original copy to register it or configure the new profile manually.

## From v0.2.0 to v0.2.1

At base revision [07fe6ca](https://github.com/MLX-Pilot/MLX-Pilot/commit/07fe6ca24a382b12b101e8fc1cec706a7befc456), all six remote development branches were already ancestors of the release. They included `integration/rtx5070-local-next` at [3f090fc](https://github.com/MLX-Pilot/MLX-Pilot/commit/3f090fc1a02b6dd17d844fbc66e2b86f8df4bb8c), `integration/m4-engine-memory-next` at `daaa582`, `fix/strata-metal-cache` at `50465ab`, `fix/adaptive-engine-memory` at `e1e1723`, `feat/muse-qwen-m4` at `2268ce9` and `docs/prompt-qwen4-mac-m4` at `562b554`. The installer test checks the bytes of the 4K MTP and 8K DFlash2 profiles after an upgrade and reopening at the same path.

The daemon and Engine Builder keep the original profile address, `strata/profiles/<SHA-256 of canonical path>-<context>`. On Windows, the key includes the extended path prefix. Moving the model changes that address. The [portability record](../../crates/daemon/src/strata_runtime/portable.rs) adds a second check when starting a Qwen4 35B A3B GSQ-RCO K-quant text profile in `auto` mode with both files verified by Control.

1. A successful launch of a manual profile in `auto` mode with confirmed context and effective drafting writes `.mlx-pilot-profile-v1.json` next to the profile JSON. The record contains the version and hashes. The original stays byte-identical. After an eligible edit, start the model successfully again before moving it. A calibration run with a `.calibrating` lock does not register the test profile.
2. The record covers variant, context, feed, Strata version, PCIe option and hardware. On Windows it uses the Builder identity, including the single CUDA GPU, UUID, driver, CPU and RAM. On Apple Silicon it uses the identified chip, Metal GPU, architecture, macOS build, CPU and unified memory. Treat a CUDA machine and an M4 as independent controls.
3. Registration and each move read the complete weights and PLE table in order, recording file sizes and SHA-256 hashes. Q3_K with Q8_0 requires about 38.4 GB of reads per pass. When reopening at the same path, the daemon reuses the association if paths, sizes and modification times match. If replacement files retain all those attributes, verify again in a clean directory. This local record cannot authenticate third-party files.
4. Only an empty destination profile directory can receive migrated preferences. Missing or invalid associations, conflicting sources, unconfirmed profile edits or unknown identities prevent import. An incompatible local association triggers isolated temporary preparation. Check the log warning. Existing files stay on disk.
5. Control generates local paths and validates components. The daemon publishes the transferred preference only after `ready` and confirmation of mode and context. It stages each file in a temporary file in the same directory and never overwrites a destination JSON. If an interruption leaves only the identity record, archive the incomplete directory outside `profiles` and restart with an empty destination.

Eligible preferences include MTP and explicitly disabling drafting. Windows also supports DFlash2 with a compatible local pack and validated option-value pairs for `--prefill`, `--vram-reserve-mib` and `--spec`. The [drafting check](../strata-drafting.md) still verifies the actual mode. On Mac, manual arguments and DFlash2 are excluded to preserve [Metal memory safeguards](../strata-metal-cache.md). Migration excludes paths, executables, environment variables, caches, rankings, measurements, fingerprint-specific overrides and compiled engines. Vision and explicit modes retain separate directories. Other models keep the previous local lookup behavior.

## Verify files on real hardware

Use a writable lab copy of Q3_K with `Qwen4-35B-A3B-ngram-Q8_0.gguf` alongside it. The test creates two temporary directories on the same volume, uses hard links only to read weights, queries real hardware and tests publication with test profiles. It does not launch inference. Run from the updated checkout root.

**Windows x64, PowerShell 7**

```powershell
$qa = $env:MLX_ENGINE_TEST_MODELS
if (!$qa) { throw 'Set MLX_ENGINE_TEST_MODELS to the models directory of the lab copy.' }
$env:MLX_ENGINE_TEST_MODEL = (Resolve-Path -LiteralPath (Join-Path $qa 'qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf')).Path
cargo test --locked -p mlx-ollama-daemon --lib strata_runtime::portable
cargo test --locked -p mlx-ollama-daemon --lib physical_profile_move -- --ignored --nocapture
cargo test --locked -p mlx-ollama-daemon --lib local_hardware_fingerprint -- --ignored
python -B -m unittest discover -s scripts/release-gate -p test_windows_upgrade.py
```

**Mac M4, ARM64 terminal**

To verify memory admission, full migration and reopening as well, follow the [24 GiB M4 procedure](strata-m4-retomada.md).

```sh
test "$(uname -m)" = arm64 || exit 1
export MLX_ENGINE_TEST_MODEL="$HOME/QA/models/qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf"
cargo test --locked -p mlx-ollama-daemon --lib strata_runtime::portable
cargo test --locked -p mlx-ollama-daemon --lib physical_profile_move -- --ignored --nocapture
cargo test --locked -p mlx-ollama-daemon --lib local_hardware_fingerprint -- --ignored
```

## Confirm with inference

Use a dedicated loopback daemon built from this checkout and an isolated, prepared copy of the catalog. Replace the two relative IDs and port with your lab values. Use a manual 4K text profile at the source and a separate destination folder with the identical file pair. The profile directory for the second path must be empty. On Windows, also test DFlash2 at 8K if the pack is installed and already validated.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model A/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf --context 4096 --drafting auto --repeats 1 --max-tokens 48
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model B/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf --context 4096 --drafting auto --repeats 1 --max-tokens 48
```

Check for `verified_drafting.source = profile`, the same `effective` value, matching context and an unchanged hash for the original JSON. The execution fingerprint may change. Repeat the second command to verify reopening. On Mac, use `mtp: false` as the control without MTP and check `metal_expert_cache` and memory pressure. A negative test with another context or variant and no profile of its own must not report `source = profile`.

To roll back, stop the daemon, archive the new profile directory, return the model to its original path and restore the source directory saved before migration. Earlier versions ignore the hidden file. Keep the original copy throughout validation.
