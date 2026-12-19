# Plugin security audit and release gate

English · [Português (Brasil)](README.pt-BR.md)

See the [0.1.5 to 0.1.6 migration guide](migration-015-016.md) for isolated, two-binary tests on Windows and macOS, failure injection and rollback.

## Desktop experience

After setting up the daemon and Playwright as in CI, run
`node scripts/release-gate/desktop-experience.mjs`. This launches Chromium and
an isolated daemon with engine auto-install disabled. Set
`RELEASE_GATE_BROWSER_CHANNEL=chrome` to use an installed Chrome. The
`desktop-experience` directory under `RELEASE_GATE_OUTPUT_DIR` contains
screenshots, transition frames and retained JavaScript heap measurements.
The gate exercises keyboard navigation, preferences, reduced motion, Canvas
fallback, window sizes, scale factors and both locales.

Testing Windows packages requires the extracted binary with its resources,
WebView2, Python 3.12+, Playwright, psutil, Ollama and a local `qwen3:0.6b`.
Run once against the baseline and again with the new build. To validate
llama.cpp independently of Ollama, supply a local Qwen3 GGUF. The gate
checks the idle catalog, activates only the requested backend and requires
multiple answer deltas and multiple visible updates in the installed app.

```powershell
python scripts/release-gate/desktop-inference.py $oldExe $oldOutput $ollama $models
python scripts/release-gate/desktop-inference.py $newExe $newOutput $ollama $models --before "$oldOutput/report.json"
python scripts/release-gate/desktop-inference.py $newExe $llamaOutput --llamacpp --gguf $gguf
```

Set `$ollama` to the Ollama executable and `$models` to the directory
containing `manifests` and `blobs`. The optional third run uses the temporary
copy of the GGUF with the bundled llama.cpp server. It verifies one real
completion independently of performance measurements. The comparison with
`--before` accepts the baseline's `ollama::` prefix, verifies the provider
and checks that the new picker has a single entry for the model.

Use fresh output directories. The script launches its own process with
an isolated profile and temporary loopback debugging. The temporary profile
contains a copy of the model and is removed on completion. Check the
medians and the `investigate` list for regressions before approving a release.
These checks complement the existing `run-all.mjs` blocks.

The audit for issue #60 uses a real daemon with temporary state, two test plugins, and a local HTTP server. The Rust `plugin_security_fixture` example compiles the WASM fixtures from WAT using the dependencies in `Cargo.lock`. The scenarios run without an AI model or external service.

Prepare the dependencies from the repository root.

```sh
cargo build --locked -p mlx-ollama-daemon
npm ci --prefix apps/desktop-ui
npm ci --prefix packages/plugin-sdk
```

Run the isolated audit.

```sh
node scripts/release-gate/plugin-security-smoke.mjs
```

Set `RELEASE_GATE_DAEMON_BIN` to use an existing daemon binary and `RELEASE_GATE_OUTPUT_DIR` to choose where evidence is saved. Automatic binary selection recognizes `.exe` on Windows. The test process uses separate local directories and ports, with automatic runtime installation and startup disabled.

## Evidence and scope

The broker scenarios exercise the daemon's HTTP routes and check authorization boundaries for plugins, workspaces, and documents, as well as revocation, credential handling, network rules, revision conflicts, and WASM execution limits. The checks inspect rejection responses, final state, and network requests observed by the local test server.

The bridge contract runs the existing interface and SDK suites in subprocesses. The interface suite uses **jsdom** to simulate the DOM, including navigation that invalidates the bridge. The report labels these as simulated browser results. Issue #59 covers the separate end-to-end route with a real browser and daemon.

Every required case must appear exactly once and pass. A failed, skipped, or missing test, empty output, or infrastructure error blocks approval. The evidence directory contains the report and test logs. The audit covers the specified scenarios. Validation of external internet services and a full product audit have their own scope.

## Release gate outcomes

To run and record just this block, use the following command.

```sh
node scripts/release-gate/run-all.mjs --only plugin_security_smoke --output-dir temp/plugin-security-evidence
```

This command exits with **status 1 and NO-GO** even when the plugin block passes, because it marks the other blocks as unexecuted. The JSON and Markdown reports show the block result and overall release outcome separately.

Run the full gate to evaluate the release.

```sh
node scripts/release-gate/run-all.mjs
```

All required blocks must pass. A block that raises an exception is recorded as failed, and the remaining blocks still produce their results. Any NO-GO decision returns a nonzero exit status.

The [original March report](../../docs/release-gate/history/2026-03-07.md) records the GO decision for its tested revision. The [current release report](../../docs/release-gate-report.md) lists its own revision and executed scenarios. TAP logs, sanitized responses, and the fixture hash support verification without exposing test daemon configuration or credentials.

## Regression tests and CI

```sh
node --test scripts/tests/release-gate.test.mjs scripts/tests/plugin-bridge-security.test.mjs
```

CI runs these regressions, builds the daemon, runs the plugin audit, and publishes the `plugin-security-audit` artifact even if the audit fails. The other release gate blocks run separately.

## Reading Notes in a browser

The `plugin_browser_smoke` block opens the packaged frontend against a local daemon with temporary state. A loopback catalog response keeps book and document contents consistent across runs.

Install the Extism JavaScript PDK and Binaryen on PATH. The workflow pins and verifies their downloads. From the repository root, prepare the package and browser and run the test.

```sh
cargo build --locked -p mlx-ollama-daemon
npm ci --prefix apps/desktop-ui
npm ci --prefix packages/plugin-sdk
npm ci --prefix plugins/reading-notes
npm run build --prefix plugins/reading-notes
npm run pack --prefix plugins/reading-notes
npm exec --prefix apps/desktop-ui -- playwright install chromium
RELEASE_GATE_OUTPUT_DIR=output/playwright/plugins node scripts/release-gate/plugin-browser-smoke.mjs
```

The output directory contains a recording, the exported files, and test results. With Google Chrome installed, set `RELEASE_GATE_BROWSER_CHANNEL=chrome` to use it. The full `run-all.mjs` release gate requires the browser block and all its cases.

To verify the external catalog with the built package, run `node scripts/release-gate/reading-notes-live.mjs`. This check depends on Open Library availability at the time of the request.
