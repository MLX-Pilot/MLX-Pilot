<p align="center">
  <img src="apps/desktop-ui/ui/assets/mlxpilot-banner.svg" alt="MLX Pilot — Orbital Command" width="720" />
</p>

# MLX Pilot

English · [Português (Brasil)](README.pt-BR.md)

MLX Pilot runs local language models through a multi-provider Rust backend and a Tauri desktop app. Discover and download models or run them through MLX on Apple Silicon, the managed llama.cpp server, or an Ollama-compatible endpoint.

[Install MLX Pilot](#install-mlx-pilot) · [Development guide](README_DEV.md) · [Project documentation](https://github.com/MLX-Pilot/MLX-Pilot-Docs)

The [Orbital Command visual identity guide](docs/brand-identity.md) covers the local fonts, brand assets, and app icon generation.

## Interface language

The desktop opens in English by default. Use **Language / Idioma** in the top bar to switch between English and Brazilian Portuguese. Your choice persists across restarts. The desktop interface reloads when you switch, and your saved work remains available.

## Run a GGUF without Ollama

Opening MLX Pilot starts the local daemon. You can browse the model library, settings and history while the engines are idle. Selecting a model or reopening a chat does not trigger a load.

1. Download a compatible GGUF or put it in `APP_MODELS_DIR` (normally `~/mlx-pilot-models`, or `MLX-Pilot-Data/models` in a portable Windows installation).
2. Open **Models → Installed**. Find the main GGUF, choose **llama.cpp** under **Inference engine** if necessary, and select **Chat**.
3. Send a prompt. The first request starts the private `llama-server` and loads the model. Answers appear incrementally. **Stop generation** or **Ctrl+.** cancels that request. Chat saves any text already received as an incomplete response. The copy icon beside the metrics copies the answer as Markdown.

**Ollama is optional.** Use **Models → Engines → Connect Ollama** to connect before sending a prompt. If a managed installation is required, review its version, download size and destination, then confirm **Install Ollama**. A saved Ollama profile keeps its endpoint and model. If the connection fails, retry that provider or choose another model yourself.

See the [development guide](README_DEV.md#on-demand-providers) for API examples and Windows packaging.

## Run a model with Strata

[Independent RTX 5070 benchmark](docs/integration/rtx5070-synthetic.md) · [Synthetic results](docs/integration/rtx5070-synthetic-20261231.md) · [Historical measurements](docs/integration/rtx5070-prefill.md) · [Changelog](changelog.md)

1. Open **Settings → Strata** and install the runtime. MLX Pilot downloads and verifies [Strata v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) on Windows x64 and [v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) on macOS ARM64 and Linux x64. Future releases require a manual change to the pinned version.
2. Open **Models → Installed** and expand the inference engine options on a local model. The Strata check inspects the installed GGUF or native pack and reports whether it recognizes the file set.
3. Select **Strata** for that model and start it. Use the same model in Chat or Agent. Runtime controls and live telemetry are available in Settings.

Strata uses supported artifacts in place. Keep the model shards and any required companion files together. Read the [Strata integration and hardware test guide](docs/strata-integration.md) for requirements and validated platforms.

On Windows with a CUDA 13 Blackwell GPU (SM 12.0) and Qwen4 GSQ-RCO Q3_K, use the [4K calibration](docs/plano-motores-de-inferencia.md#calibração-do-strata-em-4k) in Inference engines to compare runtime profiles without a compiler. Review the results and apply or restore a profile manually.

## Reasoning in Chat

Choose **Reasoning** in the message composer. MLX Pilot remembers the choice per model and engine on this device. **Default** clears the preference. Qwen4-35B-A3B on Strata defaults to **High** and also supports **Off**, **Low** and **Extra high**. Change levels between messages without reloading the model.

The menu appears for recognized local model and engine combinations. Some models only support an on/off switch. A collapsible section appears when the engine returns separate reasoning. The chosen level does not guarantee a particular token count.

## Presentation Studio and WASM plugins

Use the **Plugins** tab to manage packages with WASM tools and optional HTML, CSS, and JavaScript frontends. The bundled **Presentation Studio** opens under **Presentations**.

The [classroom presentation](docs/apresentacao-plugins/index.html) shows the architecture and the app in use. Copy the entire [presentation folder](docs/apresentacao-plugins/) and open `index.html` in a browser. The 12 slides, screenshots, and three videos run offline. The [presentation guide](docs/apresentacao-plugins/README.md) includes shortcuts, speaker notes, and Studio exports in JSON, PDF, PPTX, and HTML. The recordings show Reading Notes 1.1.0 creating a five-slide notebook and a separate editorial example being edited and exported with two generated illustrations.

The [final capstone presentation](docs/apresentacao-tcc/index.html) demonstrates the agent, workflows, and the app distribution. The [capstone guide](docs/apresentacao-tcc/README.md) explains how to open the Portuguese slides and videos offline.

### Install, enable, disable, and remove plugins

| Action | Steps |
| --- | --- |
| Install | Open **Plugins → Add Plugin**, select a `.mlxplugin.json` package, review and grant the declared permissions, and click **Install Plugin**. Activation requires all declared permissions. |
| Open | Click **Open** on the plugin card. Third-party frontends open in the plugin hub. Presentation Studio opens in **Presentations**. |
| Configure | Click **Configure** on a third-party plugin card to grant or revoke permissions, authorize services, register credentials, and choose documents. Configuration is also available while a plugin is disabled. |
| Disable | Click **Disable** to close or block its frontend and reject new tool calls. The installation and documents remain saved. |
| Enable | Click **Enable** to reopen access to the frontend and authorized tools. |
| Remove | Click **Remove** and confirm. The package stays uninstalled after restart. Documents and revisions are preserved. |
| Reinstall the Studio | After removing it, select **Reinstall Presentation Studio** in the plugin hub to recover access to existing projects. |

Install packages from sources you trust. The permission review lists declared destinations, HTTP methods, and credential headers before installation. Tools run in WASM, and frontends run in a sandboxed iframe. The SDK bridge handles plugin tool calls, authorized HTTP requests, and selected documents. The daemon checks these accesses and injects credentials without exposing their values to the plugin.

### Authorize services, credentials, and documents

Open the plugin's **Configure** panel.

1. Review **Permissions**. Execution requires every declared permission. Revoking one blocks execution until it is granted again.
2. Under **Authorized Services**, verify the URL and select **Authorize Service**. Services start unauthorized. Use HTTPS for external services. For a local service, explicitly select **Allow Local Network Access**. HTTP is accepted only for authorized local addresses.
3. Enter any credential in the password field. Leave the field blank to retain the current credential, enter a new value to replace it, or select **Remove Saved Credential**. The app keeps the stored value hidden from both the interface and the plugin.
4. Select the **Presentation Studio** projects the plugin can access and enable **Allow Creating Presentations** if needed. Editing requires a separate permission in addition to read access.
5. Click **Save Configuration**. An open frontend reloads with the new authorizations or closes when a required permission was revoked.

General permissions apply to the installation. Services, documents, and credentials are configured per workspace. Keys are stored in the encrypted local vault. Updates that change declared services or permissions reset service and document authorizations. Reusing a service or credential ID can keep the saved key. Calls still require renewed authorization.

### Create presentations and export PDF or PPTX

1. Open **Plugins → Presentation Studio → Open** and click **+ New**.
2. Choose layouts and set the brief and palette under **Design**. Use **+ Images** to upload PNG, JPEG, or WebP files. Under **Images**, describe or insert each reference, extract a color with **Palette**, or import your own palette.
3. In **Chat**, select an installed model and **Create Full Presentation**. A prompt such as “A presentation about urban gardens” is enough to start. The model defines the audience, outline, and art direction, then writes and reviews the slides. Requests default to five slides and support up to 12. Generation can take several minutes and can be canceled. Use **Add Slides** to extend an existing project or **Refine Current Presentation** to request specific changes. Creating a deck from a populated project saves a new deck and preserves the original.
4. Drag, resize, or edit elements on the canvas. Use **Code and Validation** to edit the HTML, CSS, JavaScript, or JSON document. The Studio supports undo, redo, autosave, and revision history.
5. Select **PDF**, **Editable PPTX**, **Animated HTML**, or **Project JSON** and click **Export**. Use **Present** to test playback.

Art direction combines seven layouts: cover, split columns, cards, process, statement, closing, and chart. Choose an editorial, minimal, or bold style. The palette stays in effect until you ask to change it. A sample brief is “Editorial style, subtle animation, and use only supplied statistics.” Uploaded images are referenced by their IDs and descriptions. The editor can also compose slides with type and shapes. Assumptions appear in the presenter notes.

The Studio renders and checks slides before saving, looking for clipping, text overlap, and contrast on solid backgrounds. The model gets one attempt to repair visual problems. If these persist, the previous project is preserved. PDF and PPTX exports block detected errors. Density warnings and cases where contrast could not be verified appear under **Code and Validation → Validate**. Visually review custom CSS and background images.

PDF renders slides at 2560 × 1440 pixels per page. PPTX preserves editable text, images, charts, and tables. Choose **PPTX as Images** to retain custom CSS. HTML plays animations and transitions, while PDF and PPTX are static. Each exporter uses the original structured document.

### Create from a template

The [Template Gallery update](https://github.com/MLX-Pilot/MLX-Pilot/pull/77) adds side-by-side comparisons and a responsive HTML player with a fixed 1280 × 720 slide canvas. Open **Plugins → Template Gallery → Open**, preview a template, choose an installed local model, and enter a topic and slide count. The selected palette, layouts, content density, and motion guide the result. The app opens it as a new editable project in Presentation Studio.

The local gallery adapts the preview and selection flow from [Presenton](https://github.com/presenton/presenton). The fixed canvas and progressive loading draw from [Frontend Slides](https://github.com/zarazhangrui/frontend-slides), and the content density and presenter notes draw from [HTML Slides](https://github.com/bluedusk/html-slides).

### Recommended local model for a Mac M4 with 24 GB

The baseline Studio chat profile is **Qwen 3.5 9B** with an **8,192-token** context and extended reasoning disabled. The default model occupies about 6.6 GB. Total usage varies with context, images, and concurrency. The classroom recordings cover plugins, editing, and export. The third recording uses a separate assisted art-direction example with sources recorded alongside it. [Model listing](https://ollama.com/library/qwen3.5)

To reproduce that profile, connect Ollama in **Models → Engines**. With the `ollama` CLI on PATH and the managed server running on its default port, pull the model.

```bash
OLLAMA_HOST=http://127.0.0.1:11438 ollama pull qwen3.5:9b
```

For an external server, adjust `OLLAMA_HOST` to your profile before the pull. Refresh the cached Ollama model list with `POST /runtime/startup/retry` and `{"provider":"ollama"}`, then select **Chat → Refresh Models** in Studio.

### Develop a plugin with a backend and frontend

A plugin combines WASM tools with an optional HTML, CSS, and JavaScript interface. The same backend serves both interface events and agent tool calls. The SDK generates a manifest and bundles the plugin as a `.mlxplugin.json` file.

#### 1. Scaffold the project

For development, install Node.js 20+, npm, the [Extism JavaScript PDK](https://github.com/extism/js-pdk) (`extism-js`), and [Binaryen](https://github.com/WebAssembly/binaryen) (`wasm-opt`, `wasm-merge`) on your PATH. Installing a packaged plugin only requires the desktop app.

Run from the repository root.

```bash
npm ci --prefix packages/plugin-sdk
node packages/plugin-sdk/src/cli.mjs init my_plugin
cd my_plugin
npm install
```

The scaffold includes a sum tool and a frontend for calling it.

```text
my_plugin/
├── package.json       # build and pack scripts and local SDK dependency
└── src/
    ├── index.ts       # plugin definition and tools compiled to WASM
    ├── index.html     # interface structure
    ├── frontend.css   # interface styles
    └── frontend.ts    # UI events and backend calls
```

The generated project uses a local `file:` dependency for `@mlx-pilot/plugin-sdk`. If you move it to another machine, update that dependency to point to the local checkout.

#### 2. Define tools, inputs, and permissions

Edit `src/index.ts`. This example retains the scaffold's identifiers.

```ts
import { definePlugin, defineTool } from '@mlx-pilot/plugin-sdk';

export default definePlugin({
  id: 'my_plugin',
  name: 'My plugin',
  version: '1.0.0',
  permissions: ['compute'],
  frontend: {
    html: 'src/index.html',
    script: 'src/frontend.ts',
    style: 'src/frontend.css',
  },
  tools: [defineTool({
    name: 'summarize_numbers',
    description: 'Count and sum the numbers provided by the user.',
    parameters: {
      type: 'object',
      properties: {
        values: { type: 'array', items: { type: 'number' }, maxItems: 1000 },
      },
      required: ['values'],
      additionalProperties: false,
    },
    mutating: false,
    execute({ values }: { values: number[] }) {
      return { count: values.length, sum: values.reduce((a, b) => a + b, 0) };
    },
  })],
});
```

Use 1–30 characters in `snake_case` for plugin IDs and tool names. The `description` tells the agent when to call a tool. The host validates inputs against the JSON Schema in `parameters`. The `execute` function takes the validated object and synchronously returns JSON. Declare `mutating: true` on state-changing tools so the agent can block them in ReadOnly and DryRun modes.

| Permission | Host capability |
| --- | --- |
| `compute` | Compute and transform data inside WASM. |
| `network:request` | Send requests to declared and authorized services. |
| `credentials:use` | Check whether a credential exists and let the host inject it. |
| `documents:read` | List and read authorized presentations in the workspace. |
| `documents:write` | Create presentations when allowed and edit authorized projects with versioned operations. |

In **Configure**, the user grants access to specific services and documents. The WASM guest uses `createHostClient()`. Its sandbox restricts direct access to Node.js, the DOM, `fetch`, the shell, arbitrary files, and secret values.

#### 3. Connect the frontend to the backend

The `frontend` declaration includes the three interface assets during the build. The TypeScript frontend can call plugin tools through the SDK bridge.

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';

const host = createFrontendClient();
document.getElementById('calculate')!.onclick = async () => {
  const output = document.getElementById('result')!;
  try {
    const result = await host.invoke('summarize_numbers', { values: [10, 20, 30] });
    output.textContent = JSON.stringify(result); // {"count":3,"sum":60}
  } catch (error) {
    output.textContent = String(error);
  }
};
```

The generated HTML includes `calculate` and `result` IDs, and the scaffold shows how to read the input field. The Promise returned by `host.invoke` resolves after the host checks activation, permissions, and the schema and runs the WASM tool. When you manage a client's lifecycle, call `host.dispose()` to clean up listeners and pending calls.

The frontend uses `host.invoke` for tool calls and also has access to `host.http`, `host.credentials`, and `host.documents`. The app routes requests to its local daemon. Bundle all frontend assets because the CSP blocks CDNs and direct `fetch`. Navigating the iframe invalidates its document-bound bridge token. Open the plugin inside MLX Pilot to test the host bridge.

#### 4. Test, build, and package

In `my_plugin`, create `fixtures.json` with inputs and expected results.

```json
[
  {
    "tool": "summarize_numbers",
    "input": { "values": [10, 20, 30] },
    "expected": { "count": 3, "sum": 60 }
  }
]
```

Then run these commands in the plugin directory.

```bash
npx --no-install mlx-plugin test fixtures.json
npm run build
npm run pack
```

Fixture tests check the local JavaScript logic. Build produces `dist/plugin.json` and `dist/plugin.wasm` with the frontend recorded in the manifest. Pack creates **`my_plugin-1.0.0.mlxplugin.json`** in the plugin root. Install it in the app to test WASM execution and the frontend integration.

#### 5. Install, connect to the agent, and update

1. In MLX Pilot, open **Plugins → Add Plugin** and select `my_plugin-1.0.0.mlxplugin.json`.
2. Review and grant permissions, then click **Install Plugin** to validate and activate the package.
3. Click **Open** on the plugin card and choose **Calculate**. For `10, 20, 30`, expect `{"count":3,"sum":60}`.
4. Under **Agent**, select a model with tool support, the `general` or `full` toolset, and the `coding` or `full` tool profile. The runtime registers `my_plugin__summarize_numbers` with its description and schema. Include that name when explicitly selecting tools. The agent continues to enforce its policies and execution mode.
5. Ask the agent to use `my_plugin__summarize_numbers` to count and sum 10, 20, and 30. The plugin must be installed, active, and authorized. The frontend can stay closed. Use the agent tool flow for these calls.

To update, keep the same `id`, increase `version`, build and pack again, then install the new file through the permission review. Rebuild and reinstall to apply changes to `.ts`, `.html`, or `.css`. The ID `presentation` is reserved for the bundled Studio. Rebuild frontends packaged with an older SDK so the bridge can receive the document-scoped token.

#### 6. Use services and documents

To call an API with a bearer token, declare the service in `definePlugin`. Replace `api.example.com` with your service.

```ts
permissions: ['network:request', 'credentials:use'],
services: [{
  id: 'research_api', name: 'My API',
  base_url: 'https://api.example.com/', methods: ['GET', 'POST'],
  credential: { id: 'api_token', header: 'Authorization', prefix: 'Bearer ' },
}],
```

Inside `execute`, the WASM client is synchronous.

```ts
import { createHostClient } from '@mlx-pilot/plugin-sdk';
const host = createHostClient();
// Call search() inside execute. Avoid requests during the build.
function search() {
  if (!host.credentials.status('research_api').configured)
    throw new Error('Add the key under Plugins → Configure.');
  const response = host.http.request({
    service: 'research_api', path: '/v1/search?q=design', method: 'GET',
  });
  if (response.status !== 200) throw new Error('The search failed.');
  return response.body; // The host supplies Authorization.
}
```

On the frontend, `createFrontendClient()` exposes the same capabilities with Promises. This example edits the first authorized document using its current revision.

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';
const host = createFrontendClient();
// Call from a UI button.
async function updateBrief() {
  const projects = await host.documents.list();
  if (!projects.length) throw new Error('Authorize a project under Configure.');
  const project = await host.documents.get(projects[0].id);
  return host.documents.edit({
    id: project.id, base_revision: project.revision,
    operations: [{ type: 'set_brief', text: 'Brief supplied by the user.' }],
  });
}
```

`documents.get` returns image metadata. `documents.create({ title })` requires creation authorization and grants the plugin access to the new project. `documents.edit` applies revision-checked operations and rejects stale revisions. A WASM tool that writes documents or sends HTTP POST, PUT, PATCH, or DELETE must declare `mutating: true`. Agent calls to those tools require **Full** execution mode.

Manage credentials from the plugin settings. The SDK exposes only the configured status through `credentials.status(service)`.

Local clients can also call an installed tool over HTTP using the daemon address.

```bash
curl --fail-with-body http://127.0.0.1:11435/agent/wasm-plugins/my_plugin/tools/summarize_numbers \
  -H 'Content-Type: application/json' \
  -d '{"values":[10,20,30]}'
```

Send the tool input directly as the request body. If you changed `APP_BIND_ADDR`, use the configured daemon address.

The [Number Lab example](plugins/number-lab) combines a WASM tool and frontend. [Reading Notes 1.1.0](plugins/reading-notes) searches the public Open Library catalog and produces an editable notebook with a cover, references and next steps. Sources appear in the brief and presenter notes. Build and package it with `npm ci --prefix plugins/reading-notes`, `npm run build --prefix plugins/reading-notes`, and `npm run pack --prefix plugins/reading-notes`. Install it and authorize **Open Library** and document creation in **Configure**. In the frontend, use **Search Books** or **Create Reading Notebook**. Notebook creation searches again and uses the catalog metadata to compose three to seven slides for one to five works, without model inference. The `urban gardens` example contains five slides. The notebook is editable using the canvas, code, or model chat and exports from [Presentation Studio](plugins/presentation-studio).

[Plugin architecture, SDK, permissions, and API](docs/plugin-platform.md)

---

## Core concepts

### What is a daemon?

A daemon is a background process that waits for requests. In this project, the daemon serves local HTTP at `127.0.0.1:11435` by default and exposes endpoints including `/health`, `/models`, `/chat`, and `/catalog/...`.

### Project layers

1. Backend (Rust)
   - HTTP server with health, model, chat, and catalog endpoints.
   - Dynamic routing to inference providers.

2. Remote catalog
   - Hugging Face integration for search, model details, and downloads.

3. Desktop interface (Tauri)
   - Native application with Chat and Models tabs.

### Cargo workspace

The repository contains a Rust workspace with core, provider, and daemon crates, alongside the desktop app.

---

## Core API and providers

The Rust HTTP daemon exposes these endpoints.

- `GET /health`
- `GET /models`
- `POST /chat`
- `POST /chat/stream`
- `GET /catalog/sources`
- `GET /catalog/models`
- `POST /catalog/downloads`
- `GET /catalog/downloads`
- `GET /catalog/downloads/{job_id}`

The MLX provider runs local models through its CLI, `mlx_lm.generate` by default.
The bundled llama.cpp provider uses a daemon-managed `llama-server`.
The optional Ollama provider connects on demand. The Tauri desktop app serves a static frontend.

---

## Agent

The [MLX-Pilot Agent](docs/agent_architecture.md) runs inside the Rust daemon and uses your selected model and tools.

### Features

- Rust agent loop with multiple turns and tool calls.
- `SKILL.md`-compatible loader that avoids injecting the full body into the prompt.
- Adaptive prompts for local and remote models.
- Compatibility report for skills, tools, and API endpoints.

The agent has a dedicated API.

- `POST /agent/run`
- `POST /agent/gateway/events`
- `POST /agent/stream` (NDJSON stream of answer, tool, and approval events)
- `GET /agent/providers`
- `GET/POST /agent/config`
- `GET /agent/skills`
- `POST /agent/skills/reload`
- `GET /agent/tools`
- `GET /agent/compat/report`
- `GET /agent/audit`
- `POST /agent/approve`

### Inference providers

- Run local models with `mlx`, `llamacpp`, `strata`, or `ollama`.
- Use remote models through `openai`, `anthropic`, `groq`, `openrouter`, or `deepseek`.
- Custom endpoint (`custom`) with `base_url` and headers.
- Configurable fallback between primary and secondary providers.

### Security

- `PolicyEngine` with glob-based allow and deny rules, sensitive path restrictions, and outbound network controls.
- `ApprovalService` with `auto`, `ask`, and `deny` modes.
- Structured JSONL `AuditLog` for the execution trail.
- Enterprise/paranoid mode includes the following.
  - Declarative permissions per skill (`fs_read`, `fs_write`, `network`, `exec`, `secrets_access`)
  - Skill integrity checking with SHA-256 and optional pinning.
  - An encrypted local vault for API keys.
  - Air-gapped and owner-only modes.

### Desktop interface

- **Agent** tab with provider, model, execution, and security settings.
- Controls for active skills and tools.
- Control plane for channels, plugins, skills, tools and policies, context and memory, and runtime health.
- Agent chat integrated into the main desktop workflow.
- **Workflows** tab with a visual editor and the native `mlx-flow` engine. It runs without an external service or API key. [Workflow guide](docs/workflows.md)

### Agent validation

Check current compatibility with `GET /agent/compat/report`. Run the desktop smoke tests from the repository root.

```bash
cd apps/desktop-ui
npm run test:e2e:channels-smoke
npm run test:e2e:skills-smoke
npm run test:e2e:agent-control-plane
npm run test:e2e:agent-workspace-ui
```

---

## Repository structure

```text
mlx-ollama-pilot/
|-- Cargo.toml
|-- crates/
|   |-- core/
|   |-- agent-core/
|   |-- agent-tools/
|   |-- agent-skills/
|   |-- providers/
|   |   |-- mlx/
|   |   |-- llamacpp/
|   |   |-- ollama/
|   |   '-- http_llm_provider/
|   |-- bench_agent/
|   '-- daemon/
|-- apps/
|   '-- desktop-ui/
|       |-- ui/
|       '-- src-tauri/
'-- scripts/
```

| Path | Responsibility |
|---|---|
| `crates/core` | Domain contracts, including types, errors, and the `ModelProvider` trait. |
| `crates/agent-core` | Agent loop, prompt builder, policy, approvals, auditing, and skill runtime. |
| `crates/agent-tools` | Read, write, edit, list, and execute tools and the I/O sandbox. |
| `crates/agent-skills` | Skill parser and loader, with compatibility metadata. |
| `crates/providers/mlx` | MLX provider. |
| `crates/providers/llamacpp` | Bundled llama.cpp provider. |
| `crates/providers/ollama` | Ollama provider. |
| `crates/providers/http_llm_provider` | Generic HTTP provider for OpenAI-compatible and Anthropic APIs. |
| `crates/daemon` | Main HTTP server. |
| `apps/desktop-ui` | Tauri desktop app and frontend. |
| `scripts` | Convenience scripts for macOS and Linux (`run-desktop.sh` and `stop-daemon.sh`). |

---

## Requirements

### General requirements

- Rust 1.100.1 via `rustup` (the version used to build 0.1.5)
- For MLX, Python with `mlx-lm` in the daemon's environment
- Local models

### Windows

Install Rust and Visual Studio Build Tools.

```powershell
winget install -e --id Rustlang.Rustup
winget install -e --id Microsoft.VisualStudio.2022.BuildTools
```

Select the following components in the Visual Studio Build Tools installer.

- `Desktop development with C++`
- `MSVC v143`
- `Windows 10/11 SDK`

Verify the installation.

```powershell
rustup --version
cargo --version
```

If `cargo` is missing from PATH, add the Cargo binaries.

```powershell
$env:Path += ";$env:USERPROFILE\.cargo\bin"
cargo --version
```

Install the Tauri CLI.

```powershell
cargo install tauri-cli --locked
```

### macOS/Linux

- Rust 1.100.1 via `rustup` (the version used to build 0.1.5)
- Native system build tools

---

## Run from source

### Daemon only

```bash
cargo run -p mlx-ollama-daemon
```

### Desktop with the embedded daemon

From the repository root, launch Tauri in one terminal.

```sh
cd apps/desktop-ui/src-tauri
cargo tauri dev
```

The desktop starts its own daemon, normally on port 11435. To use a separate daemon, set `MLX_PILOT_DISABLE_EMBEDDED_DAEMON=1` before opening Tauri. Use the command above to test on-demand startup. The legacy `scripts/run-desktop.sh` helper can install dependencies and restart a daemon.

---

## Build a release

### Daemon

```bash
cargo build -p mlx-ollama-daemon --release
```

### Desktop (Tauri)

On Windows, stage the engine before building. See the [Windows packaging guide](README_DEV.md#windows-engine).

```bash
cd apps/desktop-ui/src-tauri
cargo tauri build
```

The build writes these artifacts.

- Daemon (Windows): `target\release\mlx-ollama-daemon.exe`
- Daemon (Unix): `target/release/mlx-ollama-daemon`
- Bundle desktop: `apps/desktop-ui/src-tauri/target/release/bundle/...` (such as `.msi`, `.exe`, `.dmg`, `.deb`, and `.AppImage`)

---

## Install MLX Pilot

Download the [latest release](https://github.com/MLX-Pilot/MLX-Pilot/releases/latest) for your system.

| System | Installer | Portable |
| --- | --- | --- |
| macOS on Apple Silicon | `MLX-Pilot-<version>-macos-arm64.dmg` | `MLX-Pilot-<version>-macos-arm64-portable.zip` |
| Windows x64 | `MLX-Pilot-<version>-windows-x64-setup.exe` | `MLX-Pilot-<version>-windows-x64-portable.zip` |
| Debian or Ubuntu x64 | `MLX-Pilot-<version>-linux-amd64.deb` | `MLX-Pilot-<version>-linux-amd64-portable.tar.gz` |
| Debian or Ubuntu ARM64 | `MLX-Pilot-<version>-linux-arm64.deb` | `MLX-Pilot-<version>-linux-arm64-portable.tar.gz` |

Verify your download against `SHA256SUMS.txt`. Extract the full portable archive before launching the app. On Windows, keep `MLX-Pilot-Data` when updating. See the [development guide](README_DEV.md) for build instructions.

---

## Daemon environment variables

| Variable | Default | Description |
|---|---|---|
| `APP_BIND_ADDR` | `127.0.0.1:11435` | Daemon address and port |
| `APP_LOCAL_PROVIDER` | `auto` | `auto`, `mlx`, `llamacpp`, or `ollama` |
| `APP_MODELS_DIR` | `~/mlx-pilot-models` | Local model directory |
| `APP_MLX_COMMAND` | `mlx_lm.generate` | MLX command, preferring the `~/mlx-env` environment |
| `APP_MLX_PREFIX_ARGS` | empty | Arguments before the model and prompt |
| `APP_MLX_SUFFIX_ARGS` | empty | Arguments after the prompt |
| `APP_MLX_TIMEOUT_SECS` | `900` | Inference timeout in seconds |
| `APP_MLX_AIRLLM_ENABLED` | `true` | Enables the Rust-orchestrated low-memory fallback for large models |
| `APP_MLX_AIRLLM_THRESHOLD_PERCENT` | `70` | Physical RAM threshold (%) for the fallback |
| `APP_MLX_AIRLLM_PYTHON_COMMAND` | `~/mlx-env/bin/python` (`python` on Windows) | Python interpreter for the fallback bridge |
| `APP_MLX_AIRLLM_RUNNER` | `scripts/mlx_airllm_bridge.py` | Fallback bridge script |
| `APP_MLX_AIRLLM_BACKEND` | `auto` | Bridge backend (`auto`, `original` for AirLLM, or `legacy` for mlx_lm) |
| `APP_LLAMACPP_SERVER_BINARY` | `llama-server` | llama.cpp server binary |
| `APP_LLAMACPP_BASE_URL` | `http://127.0.0.1:11439` | llama.cpp server URL |
| `APP_LLAMACPP_AUTO_START` | `true` | Allows `llama-server` to start on an inference request |
| `APP_LLAMACPP_AUTO_INSTALL` | `true` | Allows provisioning on demand. Desktop disables this by default when it finds the bundled binary |
| `APP_LLAMACPP_CONTEXT_SIZE` | `16384` | Context window |
| `APP_LLAMACPP_GPU_LAYERS` | `999` | Layers on the GPU |
| `APP_LLAMACPP_EXTRA_ARGS` | empty | On Windows with a single NVIDIA Vulkan GPU, the managed engine uses batches of 64 and disables CoopMat2 for faster cancellation. This can slow prompt processing. Explicit batch or device options bypass this tuning. Use `-b 2048 -ub 512` for the b9601 batch defaults |
| `APP_OLLAMA_BASE_URL` | `http://127.0.0.1:11438` | Managed endpoint. Saved profiles keep their configured URL |
| `APP_OLLAMA_AUTO_START` | `true` | Allows the managed process to start on demand. Set to `false` for an external server |
| `APP_OLLAMA_AUTO_INSTALL` | `true` | Allows a managed installation after explicit approval |
| `APP_REMOTE_DOWNLOADS_DIR` | `APP_MODELS_DIR` | Catalog download directory |
| `APP_HF_API_BASE` | `https://huggingface.co` | Hugging Face API base URL |
| `APP_HF_PYTHON` | venv or `python3` | Python interpreter for Hugging Face tooling |
| `APP_HF_TOKEN` | empty | Hugging Face token for private or gated models |
| `APP_CATALOG_SEARCH_LIMIT` | `18` | Search result limit |
| `APP_CATALOG_DOWNLOAD_TIMEOUT_SECS` | `21600` | Download timeout in seconds |

---

## Test the API

With the daemon running, check its health and list models.

```bash
curl http://127.0.0.1:11435/health
curl http://127.0.0.1:11435/models
```

Send a chat request.

```bash
curl -X POST http://127.0.0.1:11435/chat \
  -H 'Content-Type: application/json' \
  -d '{
    "model_id": "Qwen3-Coder-30B-A3B-Instruct-MLX-4bit",
    "messages": [{"role":"user", "content":"Explique recursao em uma frase."}],
    "options": {"temperature":0.2, "max_tokens":128}
  }'
```

---

## Quick reference

- Backend: `crates/daemon`
- Providers: `crates/providers/*`
- Desktop UI: `apps/desktop-ui`
- Windows development: two terminals (`cargo run` + `cargo tauri dev`)
- Distribution: `cargo tauri build` and publish installers.

## License

MLX Pilot is available under the [MIT License](LICENSE). Bundled third-party components retain their own license notices.
