# MLX-Pilot Agent architecture

English · [Português (Brasil)](agent_architecture.pt-BR.md)

The MLX-Pilot Agent runs inside the Rust daemon. It uses the selected inference provider for reasoning and applies local policies to tool calls.

## Crates and responsibilities

| Component | Role |
| --- | --- |
| `crates/agent-core` | Agent loop, prompt building, policy, approval, audit, and tool and provider orchestration. |
| `crates/agent-tools` | Built-in tools (`read_file`, `write_file`, `edit_file`, `list_dir`, and `exec`) and sandboxing. |
| `crates/agent-skills` | Reads `SKILL.md` files, capabilities, and integrity hashes. |
| `crates/providers/*` | MLX, llama.cpp, Ollama, and HTTP LLM providers. |
| `crates/daemon` | HTTP API, persistent settings, provider routing, and desktop integration. |
| `apps/desktop-ui` | Agent chat and configuration. |

## Execution flow

1. The UI sends the message and settings to `POST /agent/stream` for NDJSON events or `POST /agent/run` for a single response.
2. The daemon resolves the provider and model and builds a `PolicyConfig`.
3. The runtime loads workspace skills and checks hashes and pins.
4. `AgentLoop` builds the prompt from identity, rules, summarized skills, active tools, and a window of conversation history.
5. The provider returns a final response or structured `tool_calls`.
6. Each tool call passes policy enforcement and any required approval, runs through `ToolRegistry`, and is logged in JSONL.
7. Results feed back into the loop until the model produces a final response or reaches the iteration limit.

### Workspace reads with Strata and reasoning Off

For recognized direct requests in Portuguese or English, the Agent checks the requested paths against each batch of `read_file` calls. It withholds the answer until every distinct file has been read successfully. Approval rules, the workspace sandbox and the iteration limit still apply. Quote paths with spaces. If the target is ambiguous, reply with the exact path or repeat the instruction with the paths listed.

For explicit requests to read files named in a picture, Windows OCR runs locally on the current images. Each line must contain a simple filename at the workspace root ending in `.txt`, `.md`, `.csv` or `.log`. For the ambiguous characters `l` and `1` it checks the shapes of separated glyphs in the image. If these are unclear, both readings exist, the name does not match exactly, or OCR is unavailable, it asks for typed paths. A transcription-only request can use OCR without checking any files. When an image and a file are requested together, the model gets a reminder to keep visual digits together unless another format is requested. A separate visual request without tools can supply digits and a color for a user-specified name such as `digits_color.txt`. OCR and visual recognition can misread characters. Type paths directly for sensitive data.

## Prompt construction

The prompt uses a short fixed identity, concise runtime rules, one-line skill summaries, minimal tool schemas, and a sliding history window with truncation. Model profiles set the prompt token limit, history message limit, tool count limit, and default temperature.

## Skills and capabilities

Place a skill in `skills/<name>/SKILL.md` or `.mlx-pilot/skills/<name>/SKILL.md` in the workspace. Use `metadata.mlx_pilot` for agent-specific metadata in the front matter.

Each skill can declare `fs_read`, `fs_write`, `network`, `exec`, and `secrets_access`. The runtime hashes `SKILL.md` with SHA-256 when loading it. Per-skill pins are optional through `skill_sha256_pins`. The runtime records the known hash locally. An unpinned change triggers a warning, and a pin mismatch blocks the skill.

## Security

### PolicyEngine

Before a tool runs, the policy engine checks tool-name allow and deny globs, sensitive commands and paths, domain-based outbound rules, direct IP blocking, owner-only mode, and air-gapped mode.

### CapabilityAuthority

With `agent.security.require_capabilities = true`, sensitive tools require an explicit manifest inspired by Tauri v2 capabilities. The current types are `fs:read`, `fs:write`, and `process:spawn`. Their scopes use `scopes.fs.allow/deny` and `scopes.process.allow/deny`.

The daemon loads manifests from `agent.security.capability_manifest_paths`. Without configured paths, it derives a default manifest from the workspace and enabled tools. `ToolRegistry::dispatch` checks the manifest before running the tool. The current binding covers the agent context.

### ApprovalService

- `auto` approves automatically.
- `ask` requires user approval.
- `deny` rejects by default.

### AuditLog

