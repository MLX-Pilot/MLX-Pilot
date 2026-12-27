# WASM plugins and Presentation Studio

English · [Português (Brasil)](plugin-platform.pt-BR.md)

## Use Presentation Studio

Start the daemon and open **Presentations**. The packaged app includes the editor and exporters and supports offline editing and export without installing Node, npm, or a separate Chromium.

1. Create a project and select layouts for covers, content, comparisons, images, charts, tables, or closing slides.
2. Upload PNG, JPEG, or WebP files under **Images**, or drag them into the editor. Add a description for the model, select **Insert** to add the asset, or use **Palette** to extract an accent color. Palette imports accept JSON, TXT, or CSS with `#RRGGBB` values ordered background, text, accent, and secondary.
3. Pick an installed local model, provide a brief, and request edits in chat. The model receives the current slide, deck structure, and resource descriptions. Image bytes stay in the editor.
4. Drag or resize elements, or use the inspector to change content, position, fonts, colors, order, chart or table data, and animations. Undo, redo, and persistent history let you recover edits.
5. **Code and Validation** exposes structured HTML, local CSS, JavaScript, and JSON. Authoring JavaScript receives `deck` in an isolated evaluator. An example edit is `deck.slides[0].elements[0].animation = "rise";`.
6. **Present** opens the player. Arrows and Space navigate, F switches to fullscreen, and Close returns to the editor. Exported HTML runs offline.
7. Export PDF, PPTX, HTML, or JSON. Reimport project JSON to continue editing with its images. If an autosave revision conflicts with a saved revision, export local JSON or reload the saved version.

| Format | Preserves | Limits |
| --- | --- | --- |
| Project JSON | Editable source, images, CSS, script, notes, and animations. | Authoring and reimport format, up to 24 MB. |
| HTML | Layout, CSS, entrance animations, and transitions. | Offline player. Authoring scripts are evaluated before export. |
| PDF | Rendered 16:9 output, one page per slide. | Static raster pages. |
| Editable PPTX | Editable text, shapes, images, tables, charts, and notes. | Arbitrary CSS and animations are outside the exported structure. |
| PPTX as images | One image per slide, including custom CSS. | Select this option in the editor for visual fidelity. Editing is limited to the slide image. |

The PPTX and PDF exporters share the structured source document. Slides use 1280 × 720. PPTX preserves a 16:9 ratio and converts dimensions to inches and points.

## Architecture

```mermaid
flowchart TD
  Chat[Chat local / ferramentas do agente] --> Broker[Daemon: políticas, revisões e permissões]
  Editor[Editor: mouse, HTML, CSS e JS] --> Broker
  Broker --> WASM[Extism / Wasmtime: plugin WASM]
  Frontend[Frontend isolado do plugin] --> Broker
  WASM --> Host[Broker de capacidades por plugin e workspace]
  Broker --> Host
  Host --> Services[Serviços HTTP autorizados]
  Host --> Vault[Cofre local: injeção de credenciais]
  Host --> Store
  WASM --> Validator[Documento v1 e operações tipadas]
  Validator --> Store[Projetos por workspace e histórico]
  Store --> Editor
  Editor --> Render[Renderer HTML isolado]
  Render --> PDF[PDF visual]
  Editor --> PPTX[PPTX nativo ou visual]
  Editor --> HTML[Player HTML animado]
```

- `crates/plugin-runtime` defines API v1 manifests, checks JSON Schema and SHA-256 integrity, and runs Extism modules within limits.
- `packages/plugin-sdk` provides the TypeScript/JavaScript SDK and the `init`, `build`, `test`, and `pack` commands.
- `crates/presentation` defines the serializable document and atomic operations compiled into the host and guest.
- `plugins/presentation-studio/guest` is the Rust plugin compiled to WASM to apply document edits.
- `crates/daemon/src/presentations.rs` handles storage, revisions, installation, activation, and adaptation to agent tools.
- `crates/daemon/src/plugin_host.rs` handles per-workspace configuration and brokers HTTP, credentials, and documents.
- `plugins/presentation-studio/src` contains the editor, renderer, authoring sandbox, and exporters. The generated bundles ship with the desktop UI.

The plugin design draws on SillyTavern's manifests, declared tools, and user-managed extensions. The Studio panel is bundled. Third-party plugins access selected resources through the versioned broker and can open documents in the editor for export.

