# Native workflows (`mlx-flow`)

English · [Português (Brasil)](workflows.pt-BR.md)

MLX Pilot saves and runs workflows in an engine compiled into the daemon. It replaces the earlier n8n integration, which required a server at `127.0.0.1:5678`, a manually created API key, and an n8n runtime built from `vendor/n8n` using Node.js 24+ and pnpm.

## Architecture

The standalone engine lives in `crates/flow`.

| Module | Responsibility |
| --- | --- |
| `model` | `mlxflow.v1` node and edge model. |
| `graph` | Structural validation and layered topological sorting using Kahn's algorithm. |
| `expr` | Interpreter for `{{ ... }}` expressions. |
| `registry` | `NodeExecutor` contract and node-type catalog. |
| `engine` | Asynchronous scheduler using Tokio. |
| `nodes` | Built-in nodes. |
| `host` | `FlowHost` trait for agent and tool access. |
| `store` | On-disk storage for workflows and runs. |
| `import` | Offline converter for n8n exports. |
| `mcp` | Model Context Protocol client using JSON-RPC over stdio. |

The daemon implements `FlowHost` in `crates/daemon/src/flows.rs`. The full engine can be tested without starting an inference provider.

### Execution

1. The engine validates the graph and converts it into topological layers.
2. Nodes in a layer run in parallel up to `settings.max_parallel`.
3. Each layer waits for the previous one, so nodes see completed upstream outputs.
4. A node runs only if at least one inbound edge is active. An edge is active when its source succeeded and emitted items on that port. This is how `flow.if` skips the unselected branch.

Validation rejects cycles and reports the full cycle path.

## `mlxflow.v1` format

```json
{
  "schema": "mlxflow.v1",
  "name": "Resumo diario",
  "active": false,
  "nodes": [
    {
      "id": "n1",
      "name": "Inicio",
      "kind": "trigger.manual",
      "parameters": {},
      "position": { "x": 240, "y": 200 }
    },
    {
      "id": "n2",
      "name": "Dobrar",
      "kind": "data.set",
      "parameters": {
        "keep_only_set": true,
        "assignments": [{ "name": "dobro", "value": "{{ $json.n * 2 }}" }]
      },
      "position": { "x": 500, "y": 200 }
    }
  ],
  "edges": [{ "from": "n1", "to": "n2" }],
  "settings": { "timeout_secs": 300, "max_parallel": 8, "save_runs": true }
}
```

Edges use a flat list with explicit source ports. Renaming a node leaves connections intact. Position is an object with `{ x, y }`. The node kind defines its contract.

Node names must be unique within a workflow. Expressions use the name in `$node["Name"]`, so validation rejects duplicates.

### Per-node options

| Field | Effect |
| --- | --- |
| `disabled` | Passes input to output without running the node. |
| `on_error` | `stop` (default) aborts the run, and `continue` passes through the input items. |
| `retry` | `{ "max_attempts": 3, "delay_ms": 500 }` configures retries, with at most 10 attempts. |

## Built-in nodes

| Type | What it does |
| --- | --- |
| `trigger.manual` | Runs on demand from the Run button or API. |
| `trigger.webhook` | Exposes `/flows/webhook/<path>` on the daemon. |
| `trigger.schedule` | Runs on a six-field cron expression. |
| `http.request` | Sends one HTTP request per input item. |
| `data.set` | Sets fields on each item. Dotted names create nested objects. |
| `flow.if` | Splits items across the `true` and `false` outputs. |
| `flow.merge` | Collects items from multiple branches. |
| `debug.log` | Records a message in run history and passes through the items. |
| `agent.run` | Calls the MLX Pilot agent in the same process. |
| `tool.call` | Runs an agent tool inside the existing sandbox. |
| `mcp.call` | Calls a tool from a Model Context Protocol server. |

The in-process agent and tool calls need no extra HTTP round trip or credentials. `tool.call` uses the agent's existing `ToolRegistry` and sandbox.

`GET /flows/node-types` publishes labels, colors, defaults, and form fields. The editor palette and inspector use this catalog, so registering a node in Rust makes it available in the interface.

### Fields inherited from the app

A `FieldSpec` can declare an `options_source`. The daemon returns the source name, and the interface resolves it from the same lists used in other tabs.

| Source | Values |
| --- | --- |
| `agent_providers` | **Local (MLX Pilot)** and **Cloud** provider groups. |
| `agent_models` | Installed local models and models from configured cloud providers, in the same groups. |
| `flow_tools` | Registered agent tools for `tool.call`. |
| `mcp_servers` | Configured, enabled MCP servers. |
| `mcp_tools` | Tools from the MCP server selected in the node. |