Each structured JSONL event records the tool name, parameters hash or summary, duration, policy decision, and summarized error.

### Secrets Vault

API keys are encrypted at rest with a dedicated local key. When the vault is enabled, configuration stores only the `api_key_ref` reference. Logs must keep plaintext secrets out of the audit trail.

### Execution queue and local rollback

- `exec` invokes a process directly without shell pipes, redirects, or chaining.
- Calls enter a local queue at `low`, `normal`, or `high` priority.
- Queue limits apply per domain (`inference`, `tools`, `memory`, `system`) and in total.
- `write_file` and `edit_file` save local checkpoints under `.mlx-pilot/checkpoints/`.
- Use `checkpoints_list` and `checkpoint_restore` to inspect or restore checkpoints.
- Each checkpoint records the `session_id`, relative path, resulting hash, and `git HEAD` where available.

## Inference providers

Local providers include MLX, llama.cpp, Strata, and Ollama. Remote providers include OpenAI-compatible endpoints such as OpenRouter, Groq, and custom endpoints, plus Anthropic and DeepSeek. Providers support a custom `base_url`, custom headers, and optional primary-to-fallback routing.

The standalone TypeScript adapter in `providers/unified_adapter/` normalizes chat inputs, responses, tool calls, and routing for Anthropic Messages, OpenAI Chat Completions, Ollama, MLX, and llama.cpp. It includes tests and an end-to-end example for frontend and local JavaScript bridge integration. The daemon uses its Rust provider path by default.

## Desktop integration

The Agent tab contains provider and model selection, credentials and endpoint settings, execution mode, skill and tool toggles, security controls, and chat. Settings are stored locally and applied by the backend on each run.

## Observability and operations

- Audit log via `GET /agent/audit`
- Skill metadata via `GET /agent/skills`
- Effective tool policies via `GET /agent/tools`
- Agent configuration via `GET/POST /agent/config`

## Sessions

`SessionStore` writes sessions and structured events to local SQLite at `settings/agent/state.sqlite` and imports legacy JSONL when needed. The UI manages sessions through `GET/POST/PATCH/DELETE /agent/sessions`. Messages, tool calls, tool results, and relevant snapshots from `/agent/run` can be appended to the supplied `session_id`. Use `GET /agent/sessions/:id/export` to inspect a full trace in normalized JSON.

## Agent modes

Set `agent.runtime_variant` in the configuration or pass `runtime_variant` for one request.

- `classic` runs the reactive `AgentLoop`.
- `internal` loads local memory before the turn. The agent can look up records with `memory_search` and `memory_get`, save a record with `memory_write`, or use `session_search` to find prior sessions. With `delegate_session` it waits for a child session to return its result.
- [`ooda`](ooda-runtime.md) plans and tracks the steps of a longer task.

With a provider and model already configured, send this JSON to `POST /agent/run` or `POST /agent/stream`.

```json
{
  "message": "Summarize our last session using session_search.",
  "runtime_variant": "internal",
  "session_search_enabled": true,
  "persist_tool_events": true,
  "memory_profile": "balanced",
  "memory_snapshot_mode": "session",
  "toolset_id": "safe_readonly"
}
```

Under `agent`, `memory_profile` controls how many records the runtime retrieves (`minimal`, `balanced`, `full`). Set `memory_snapshot_mode` to `session` to save context snapshots or `off` to skip them. `session_search_enabled` controls recall from earlier sessions. `persist_tool_events` saves structured `tool_call` and `tool_result` events.

- `GET /agent/toolsets` lists `general`, `messaging`, `full`, and `safe_readonly`. A request can override `agent.default_toolset_id` with `toolset_id`. Tool policies and approvals still apply.
- `GET /agent/provider-profiles` lists `agent.provider_profiles`. Pass `provider_profile_id` to override `agent.provider_profile_id` for one request.
- With a local gateway (`agent.gateway_mode`), `gateway_context` can include `source_channel`, `thread_id`, `sender_id`, and `correlation_id`.

## Preview limitations

- Tool and policy coverage is still evolving for production use.
- A unified local-model registry with rich GGUF, MLX, and Ollama metadata remains future work.
- The execution queue is connected to the `system` domain. Other scheduler domains are defined but are not wired to every runtime flow.