Each plugin frontend runs in an opaque-origin iframe. The host validates the sending window and a per-open token. It uses the installed plugin identity. The CSP blocks direct `fetch` and external resources. Navigating the iframe closes the bridge and invalidates the token. Reopening produces a new token.

### Plugin contract

The [provider ABI proposal](provider-plugin-abi.md) describes loading third-party inference providers and includes an executable example.

A `.mlxplugin.json` package contains `manifest` and `wasm_base64`. A manifest declares `api_version: 1`, `id`, `name`, `version`, `permissions`, and `tools`, plus optional `services` and `frontend: {html, css, javascript}` up to 1 MiB. Inventory reports `has_frontend`. The host loads assets on opening. Every tool declares `name`, `description`, `parameters` as a JSON Schema object, `export`, and `mutating`.

Declare up to 20 services as `{id, name, base_url, methods, credential?}`. The optional credential descriptor contains `{id, header, prefix}`. The vault holds the actual key. Service URLs use HTTPS, with HTTP loopback addresses allowed in the manifest. User information, query strings, and fragments are rejected in declared URLs. Users configure the authorized destination per workspace, subject to HTTPS or explicit local-network authorization.

The Extism ABI exchanges UTF-8 JSON. A manifest export names the WASM function, and the agent sees the public name `<plugin_id>__<tool_name>`. IDs and exports use snake case and are limited to 30 characters. Schemas with external references are rejected.

Open **Plugins → Add Plugin**, select the package, review permissions and services, and choose **Install Plugin**. The review lists destinations, methods, and the credential header and prefix. The installer validates and compiles WASM before persisting it. Activation changes affect subsequent calls. The agent rebuilds its tool catalog for each run. Updates use the same installation flow, and bundled updates preserve Studio permissions and activation. The bundled `presentation` ID is reserved.

### Permissions and limits

- `compute` runs pure computation inside the module.
- `network:request` allows brokered requests to a declared, authorized service using an allowed method.
- `credentials:use` checks whether a key is configured and lets the host inject it for the authorized service.
- `documents:read` lists and reads authorized projects. Image metadata excludes `data_url`.
- `documents:write` creates projects with `allow_create` and edits authorized projects using revision-checked operations.
- Every declared permission requires a grant. Revocation or disabling blocks subsequent calls. Agent Locked mode blocks tools, ReadOnly and DryRun block mutations, and a tool that edits documents or uses HTTP methods other than GET, HEAD, and OPTIONS requires `mutating: true` and Full mode. Frontend calls use the same host resource checks.
- WASI supports the JavaScript PDK without manifest-supplied directories or environment variables. Extism's native HTTP interface is disabled. `mlx_host_call` exposes the explicit broker operations. Shell, Tauri, and arbitrary filesystem access are outside the broker contract.
- Each invocation has 100 million instructions of WASM fuel, 256 MiB of memory, and up to 24 MiB of input and output. The timeout is 5 seconds without the broker and 60 seconds with it. WASM packages are limited to 8 MiB. These are per-invocation and package limits.
- The broker allows three HTTP requests per invocation with 15 seconds per request and 45 seconds total. DNS and connection operations have a three-second limit, and request and response bodies are capped at 1 MiB. The broker checks and pins DNS before connecting, with redirects and environment proxies disabled. Private and loopback destinations require opt-in. HTTP reaches only authorized local addresses. The host controls credentials and authentication headers.
- SHA-256 verifies stored WASM integrity. Publisher trust requires a separate mechanism.
- Previews use script-free iframes. JavaScript authoring uses an opaque-origin iframe and worker with a network-blocking CSP and two-second deadline. The host validates the resulting document before persistence.
- Images are embedded. SVG and remote URLs are rejected. CSS rejects imports, URLs, escapes, external fonts, and markup. The HTML exporter also uses a restrictive CSP.
- Projects allow up to 60 slides, 100 elements per slide, 50 images, and 5 MB per uploaded image. Review memory usage before increasing these limits.

### Configuration and authorization

A third-party plugin's **Configure** panel is available even when disabled. It manages grants, authorized service URLs, local-network consent, credentials, and allowed document IDs. **Allow Creating Presentations** is independent of access to existing projects.