A new `agent.run` node inherits the active provider and model. Choosing a model updates the provider and, for cloud models, the profile. Choosing a provider resets the model if the current model is unavailable for that provider.

Fields marked `advanced` are collapsed under **Advanced** in the inspector. Leave `base_url` and `temperature` on `agent.run`, or `workspace_root` on `tool.call`, blank to use the agent's existing settings.

### Editor interactions

| Action | How |
| --- | --- |
| Connect | Drag from the output to the destination node, or click the output and then the input. |
| Chain | Add a node from the palette while another node is selected to connect them. |
| Duplicate | `Ctrl+D`. |
| Undo / redo | `Ctrl+Z` / `Ctrl+Shift+Z` or `Ctrl+Y`. |
| Remove node | `Delete`. |
| Remove connection | Click the line. |
| Cancel connection | `Esc`. |

After a run, node colors show their results and each edge shows how many items crossed it.

## Expressions

Parameter strings containing `{{ ... }}` are templates. A standalone expression keeps its JSON type, so `{{ 1 + 1 }}` returns the number `2`. If other text surrounds the expression, its result is interpolated into the string.

The deterministic interpreter runs independently of JavaScript and has no filesystem, network, or process environment access.

### Variables

| Variable | Value |
| --- | --- |
| `$json` | Current item. |
| `$items` | All input items for the node. |
| `$index` | Index of the current item. |
| `$node["Name"]` | `{ json, items, count }` from an earlier node. |
| `$env` | Variables supplied to the run. |
| `$now` | Execution time in RFC 3339 format. |
| `$runId`, `$flowId`, `$nodeName` | Run identifiers. |

A missing property returns `null`. An unknown variable raises an error to surface typos.

### Operators and functions

Operators include `+ - * / %`, `== != < <= > >=`, and `&& || !`. Logical AND and OR short-circuit. A negative index counts from the end, as in `$json.list[-1]`.

Available functions are `upper`, `lower`, `trim`, `str`, `json`, `parseJson`, `num`, `bool`, `len`, `abs`, `round`, `min`, `max`, `default`, `if`, `contains`, `split`, `join`, `replace`, `keys`, `values`, `get`, `now`, and `uuid`.

```
{{ upper($json.user.name) }}
{{ default($json.titulo, 'sem titulo') }}
{{ $node["Buscar dados"].json.status == 200 }}
{{ join(split($json.tags, ','), ' | ') }}
```

For `!`, `&&`, `||`, and `flow.if`, `null`, `false`, `0`, an empty string, an empty array, and an empty object are false. Other values are true.

## API

| Route | Effect |
| --- | --- |
| `GET /flows` | Lists saved workflows. |
| `POST /flows` | Validates and creates or updates a workflow. |
| `GET /flows/{id}` | Gets a complete workflow. |
| `DELETE /flows/{id}` | Deletes a workflow and its history. |
| `POST /flows/{id}/run` | Runs a workflow and returns the full record. |
| `POST /flows/validate` | Validates a workflow without saving it. |
| `GET /flows/node-types` | Lists node types and tools. |
| `GET /flows/runs` | Lists run history for all workflows. |
| `GET /flows/{id}/runs` | Lists a workflow's run history. |
| `GET /flows/runs/{run_id}` | Gets a complete run. |
| `POST /flows/import/n8n` | Converts an n8n workflow. |
| `ANY /flows/webhook/{path}` | Triggers a webhook. |

Run a workflow by ID.

```bash
curl -s -X POST http://127.0.0.1:11435/flows/$FLOW_ID/run \
  -H 'content-type: application/json' \
  -d '{"payload": {"n": 30}}'
```

The `payload` supplies the first node's items. A JSON array produces multiple items.

## Automatic triggers

Webhooks and schedules are published while the workflow's `active` switch is enabled. Inactive workflows can still be run manually.

The scheduler checks every 30 seconds, keeping each trigger's last occurrence in memory to avoid repeating it across checks. When the daemon first sees a scheduled trigger after startup, it records the time and resumes future execution.

`trigger.webhook` accepts these `response_mode` values.

- `last_node` (default) returns the workflow's output.
- `immediate` returns `202` and runs the workflow in the background.

## MCP servers

Configure servers under **Workflows → MCP Servers** for `mcp.call` nodes. The client in `crates/flow/src/mcp.rs` implements `initialize`, `notifications/initialized`, `tools/list`, and `tools/call`.

The daemon starts the server process for each call, exchanges line-delimited JSON-RPC 2.0 over stdin and stdout, and shuts down the child when done. The per-call process trades startup time for a short-lived connection. The `McpTransport` trait lets tests exercise the protocol without starting a process.