Services start disabled and documents start unauthorized. Leave the credential field blank to keep its value, enter a replacement, or select **Remove Saved Credential**. The configuration GET response reports only `credential_set`, while the SDK exposes `credentials.status(service)` as `{configured: boolean}`. The local vault stores encrypted keys.

Grants apply to the installed plugin. Services, document IDs, `allow_create`, and keys are scoped to a workspace. Changes to declared services or permissions reset service and document authorizations. A key can survive if its service and credential ID are unchanged. Calls still require renewed destination approval. Uninstalling deletes plugin configuration and vault entries and preserves the documents.

Saving configuration refreshes an authorized frontend or closes it when a required permission was revoked. Renew permissions to open it again. Rebuild and reinstall older frontends when upgrading the SDK so their messages carry the current per-document token.

### Persistence and concurrency

Studio stores data in `presentation-studio` alongside daemon settings. Projects are separated by a hash of the canonical workspace path. The daemon validates IDs before constructing paths. It saves through a temporary file and rename, checks the base revision, and returns HTTP 409 on conflict. Persistent history and local undo/redo each retain up to 20 entries.

Invalid imports and authoring results preserve the existing valid document. WASM operation batches are atomic. The guest receives image references and metadata, and the host restores the original bytes before saving. With concurrent editors, reload after a revision conflict. State is local to the current installation.

## SDK tool development

To build, add Node 20+, npm, the [Extism JavaScript PDK](https://github.com/extism/js-pdk) (`extism-js`), and Binaryen (`wasm-opt` and `wasm-merge`) to PATH. Installing an existing package requires the desktop app.

```sh
npm ci --prefix packages/plugin-sdk
node packages/plugin-sdk/src/cli.mjs init my_plugin
cd my_plugin
npm install
npm run build
npm run pack
```

The scaffold takes the SDK from this checkout through a local `file:` dependency.

```ts
import { definePlugin, defineTool } from '@mlx-pilot/plugin-sdk';
export default definePlugin({
  id: 'calculator', name: 'Calculator', version: '1.0.0',
  permissions: ['compute'],
  tools: [defineTool({
    name: 'sum', description: 'Sum user-provided values.',
    parameters: {
      type: 'object',
      properties: { values: { type: 'array', items: { type: 'number' }, maxItems: 100 } },
      required: ['values'], additionalProperties: false
    },
    execute({values}: {values: number[]}) {
      return {sum: values.reduce((a, b) => a + b, 0)};
    }
  })]
});
```

`execute` must return JSON synchronously. Use `createHostClient()` to request declared capabilities from the guest. Use trusted source code for builds because the manifest generator executes developer-supplied definitions. The installer accepts a JSON/WASM bundle.

Create `fixtures.json` with `[{"tool":"sum","input":{"values":[2,3]},"expected":{"sum":5}}]` and run `npx mlx-plugin test`. Fixture tests run in local JavaScript. Install and exercise the compiled module against the daemon to validate the ABI and limits.

### Services, credentials, and documents

`createHostClient()` is synchronous in WASM. `createFrontendClient()` provides the same operations through Promises and adds `invoke(tool, input)` for calling the plugin's tools. The bridge handles daemon URLs and credentials.

| Call | Input and output |
| --- | --- |
| `host.http.request(input)` | `{service, path, method?, headers?, body?, response_type?}` → `{status, headers, body, encoding}` |
| `host.credentials.status(service)` | Service ID → `{configured: boolean}` |
| `host.documents.list()` | Authorized `{id, title, revision, slides}` entries |
| `host.documents.get(id)` | Structured document with image metadata |
| `host.documents.create({title})` | New document, with its ID authorized for the plugin |
| `host.documents.edit({id, base_revision, operations})` | `{id, revision, slides, diagnostics}` after a WASM edit |

The HTTP `path` starts with a single slash, may include a query, and stays on the configured service origin. Select `json` (default), `text`, or `base64` as `response_type`. Check `response.status` for HTTP errors. Permission, configuration, transport, and limit failures raise client errors. Reserved headers such as authentication are controlled by the host.

Replace the example domain below with your service and authorize it in **Configure**.

```ts
import { createHostClient, definePlugin, defineTool } from '@mlx-pilot/plugin-sdk';

const host = createHostClient();
export default definePlugin({
  id: 'research_api', name: 'Minha API de pesquisa', version: '1.0.0',
  permissions: ['network:request', 'credentials:use'],
  services: [{
    id: 'research', name: 'Pesquisa', base_url: 'https://api.exemplo.com/',
    methods: ['GET'],
    credential: { id: 'api_token', header: 'Authorization', prefix: 'Bearer ' },
  }],
  tools: [defineTool({
    name: 'search', description: 'Consultar a API de pesquisa configurada.',
    parameters: {
      type: 'object', properties: { query: { type: 'string', maxLength: 160 } },
      required: ['query'], additionalProperties: false,
    },
    execute({ query }: { query: string }) {
      if (!host.credentials.status('research').configured)
        throw new Error('Cadastre a chave em Plugins → Configurar.');
      const response = host.http.request({
        service: 'research', path: '/v1/search?q=' + encodeURIComponent(query),
        method: 'GET', response_type: 'json',
      });
      if (response.status !== 200) throw new Error('A consulta não foi concluída.');
      return response.body;
    },
  })],
});
```

The host builds `Authorization: Bearer <key>` from the vault. Register or remove secrets through the settings UI and keep them out of plugin manifests, source, fixtures, and inputs. For public services, omit the credential descriptor and permission. For POST, PUT, PATCH, or DELETE, declare the method on the service and `mutating: true` on the tool.

With `documents:read` and `documents:write` granted and a selected project, the frontend can update its brief. On a revision conflict, reread before retrying.

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';
const host = createFrontendClient();
// Ligue esta função ao botão de edição da sua interface.
async function atualizarBriefing() {
  const projects = await host.documents.list();
  if (!projects.length) throw new Error('Selecione um projeto em Configurar.');
  const project = await host.documents.get(projects[0].id);
  return host.documents.edit({
    id: project.id,
    base_revision: project.revision,
    operations: [{ type: 'set_brief', text: 'Briefing informado pelo usuário.' }],
  });
}
window.addEventListener('pagehide', () => host.dispose(), { once: true });
```

Inside WASM, use `createHostClient()`, omit `await`, and declare `mutating: true`. Agent use requires Full mode. `documents.edit` takes Studio operations against authorized documents.

### Reading Notes example

[Reading Notes 1.1.0](../plugins/reading-notes) includes a WASM tool, frontend, and fixtures. It uses HTTPS GET to query Open Library for up to five books and deterministically creates an editable cover, references, and closing page. The brief and notes cite the catalog metadata and URLs.

```sh
npm ci --prefix packages/plugin-sdk
npm ci --prefix plugins/reading-notes
npm test --prefix plugins/reading-notes
npm run build --prefix plugins/reading-notes
npm run pack --prefix plugins/reading-notes
```

Install `plugins/reading-notes/reading_notes-1.1.0.mlxplugin.json`. Authorize Open Library and allow project creation. **Create Reading Notebook** searches again, so the results can differ from a prior **Search Books** request. One to five books produce three to seven slides. The captured `urban gardens` result has five slides. `reading_notes__search_books` searches the catalog. `reading_notes__create_reading_brief` mutates a project and requires Full mode.

The plugin composes the deck before creating the project and applies an optimistic batch. Creation and editing are separate calls, so a later failure can leave the initial empty project. Edit and export the finished notebook from Studio. Titles and authors are limited to 160 code points, with a maximum of three authors. Year is the first publication recorded in the catalog. Missing fields are labeled. Use the catalog as a reference and add your own reading evidence before asking chat for a synthesis.

Fixtures can specify `host_calls` as `{operation, input, result}` or `{operation, input, error}`. The fixture runner verifies ordered calls and inputs without using the network or real keys. Verify the compiled WASM against the real broker as well.

## Agent tools and local model

`presentation_instructions`, `presentation_list`, `presentation_create`, `presentation_get`, `presentation_edit`, and `presentation_validate` are in the general/full toolsets, subject to explicit selection and policies. See [the agent contract](../plugins/presentation-studio/AGENT.md). Open the editor for preview and export.

The chat can create a deck, append slides, or refine the current deck. `src/director.js` orchestrates the selected local model through `/chat` with an 8,192-token window, `json_mode:true`, and bounded output at each stage. Ollama uses [`format: "json"`](https://docs.ollama.com/capabilities/structured-outputs). Other providers use the textual contract.

1. **Planning** establishes audience, purpose, assumptions, style, motion, and outline. The default is five slides, with 1–12 per run.
2. **Composition** requests content without coordinates in one call per slide. `src/design.js` applies seven layouts and three styles, measures line use conservatively, and rejects content that cannot fit. IDs, colors, images, and shapes remain editable.
3. **Editorial review** handles up to three slides per call, using the outline to review clarity, repetition, and consistency. Existing notes are carried forward unless replaced.
4. **Preflight** renders slides through `inspectPresentation` to check clipping, overlap, solid background contrast, and visibility. It allows one visual repair pass and one additional retry per call for invalid JSON or an invalid contract. A failed candidate is never saved.

Every phase receives source text, data, notes, and compressed image metadata. Image bytes stay outside the model requests. Source material is limited to 10,000 UTF-8 bytes and each call to 18,000 bytes of textual input. Divide the task into sections if it exceeds those limits. Charts need explicit label/value pairs or existing series. The checks reject unsupported quantities in recognized units, including percentages, temperatures, deadlines, and some measurements. The checks cover these cases, and factual review is still needed.

Creating a deck over an existing project saves a new identity via POST with `document`. Append uses PUT with optimistic revision checks, preserves existing slides, and validates the old deck before inference. Cancellation or failure before saving preserves the original.

Refinement uses up to 20 WASM operations, first with `dry_run:true` on `/presentations/{id}/edit`. The candidate passes preflight before PUT with `base_revision`. The agent contract's structural validation complements the editor's rendered checks.

`src/quality.js` separates clipping, bounds, text overlap, invisibility, and insufficient contrast errors from warnings about density, small text, and cases where CSS or an image prevents a contrast check. PDF and PPTX export stop on errors. PDF captures at 2× and freezes animations. Native PPTX verifies its exported structured styles. Review custom CSS and imagery visually. Editorial review uses text and image descriptions.

Animation options are none, fade, rise, slide, and zoom, with per-element delays up to 10 seconds. Transitions support none, fade, and slide. The player respects `prefers-reduced-motion`. PDF and PPTX are static.

### Local endpoints

| Method and path | Purpose |
| --- | --- |
| GET/POST `/presentations` | List or create projects |
| GET/PUT `/presentations/{id}` | Read or save with `base_revision` and `document` |
| POST `/presentations/{id}/edit` | Apply WASM `operations` with `base_revision` |
| GET `/presentations/{id}/validate` | Structural and geometric diagnostics |
| GET `/presentations/{id}/history` | Recoverable revisions |
| POST `/presentations/{id}/restore` | Restore a revision as a new revision |
| GET `/presentations/instructions` | Model contract |
| GET/POST `/agent/wasm-plugins` | Inventory or installation with explicit grants |
| PATCH `/agent/wasm-plugins/{id}` | Toggle `enabled` |
| DELETE `/agent/wasm-plugins/{id}` | Remove a package and preserve documents |
| GET `/agent/wasm-plugins/{id}/frontend` | Frontend assets after grant and activation checks |
| GET `/agent/wasm-plugins/{id}/configuration` | Grants, services, credential presence, and document authorization |
| PUT `/agent/wasm-plugins/{id}/configuration` | Update grants, all declared services, and `{ids, allow_create}` for documents |
| POST `/agent/wasm-plugins/{id}/host` | Frontend bridge accepting `{operation, input}` within declared and authorized capabilities |
| POST `/agent/wasm-plugins/bundled/presentation` | Reinstall bundled Studio |
| POST `/agent/wasm-plugins/{id}/tools/{tool}` | Invoke a third-party tool |

Configuration PUT accepts `{grants, services, documents}`. Every service entry includes `{enabled, base_url, allow_private_network}` and may include either `credential` to replace the key or `clear_credential: true` to remove it. GET and PUT return sanitized data. The plugin frontend uses the scoped bridge for these capabilities.

The daemon's browser origin allowlist permits the Tauri UI and local development origins (`localhost`, `127.0.0.1`, `[::1]`, and `tauri.localhost`). The isolated guest uses `postMessage` to ask the host to make local requests. A multiuser deployment would require separate authentication and isolation.

## Development and verification

```sh
npm ci --prefix plugins/presentation-studio
npm ci --prefix packages/plugin-sdk
npm ci --prefix apps/desktop-ui
npm ci --prefix plugins/reading-notes
npm test --prefix plugins/presentation-studio
npm test --prefix packages/plugin-sdk
node --test apps/desktop-ui/e2e/plugin-manager.test.js
npm test --prefix plugins/reading-notes
npm run build --prefix plugins/presentation-studio
cargo test -p mlx-presentation -p mlx-plugin-runtime -p mlx-ollama-daemon -p mlx-agent-core
cargo clippy -p mlx-presentation -p mlx-plugin-runtime -p mlx-ollama-daemon --all-targets -- -D warnings
```

The command below rebuilds both presentation guests with locked dependencies and removes local build paths. Run it before rebuilding the daemon if the Rust contract or either guest changes.

```sh
rustup target add wasm32-unknown-unknown
npm run build:wasm --prefix plugins/presentation-studio
cargo build -p mlx-ollama-daemon
```

Keep source, lockfiles, `plugin.wasm`, and generated UI bundles in sync. CI tests JavaScript and verifies regeneration. The WASM module uses its own Cargo lockfile. Reproducing bytes also requires the same Rust compiler.

For release verification, start an isolated daemon and exercise drafting, images, charts, tables, chat, HTML, CSS, JavaScript, drag, resize, undo, and persistence. Check revision conflict handling and open PDF, PPTX, and HTML exports. Verify proper rejection of disabled plugins, invalid schemas, and runaway JavaScript. Review rendered output before distribution.

Broker checks cover unauthorized services, out-of-scope URL and method, missing local-network opt-in, credential addition, replacement and removal, document authorization, revision conflict, and access in ReadOnly mode. Also exercise configuration while disabled, changes to the manifest, workspace isolation, iframe navigation, token validation, and reinstalling a frontend built with the current SDK.

### Historical checks

On October 10, 2026, the first Studio revision recorded 169 Rust tests, nine JavaScript tests, Clippy with warnings denied, and Tauri `cargo check` on macOS. Browser checks exercised a six-slide deck, image upload, palette, HTML and JavaScript editing, dragging, history, four download formats, player, invalid chat response repair against a real backend and WASM, JavaScript timeouts, and disabled plugin handling. The team visually checked the six-page PDF and inspected native PPTX text, charts, and tables as OOXML. PowerPoint visual verification was outside that run. A TypeScript scaffold built with Extism JS PDK 1.7.0 and Binaryen 133 returned count 3 and sum 14 for `[2,4,8]` through the daemon. A local CPU run of Qwen 2.5 0.5B generated a valid edit that the WASM applied. A later daemon inference test used upgraded Ollama 0.30.7.

The [October 18 demonstration](apresentacao-plugins/README.md) shows two separate five-slide documents: the Reading Notes notebook generated from a catalog query, and an editorial sample prepared with two generated illustrations. The editorial sample has JSON, PDF, PPTX, and HTML exports. The previous baseline recorded 311 Rust tests, 85 JavaScript tests, and four fixtures with CI run 39166027511. The demonstration update recorded 67 Studio tests, three fixtures and eight Reading Notes tests, and compiled WASM calls for `urban gardens` and `café`; both produced five-slide documents. Each result covers its tested revision and scope. [Demonstration sources and evidence](apresentacao-plugins/FONTES-E-CREDITOS.md)

## SDK frontend

Declare `frontend: { html: "src/index.html", script: "src/frontend.ts", style: "src/frontend.css" }` in `definePlugin`. The CLI creates those files at `init` and bundles browser JavaScript at `build`.

```ts
import { createFrontendClient } from '@mlx-pilot/plugin-sdk';
const host = createFrontendClient();
document.getElementById('calculate')!.onclick = async () => {
  const result = await host.invoke('summarize_numbers', { values: [10, 20, 30] });
  document.getElementById('result')!.textContent = JSON.stringify(result);
  // { count: 3, sum: 60 }
};
```

Calls carry correlation IDs, per-document tokens, timeouts, and structured errors. `dispose()` removes listeners and rejects pending calls. The host uses `sandbox="allow-scripts"`, a scoped CSP, and token and window checks. Every daemon call revalidates activation, grants, schema, and limits. HTTP and document operations use the same per-plugin and per-workspace broker. Navigation disconnects the bridge.

SDK 2 adds per-document binding. Rebuild and reinstall frontends bundled with older SDKs. Uninstalling the bundled plugin writes a persistent marker that prevents implicit reinstall on restart. The explicit reinstall action removes the marker.