### Configure a server

| Field | Example |
| --- | --- |
| Name | `arquivos` |
| Command | `npx` |
| Arguments, one per line | `-y` / `@modelcontextprotocol/server-filesystem` / `G:/TCC` |
| Environment, one `KEY=value` per line | `GITHUB_TOKEN=...` |

After saving, select **Test** to start the server, query `tools/list`, and populate the node's tool picker. The configuration lives at `<config>/mcp-servers.json`. Disabled servers are hidden from the picker and reject calls before starting a process.

### Routes

| Route | Effect |
| --- | --- |
| `GET /flows/mcp/servers` | Lists configured servers and cached tools. |
| `POST /flows/mcp/servers` | Creates or replaces a server by name. |
| `DELETE /flows/mcp/servers/{name}` | Removes a server. |
| `POST /flows/mcp/servers/{name}/probe` | Connects, lists tools, and updates the cache. |

### Verify without the network

`scripts/mcp-echo-server.mjs` is a minimal stdio MCP server with `eco` and `somar` tools. These commands verify the integration without downloading a package.

```bash
curl -s -X POST http://127.0.0.1:11435/flows/mcp/servers -H 'content-type: application/json' -d '{"name":"eco-teste","command":"node","args":["./scripts/mcp-echo-server.mjs"],"enabled":true}'
```

```bash
curl -s -X POST http://127.0.0.1:11435/flows/mcp/servers/eco-teste/probe
```

## Storage

MLX Pilot writes one JSON file per workflow under `<config>/flows/` and one per run under `<config>/flow-runs/`. Writes are atomic using a temporary file and rename. Run history retains the most recent 200 entries. Stored output samples are capped at 20 items per node and 8,000 characters per item.

## Import from n8n

`POST /flows/import/n8n` converts an exported file locally. The editor's **Import** button detects the format automatically.

Supported nodes include `manualTrigger`, `webhook`, `scheduleTrigger`, `cron`, `httpRequest`, `set`, `if`, `filter`, `merge`, `noOp`, and `respondToWebhook`. An `httpRequest` to `/agent/run` becomes the native `agent.run` node.

The importer maps unsupported nodes to `debug.log` and records their original types and parameters in notes. This preserves the graph structure for review. The API includes `warnings` and `unsupported_kinds` in each response.

Import limitations are reported as warnings.

- Only the first `if` condition is converted.
- Multiple source outputs other than those of `if` are combined into the main output.
- The n8n `Code` node has no JavaScript runtime equivalent in this engine.

## Recorded demonstration

`docs/media/workflow-demo.mp4` shows the full editor workflow. A manual trigger supplies a support ticket, `agent.run` asks the local model to classify it, and `flow.if` routes the result. The interface shows every node result, the skipped branch, and the edge item counts.

The recorded run used Ollama's `qwen2.5:7b-instruct-q4_K_M`, processed 144 tokens, and returned `URGENTE`, which determined the branch.

To re-record, start the daemon and serve the desktop assets.

```bash
node scripts/static-server.mjs apps/desktop-ui/ui 5610
```

```bash
node scripts/record-workflow-demo.mjs http://127.0.0.1:5610 http://127.0.0.1:11500 "Triagem de chamados com IA"
```

The Playwright script draws its own cursor and writes a `.webm` under `docs/media/`. To convert the result, run the following command.

```bash
ffmpeg -i docs/media/workflow-demo.webm -c:v libx264 -crf 23 -pix_fmt yuv420p -movflags +faststart docs/media/workflow-demo.mp4
```

## Tests

```bash
cargo test -p mlx-flow
```

```bash
npm --prefix apps/desktop-ui run test:e2e:agent-workspace-ui
```

The integration smoke starts a real daemon with temporary settings, models, workspace, and a free local port. It runs without Ollama, an installed model, npm dependencies, or an external service.

```bash
cargo build -p mlx-ollama-daemon
node scripts/smoke-native-workflows.mjs target/debug/mlx-ollama-daemon
```

On Windows, append `.exe` to the binary path. This test covers persistence, expressions, both condition branches, history, cycle validation, n8n import, webhook triggers, stdio MCP, and reading a file in an isolated workspace. It removes the temporary data and shuts down the daemon. Validate live model inference separately.

To verify preview servers and interface integration, run these checks.

```bash
node --test scripts/tests/preview-servers.test.mjs
npm ci --prefix apps/desktop-ui
node --test apps/desktop-ui/e2e/*.test.js
```

CI runs these checks alongside Rust tests, Clippy, and formatting.
