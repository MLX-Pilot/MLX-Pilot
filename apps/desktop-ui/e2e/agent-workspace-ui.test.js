import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { TextDecoder, TextEncoder } from "node:util";
import { JSDOM, VirtualConsole } from "jsdom";

const indexHtml = await readFile(new URL("../ui/index.html", import.meta.url), "utf8");
const appJs = await readFile(new URL("../ui/app.js", import.meta.url), "utf8");
const imageInspectorJs = await readFile(new URL("../ui/image-inspector.js", import.meta.url), "utf8");
const filenameReviewJs = await readFile(new URL("../ui/filename-review.js", import.meta.url), "utf8");
const stylesCss = await readFile(new URL("../ui/styles.css", import.meta.url), "utf8");
const localeCatalogJs = await readFile(new URL("../ui/locale-catalog.js", import.meta.url), "utf8");
const localeJs = await readFile(new URL("../ui/locale.js", import.meta.url), "utf8");
const healthOk = { status: "ok", provider: "auto", provider_ready: true, degraded: false };

function jsonResponse(data, status = 200) {
  return {
    ok: status >= 200 && status < 300,
    status,
    async text() {
      return data == null ? "" : JSON.stringify(data);
    },
    async json() {
      return data;
    },
  };
}

function streamingResponse(lines, status = 200) {
  const encoder = new TextEncoder();
  const chunks = lines.map((line) => encoder.encode(`${line}\n`));
  let index = 0;
  return {
    ok: status >= 200 && status < 300,
    status,
    body: {
      getReader() {
        return {
          async read() {
            if (index >= chunks.length) return { done: true, value: undefined };
            return { done: false, value: chunks[index++] };
          },
        };
      },
    },
    async text() {
      return lines.join("\n");
    },
    async json() {
      return JSON.parse(lines[lines.length - 1] || "{}");
    },
  };
}

async function flush(count = 4) {
  for (let index = 0; index < count; index += 1) {
    await new Promise((resolve) => setImmediate(resolve));
  }
}

function createFixture({
  daemonUrl = "http://127.0.0.1:11436",
  modelsResponse,
  cachedModels,
  cachedCurrentModel,
  agentConfigResponse,
  beforeAgentConfigSave,
  environmentResponseHidden,
  environmentResponseRevealed,
  catalogModelsResponse,
  mcpServersResponse,
  initialDownloads,
  startupResponse,
  defaultAgentConfig = false,
  strataHandler,
  beforeChatStream,
  truncateChatStream = false,
  chatStreamMetrics = [],
  agentStreamMetrics = { total_tokens: 128, latency_ms: 900 },
  agentStreamHandler,
  agentApprovalHandler,
  unavailableHealthChecks = 0,
  healthResponse = () => jsonResponse(healthOk),
  language,
  logConnection = () => null,
  useRealTimers = false,
} = {}) {
  let sessions = [
    { id: "sess-1", name: "Operacao", message_count: 3 },
    { id: "sess-2", name: "Channels", message_count: 1 },
  ];
  let nextSession = 3;
  const transcripts = new Map();
  const fetchCalls = [];
  const uploads = new Map();
  const nativeWarnings = [];
  const virtualConsole = new VirtualConsole().on("warn", (...args) => nativeWarnings.push(args));
  const hiddenEnvironment = environmentResponseHidden ?? { variables: [] };
  const revealedEnvironment = environmentResponseRevealed ?? hiddenEnvironment;
  let downloads = Array.isArray(initialDownloads) ? [...initialDownloads] : [];

  const dom = new JSDOM(indexHtml, {
    url: "http://localhost/",
    runScripts: "outside-only",
    pretendToBeVisual: true,
    virtualConsole,
  });

  const { window } = dom;
  const { document } = window;
  const nativeCalls = [];

  window.TextEncoder = TextEncoder;
  window.TextDecoder = TextDecoder;

  window.__MLX_PILOT_DAEMON_URL__ = daemonUrl;
  window.localStorage.setItem("mlxPilotDaemonUrl", "http://127.0.0.1:11435");
  if (cachedModels) {
    window.localStorage.setItem("mlxPilotModelCache", JSON.stringify(cachedModels));
  }
  if (cachedCurrentModel) {
    window.localStorage.setItem("mlxPilotCurrentModel", cachedCurrentModel);
  }

  Object.defineProperty(window.HTMLCanvasElement.prototype, "getContext", {
    configurable: true,
    value() {
      return {
        beginPath() {},
        moveTo() {},
        lineTo() {},
        stroke() {},
        arc() {},
        fill() {},
        clearRect() {},
      };
    },
  });

  window.requestAnimationFrame = () => 1;
  window.cancelAnimationFrame = () => {};
  if (useRealTimers) {
    window.setTimeout = globalThis.setTimeout;
    window.clearTimeout = globalThis.clearTimeout;
  } else {
    window.setTimeout = (callback) => {
      callback();
      return 1;
    };
    window.clearTimeout = () => {};
  }
  window.alert = () => {};
  window.confirm = () => true;
  window.prompt = () => "slack";
  window.open = () => {};
  window.__TAURI__ = {
    core: {
      invoke(command, args = {}) {
        nativeCalls.push({ command, args });
        if (command === "desktop_runtime_info") {
          return {
            daemon_url: "http://127.0.0.1:11436",
            embedded_daemon_enabled: true,
            log_path: "C:/Users/kaike/AppData/Local/MLX Pilot/logs/desktop.log",
            pid: 4242,
          };
        }
        if (command === "desktop_log_snapshot") {
          return {
            path: "C:/Users/kaike/AppData/Local/MLX Pilot/logs/desktop.log",
            entries: [
              "1778200000000 [INFO] desktop shell starting",
              "1778200001000 [INFO] embedded daemon binding to http://127.0.0.1:11436",
            ],
          };
        }
        if (command === "desktop_webview_daemon_connected") return logConnection();
        if (command === "desktop_log_append" || command === "desktop_log_clear") {
          return null;
        }
        throw new Error(`Unhandled native command: ${command}`);
      },
    },
  };

  Object.defineProperty(window.navigator, "clipboard", {
    configurable: true,
    value: {
      async writeText() {},
    },
  });

  window.fetch = async (url, options = {}) => {
    const requestUrl = new URL(url, "http://localhost/");
    const path = `${requestUrl.pathname}${requestUrl.search}`;
    const method = options.method || "GET";
    const body = options.body instanceof window.FormData ? options.body : options.body ? JSON.parse(options.body) : null;

    fetchCalls.push({ method, path, body, url: requestUrl.toString() });

    if (requestUrl.pathname === '/api/uploads' && method === 'POST') {
      assert.ok(body.get('scope'));
      assert.equal(new Headers(options.headers).get('Content-Type'), null);
      const blob = body.get('file');
      const meta = { id: 'upload-' + (uploads.size + 1), name: blob.name, mime: blob.type, size: blob.size };
      uploads.set(meta.id, { meta, blob, scope: body.get('scope') });
      return jsonResponse(meta);
    }
    const upload = /^\/api\/uploads\/([^/]+)(\/raw)?$/.exec(requestUrl.pathname);
    if (upload) {
      const record = uploads.get(upload[1]);
      if (!record || requestUrl.searchParams.get('scope') !== record.scope) return jsonResponse({}, 404);
      return upload[2] ? { ok: true, blob: async () => record.blob } : jsonResponse(record.meta);
    }

    if (strataHandler && (/^\/runtime\/strata(?:\/|$)/.test(path) || requestUrl.pathname === '/models/backend')) {
      return strataHandler({ method, requestUrl, body });
    }

    if (path === "/health") {
      if (unavailableHealthChecks-- > 0) throw new Error("The embedded daemon is starting");
      return { url: requestUrl.href, ...healthResponse(options) };
    }

    if (path === "/runtime/startup" || path === "/runtime/startup/retry" || path === "/runtime/startup/cancel") {
      return jsonResponse(startupResponse ?? {
        phase: "ready",
        step: "ready",
        message: "Pronto",
        progress_percent: null,
        bytes_downloaded: 0,
        bytes_total: null,
        bytes_per_second: null,
        can_cancel: false,
        app_ready: true,
        degraded: false,
        operation_id: "startup-test",
        providers: [
          { provider: "ollama", phase: "ready", ready: true, applicable: true, message: "Ollama pronto" },
          { provider: "llamacpp", phase: "ready", ready: true, applicable: true, message: "llama.cpp pronto" },
          { provider: "mlx", phase: "unsupported", ready: false, applicable: false, message: "Nao aplicavel" },
        ],
        error: null,
      });
    }

    if (path === "/config") {
      return jsonResponse({
        models_dir: "G:/models",
        default_agent_config: defaultAgentConfig,
      });
    }

    if (path === "/models") {
      return jsonResponse(modelsResponse ?? [
        {
          id: "ollama::qwen3.5:9b",
          name: "qwen3.5:9b [Ollama]",
          provider: "ollama",
          is_available: true,
          agent_tool_mode: "tool_ready",
          agent_recommended: true,
        },
        {
          id: "ollama::deepseek-r1:8b",
          name: "deepseek-r1:8b [Ollama]",
          provider: "ollama",
          is_available: true,
          agent_tool_mode: "chat_only",
        },
        {
          id: "mlx-community/Qwen3-4B-4bit",
          name: "Qwen3 4B [MLX]",
          provider: "mlx",
          is_available: true,
          agent_tool_mode: "chat_only",
        },
      ]);
    }

    if (requestUrl.pathname === "/catalog/models") {
      return jsonResponse(catalogModelsResponse ?? []);
    }

    if (path === "/catalog/downloads" && method === "GET") {
      return jsonResponse(downloads);
    }

    if (path === "/catalog/downloads" && method === "POST") {
      const job = {
        id: "dl-test-1",
        source: body?.source || "huggingface",
        model_id: body?.model_id || "unknown/model",
        destination: "G:/models/test",
        status: "running",
        progress_percent: 37,
        bytes_downloaded: 370,
        bytes_total: 1000,
        total_files: 2,
        completed_files: 0,
        current_file: "model.gguf",
        can_cancel: true,
      };
      downloads = [job, ...downloads.filter((entry) => entry.id !== job.id)];
      return jsonResponse(job);
    }

    if (/^\/catalog\/downloads\/[^/]+\/cancel$/.test(path) && method === "POST") {
      const jobId = path.split("/")[3];
      const current = downloads.find((entry) => entry.id === jobId);
      const cancelled = {
        ...current,
        status: "cancelled",
        can_cancel: false,
        error: "cancelado pelo usuario",
      };
      downloads = downloads.map((entry) => entry.id === jobId ? cancelled : entry);
      return jsonResponse(cancelled);
    }

    if (path === "/agent/config" && method === "GET") {
      return jsonResponse(agentConfigResponse ?? {
        provider: "ollama",
        model_id: "qwen3.5:9b",
        execution_mode: "full",
        approval_mode: "ask",
        provider_profiles: [
          {
            id: "ollama-local",
            provider: "ollama",
            model_id: "qwen3.5:9b",
            base_url: "",
            api_key_ref: null,
            custom_headers: {},
            runtime_variant: "classic",
          },
        ],
      });
    }

    if (path === "/agent/config" && method === "POST") {
      await beforeAgentConfigSave?.(body);
      agentConfigResponse = body;
      return jsonResponse(body);
    }

    if (path === "/agent/sessions" && method === "GET") {
      return jsonResponse(sessions);
    }

    if (path.startsWith("/agent/sessions/") && method === "GET") {
      const id = path.split("/").at(-1);
      if (transcripts.has(id)) return jsonResponse(transcripts.get(id));
      if (path.endsWith("/sess-2")) return jsonResponse([
        { role: "user", content: "Qual é o próximo passo?" },
        { role: "assistant", content: "Revise **a conversa**." },
      ]);
      return jsonResponse([]);
    }

    if (path === "/agent/sessions" && method === "POST") {
      const created = {
        id: `sess-${nextSession}`,
        origin_kind: body?.origin_kind,
        name: body?.name || `Sessao ${nextSession}`,
        message_count: 0,
      };
      nextSession += 1;
      sessions = [created, ...sessions];
      return jsonResponse(created);
    }

    if (/^\/agent\/sessions\/[^/]+$/.test(path) && ["PATCH", "DELETE"].includes(method)) {
      const id = path.split("/").at(-1);
      if (method === "PATCH") sessions.find(s => s.id === id).name = body.name;
      else sessions = sessions.filter(s => s.id !== id);
      return jsonResponse({ success: true });
    }

    if (path.startsWith("/agent/sessions/") && path.endsWith("/messages") && method === "POST") {
      const id = path.split("/")[3];
      const rows = transcripts.get(id) || [];
      rows.push({ role: body.role, content: body.content, metadata_json: { chat_metrics: body.metrics, chat_interrupted: body.interrupted } });
      transcripts.set(id, rows);
      sessions.find(session => session.id === id).message_count = rows.length;
      return jsonResponse({ ok: true });
    }

    if (path === "/agent/plugins") {
      return jsonResponse([
        { id: "memory", enabled: true, description: "Persistencia local" },
        { id: "auth", enabled: false, description: "Broker de identidade" },
      ]);
    }

    if (path === "/agent/plugins/enable" || path === "/agent/plugins/disable") {
      return jsonResponse({});
    }

    if (path === "/agent/skills/check") {
      return jsonResponse({
        skills: [
          { name: "planner", active: true },
          { name: "channels", enabled: true },
          { name: "browser", active: false },
        ],
      });
    }

    if (path === "/agent/skills/enable" || path === "/agent/skills/disable") {
      return jsonResponse({});
    }

    if (path === "/agent/tools") {
      return jsonResponse([
        { name: "read_file", enabled: true },
        { name: "list_dir", enabled: true },
        { name: "glob", enabled: true },
        { name: "grep", enabled: true },
        { name: "exec", enabled: false },
      ]);
    }

    if (path === "/agent/channels") {
      return jsonResponse([
        { channel_id: "whatsapp", accounts: [{ account_id: "ops", status: "connected" }] },
        { channel_id: "slack", accounts: [] },
      ]);
    }

    if (path === "/agent/channels/upsert" || path === "/agent/channels/remove") {
      return jsonResponse({});
    }

    if (path === "/agent/audit?limit=30") {
      return jsonResponse({
        entries: [
          {
            event_type: "tool_call",
            tool_name: "read_file",
            summary: "Resumo de auditoria",
            timestamp: "2026-04-15T12:00:00Z",
          },
        ],
      });
    }

    if (path === "/environment?reveal=false") {
      return jsonResponse(hiddenEnvironment);
    }

    if (path === "/environment?reveal=true") {
      return jsonResponse(revealedEnvironment);
    }

    if (path === "/environment" && method === "POST") {
      return jsonResponse(hiddenEnvironment);
    }

    if (path === "/flows/node-types") {
      return jsonResponse({
        tools: ["read_file", "exec"],
        mcp_servers: mcpServersResponse ?? [
          {
            name: "arquivos",
            command: "npx",
            args: ["-y", "@modelcontextprotocol/server-filesystem"],
            enabled: true,
            tools: [
              { name: "read_text_file", description: "Le um arquivo", input_schema: {} },
              { name: "write_file", description: "Escreve um arquivo", input_schema: {} },
            ],
          },
          { name: "desligado", command: "node", args: [], enabled: false, tools: [] },
        ],
        nodes: [
          {
            kind: "trigger.manual",
            label: "Gatilho manual",
            group: "Gatilhos",
            description: "Inicia o fluxo sob demanda.",
            color: "#f2b84b",
            glyph: "GO",
            inputs: [],
            outputs: ["main"],
            defaults: { sample: "" },
            fields: [{ key: "sample", label: "Payload de teste", kind: "json" }],
          },
          {
            kind: "data.set",
            label: "Editar campos",
            group: "Dados",
            description: "Define campos em cada item.",
            color: "#2ec4b6",
            glyph: "SET",
            inputs: ["main"],
            outputs: ["main"],
            defaults: { assignments: [], keep_only_set: false },
            fields: [
              { key: "assignments", label: "Campos", kind: "json", required: true },
              { key: "keep_only_set", label: "Descartar os outros campos", kind: "boolean" },
            ],
          },
          {
            kind: "flow.if",
            label: "Condicional",
            group: "Fluxo",
            description: "Divide os itens em duas saidas.",
            color: "#b38cff",
            glyph: "IF",
            inputs: ["main"],
            outputs: ["true", "false"],
            defaults: { condition: "{{ $json.ok }}" },
            fields: [{ key: "condition", label: "Condicao", kind: "expression", required: true }],
          },
          {
            kind: "debug.log",
            label: "Log",
            group: "Dados",
            description: "Registra uma mensagem e repassa os itens.",
            color: "#8d99ae",
            glyph: "LOG",
            inputs: ["main"],
            outputs: ["main"],
            defaults: { message: "{{ $json }}" },
            fields: [{ key: "message", label: "Mensagem", kind: "expression" }],
          },
          {
            kind: "agent.run",
            label: "Agente MLX Pilot",
            group: "MLX Pilot",
            description: "Envia um prompt ao agente local.",
            color: "#00d4ff",
            glyph: "AI",
            inputs: ["main"],
            outputs: ["main"],
            defaults: {
              message: "Resuma: {{ $json.texto }}",
              system_prompt: "",
              provider: "",
              model_id: "",
              provider_profile_id: "",
              base_url: "",
              temperature: null,
              max_iterations: 1,
              tools: [],
              output_key: "response",
              parse_json: false,
              keep_input: true,
            },
            fields: [
              { key: "provider", label: "Provedor", kind: "select", options_source: "agent_providers" },
              { key: "model_id", label: "Modelo", kind: "select", options_source: "agent_models" },
              { key: "message", label: "Mensagem", kind: "textarea", required: true },
              { key: "tools", label: "Ferramentas liberadas", kind: "json" },
              { key: "max_iterations", label: "Iteracoes maximas", kind: "number" },
              { key: "output_key", label: "Campo de saida", kind: "text", advanced: true },
              { key: "base_url", label: "Base URL", kind: "text", advanced: true },
            ],
          },
          {
            kind: "mcp.call",
            label: "Servidor MCP",
            group: "MLX Pilot",
            description: "Executa uma ferramenta de um servidor MCP.",
            color: "#c77dff",
            glyph: "MCP",
            inputs: ["main"],
            outputs: ["main"],
            defaults: { server: "", tool: "", arguments: {}, output_key: "mcp_output", keep_input: true },
            fields: [
              { key: "server", label: "Servidor", kind: "select", options_source: "mcp_servers", required: true },
              { key: "tool", label: "Ferramenta", kind: "select", options_source: "mcp_tools", required: true },
              { key: "arguments", label: "Argumentos", kind: "json" },
              { key: "output_key", label: "Campo de saida", kind: "text", advanced: true },
              { key: "keep_input", label: "Manter os campos de entrada", kind: "boolean", advanced: true },
            ],
          },
          {
            kind: "tool.call",
            label: "Ferramenta MLX Pilot",
            group: "MLX Pilot",
            description: "Roda uma ferramenta do agente.",
            color: "#7bdff2",
            glyph: "TL",
            inputs: ["main"],
            outputs: ["main"],
            defaults: { tool: "read_file", params: {}, read_only: true, workspace_root: "" },
            fields: [
              { key: "tool", label: "Ferramenta", kind: "select", options_source: "flow_tools", required: true },
              { key: "params", label: "Parametros", kind: "json" },
              { key: "workspace_root", label: "Raiz do workspace", kind: "text", advanced: true },
            ],
          },
        ],
      });
    }

    if (path === "/flows" && method === "GET") {
      return jsonResponse({
        flows: [
          {
            id: "flow-1",
            name: "Fluxo salvo",
            active: false,
            node_count: 2,
            edge_count: 1,
            trigger_kinds: ["trigger.manual"],
          },
        ],
      });
    }

    if (path === "/flows" && method === "POST") {
      return jsonResponse({
        flow: { ...body, id: body?.id || "flow-1" },
        validation: { valid: true, issues: [] },
      });
    }

    if (path === "/flows/flow-1" && method === "GET") {
      return jsonResponse({
        schema: "mlxflow.v1",
        id: "flow-1",
        name: "Fluxo salvo",
        active: false,
        nodes: [
          { id: "manual-1", name: "Gatilho manual", kind: "trigger.manual", parameters: {}, position: { x: 280, y: 240 } },
        ],
        edges: [],
        settings: { timeout_secs: 300, max_parallel: 8, save_runs: true },
      });
    }

    if (path.startsWith("/flows/flow-1/runs")) {
      return jsonResponse({ runs: [] });
    }

    if (path === "/flows/mcp/servers" && method === "POST") {
      return jsonResponse({ servers: [body] });
    }

    if (/^\/flows\/mcp\/servers\/[^/]+\/probe$/.test(path)) {
      return jsonResponse({
        name: "arquivos",
        command: "npx",
        args: [],
        enabled: true,
        reachable: true,
        tools: [
          { name: "read_text_file", description: "Le um arquivo", input_schema: {} },
          { name: "write_file", description: "Escreve um arquivo", input_schema: {} },
        ],
      });
    }

    if (path === "/flows/flow-1/run" && method === "POST") {
      return jsonResponse({
        id: "run-1",
        flow_id: "flow-1",
        flow_name: "Fluxo salvo",
        status: "success",
        trigger: "manual",
        started_at: new Date().toISOString(),
        duration_ms: 12,
        output: [{ ok: true }],
        nodes: [
          {
            node_id: "manual-1",
            node_name: "Gatilho manual",
            kind: "trigger.manual",
            status: "success",
            duration_ms: 3,
            attempts: 1,
            input_count: 1,
            output_count: 1,
            output: {},
            logs: [],
          },
        ],
      });
    }

    if (path === "/web/brave/search" && method === "POST") {
      return jsonResponse({
        query: body?.query || "",
        key_source: "env_file",
        results: [
          {
            title: "MLX Pilot release notes",
            url: "https://example.test/mlx-pilot",
            description: "Resultado atual usado para validar contexto de busca web.",
          },
        ],
      });
    }

    if (path === "/chat/stream" && method === "POST") {
      const index = fetchCalls.filter(call => call.path === path).length - 1;
      await beforeChatStream?.(body);
      return streamingResponse([
        JSON.stringify({ event: "status", status: "thinking" }),
        JSON.stringify({ event: "thinking_delta", delta: "Mapeando estado inicial..." }),
        JSON.stringify({ event: "answer_delta", delta: "<think>Consolidando contexto interno.</think>\n## Diagnostico\n- Runtime conectado\n- Cache aquecido\n\n```js\nconsole.log('ok');\n```\n\n[Leitura](https://example.org/busca?q=\"livros\"&edicao=2) · [Anexo](file:///material) · <nota>" }),
        JSON.stringify({ event: "metrics", ...chatStreamMetrics[index] }),
        ...(truncateChatStream ? [] : [JSON.stringify({ event: "done", status: "completed", total_tokens: 64, latency_ms: 320 })]),
      ]);
    }

    if (path === "/chat" && method === "POST") {
      return jsonResponse({
        message: {
          content: "<think>Consolidando contexto interno.</think>\n## Diagnostico\n- Runtime conectado",
        },
        usage: {
          prompt_tokens: 30,
          completion_tokens: 10,
          total_tokens: 40,
        },
        latency_ms: 320,
      });
    }

    if (path === "/agent/stream" && method === "POST") {
      if (agentStreamHandler) return agentStreamHandler(body, options);
      return streamingResponse([
        JSON.stringify({ event: "status", status: "thinking", session_id: body?.session_id || "sess-1" }),
        JSON.stringify({ event: "thinking_delta", delta: "Planejando...", session_id: body?.session_id || "sess-1" }),
        JSON.stringify({ event: "tool_call_started", tool: "read_file", session_id: body?.session_id || "sess-1" }),
        JSON.stringify({ event: "tool_call_completed", tool: "read_file", message: "ok", session_id: body?.session_id || "sess-1" }),
        JSON.stringify({ event: "answer_delta", delta: "<think>Validando politica final.</think>\n## Resposta do agent\n- Ajuste aplicado", session_id: body?.session_id || "sess-1" }),
        JSON.stringify({ event: "done", status: "completed", session_id: body?.session_id || "sess-1", ...agentStreamMetrics }),
      ]);
    }

    if (path === "/agent/approve" && method === "POST" && agentApprovalHandler) {
      return agentApprovalHandler(body);
    }
    if (path === "/agent/run" && method === "POST") {
      return jsonResponse({
        session_id: body?.session_id || "sess-1",
        final_response: "<think>Validando politica final.</think>\n## Resposta do agent\n- Ajuste aplicado",
        total_tokens: 128,
        latency_ms: 900,
      });
    }

    throw new Error(`Unhandled request: ${method} ${path}`);
  };

  if (language) {
    window.localStorage.setItem("mlxPilotLanguage", language);
    window.eval(localeCatalogJs);
    window.eval(localeJs);
  }
  window.eval(imageInspectorJs);
  window.eval(filenameReviewJs);
  window.eval(appJs);

  return {
    window,
    document,
    fetchCalls,
    nativeCalls,
    nativeWarnings,
    cleanup() {
      dom.window.close();
    },
  };
}

test("chat session actions rename, confirm deletion and keep agent history separate", async t => {
  const fixture = createFixture();
  t.after(fixture.cleanup);
  const { document, window } = fixture;
  await flush();
  document.getElementById("chat-input").value = "Hello";
  document.getElementById("send-btn").click();
  await flush(12);
  assert.equal(document.querySelectorAll("#chat-history .history-item").length, 3);
  assert.equal(document.querySelectorAll("#agent-session-list .agent-session-item").length, 2);
  window.prompt = () => "Meeting notes";
  document.querySelector('#chat-history [data-session-action="rename"]').click();
  await flush();
  assert.match(document.querySelector("#chat-history .history-item").textContent, /Meeting notes/);
  window.confirm = () => false;
  document.querySelector('#chat-history [data-session-action="delete"]').click();
  await flush();
  assert.equal(document.querySelectorAll("#chat-history .history-item").length, 3);
  window.confirm = () => true;
  document.querySelector('#chat-history [data-session-action="delete"]').click();
  await flush();
  assert.equal(document.querySelectorAll("#chat-history .history-item").length, 2);
});

function webviewConnectionEndpoints(fixture) {
  return fixture.nativeCalls
    .filter(({ command }) => command === "desktop_webview_daemon_connected")
    .map(({ args }) => args.endpoint);
}

for (const [language, message] of [["en-US", "Connected to"], ["pt-BR", "Conectado em"]]) {
  test(`desktop reports connectivity in ${language} and preserves the translated message`, async (t) => {
    const fixture = createFixture({ language });
    t.after(() => fixture.cleanup());
    await flush(10);
    const endpoint = "http://127.0.0.1:11436";
    assert.deepEqual(webviewConnectionEndpoints(fixture), [endpoint]);
    assert.ok(fixture.nativeCalls.some(({ command, args }) =>
      command === "desktop_log_append" && args.message === `daemon: ${message} ${endpoint}`
    ));
  });
}

for (const [status, phase, badge] of [
  ["starting", "downloading", "Starting"],
  ["degraded", "degraded", "Degraded"],
  ["failed", "failed", "No runtime"],
]) {
  test(`desktop reports connectivity while runtime health is ${status}`, async (t) => {
    const degraded = status === "degraded";
    const fixture = createFixture({
      healthResponse: () => jsonResponse({ status, provider: "ollama", provider_ready: false, degraded }),
      startupResponse: {
        phase, app_ready: true, degraded,
        providers: [{ provider: "ollama", phase, ready: false }],
      },
    });
    t.after(() => fixture.cleanup());
    await flush(10);
    assert.deepEqual(webviewConnectionEndpoints(fixture), ["http://127.0.0.1:11436"]);
    assert.equal(fixture.document.getElementById("agent-daemon-status")?.textContent, badge);
  });
}

test("desktop reports the fallback endpoint that actually responded", async (t) => {
  const fixture = createFixture({ unavailableHealthChecks: 6 });
  t.after(() => fixture.cleanup());
  await flush(10);
  assert.deepEqual(webviewConnectionEndpoints(fixture), ["http://127.0.0.1:11435"]);
  assert.equal(fixture.fetchCalls.find(({ path }) => path === "/runtime/startup")?.url,
    "http://127.0.0.1:11435/runtime/startup");
});

for (const [name, options] of [
  ["unreachable daemon", { unavailableHealthChecks: Infinity }],
  ["HTTP 503 with a health-shaped body", { healthResponse: () => jsonResponse(healthOk, 503) }],
  ["HTTP 204", { healthResponse: () => jsonResponse(null, 204) }],
  ["malformed JSON", { healthResponse: () => ({ ...jsonResponse(healthOk), text: async () => "{" }) }],
  ["unrelated JSON", { healthResponse: () => jsonResponse({ ok: true }) }],
  ["invalid readiness fields", { healthResponse: () => jsonResponse({ ...healthOk, provider_ready: "true" }) }],
  ["unknown health status", { healthResponse: () => jsonResponse({ ...healthOk, status: "unknown" }) }],
  ["a redirected response", { healthResponse: () => ({ ...jsonResponse(healthOk), redirected: true }) }],
  ["a response from another port", {
    healthResponse: () => ({ ...jsonResponse(healthOk), url: "http://127.0.0.1:11437/health" }),
  }],
  ["a response from the wrong path", {
    healthResponse: () => ({ ...jsonResponse(healthOk), url: "http://127.0.0.1:11436/health/extra" }),
  }],
]) {
  test(`desktop emits no connection event for ${name}`, async (t) => {
    const fixture = createFixture(options);
    t.after(() => fixture.cleanup());
    await flush(10);
    assert.deepEqual(webviewConnectionEndpoints(fixture), []);
    assert.ok(fixture.fetchCalls.some(({ path }) => path === "/health"));
    assert.ok(!fixture.fetchCalls.some(({ path }) => path === "/runtime/startup"));
  });
}

test("offline startup replaces the loading state and retry restores sessions", async (t) => {
  let online = false;
  const fixture = createFixture({ healthResponse: () => jsonResponse(healthOk, online ? 200 : 503) });
  t.after(() => fixture.cleanup());
  const { document } = fixture;
  await flush(10);
  assert.match(document.getElementById("chat-history").textContent, /offline/);
  const retry = document.getElementById("runtime-retry");
  assert.equal(retry.hidden, false);
  online = true;
  retry.click();
  await flush(10);
  assert.equal(document.getElementById("runtime-notice").hidden, true);
  assert.equal(document.querySelectorAll("#chat-history button.history-item").length, 2);
  assert.equal(document.querySelectorAll("#chat-history button.session-action").length, 4);
});

test("desktop health requests bypass caches and reject redirects", async (t) => {
  let healthRequest;
  const fixture = createFixture({ healthResponse: (options) => {
    healthRequest = options;
    return jsonResponse(healthOk);
  } });
  t.after(() => fixture.cleanup());
  await flush(10);
  assert.equal(healthRequest.cache, "no-store");
  assert.equal(healthRequest.redirect, "error");
  assert.deepEqual(webviewConnectionEndpoints(fixture), ["http://127.0.0.1:11436"]);
});

test("desktop keeps loading and reports a rejected native log write", async (t) => {
  const failure = new Error("native log unavailable");
  const fixture = createFixture({ logConnection: () => Promise.reject(failure) });
  t.after(() => fixture.cleanup());
  await flush(10);
  assert.deepEqual(webviewConnectionEndpoints(fixture), ["http://127.0.0.1:11436"]);
  assert.ok(fixture.nativeWarnings.some(([, error]) => error === failure));
  assert.equal(fixture.document.getElementById("agent-session-count")?.textContent, "2");
});

test("desktop startup retries its own daemon before falling back to another port", async () => {
  const fixture = createFixture({ unavailableHealthChecks: 2 });
  try {
    await flush(10);
    const startup = fixture.fetchCalls.findIndex(entry => entry.path === "/runtime/startup");
    assert.ok(startup >= 0);
    const probes = fixture.fetchCalls.slice(0, startup).filter(entry => entry.path === "/health");
    assert.equal(probes.length, 3);
    assert.deepEqual(webviewConnectionEndpoints(fixture), ["http://127.0.0.1:11436"]);
    assert.ok(probes.every(entry => entry.url === "http://127.0.0.1:11436/health"));
    assert.equal(fixture.document.getElementById("agent-session-count")?.textContent, "2");
  } finally {
    fixture.cleanup();
  }
});

test("agent workspace boots with live summary and toggles config tab", async () => {
  const fixture = createFixture();

  try {
    await flush(10);

    assert.ok(fixture.fetchCalls.some((entry) => entry.url.startsWith("http://127.0.0.1:11436/")));
    assert.equal(fixture.document.getElementById("agent-daemon-status")?.textContent, "Online");
    assert.equal(fixture.document.getElementById("agent-session-count")?.textContent, "2");
    assert.equal(fixture.document.getElementById("agent-plugin-count")?.textContent, "1");
    assert.equal(fixture.document.getElementById("agent-skill-count")?.textContent, "2");
    assert.equal(fixture.document.getElementById("agent-channel-count")?.textContent, "2");
    assert.equal(fixture.document.getElementById("agent-audit-count")?.textContent, "1");

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    fixture.document.querySelector('.agent-view-tab[data-agent-view="config"]')?.click();
    await flush(2);

    assert.ok(fixture.document.getElementById("agent-view-config")?.classList.contains("active"));
    assert.equal(fixture.document.getElementById("agent-view-config")?.style.display, "block");
  } finally {
    fixture.cleanup();
  }
});

test("carregar ou abrir políticas reflete os modos salvos sem gravar configuração", async () => {
  for (const [execution, choice, approval, approvalChoice] of [
    ["locked", "locked", "risk_based", "risk_based"],
    ["read_only", "read-only", "risk-based", "risk_based"],
    ["read-only", "read-only", "ask", "ask"],
    ["readonly", "read-only", "auto", "auto"],
    ["dry_run", "dry-run", "deny", "deny"],
    ["dry-run", "dry-run", "ask", "ask"],
    ["dryrun", "dry-run", "deny", "deny"],
    ["full", "full", "auto", "auto"],
    ["compat-mode", null, "compat-approver", null],
  ]) {
    const fixture = createFixture({ agentConfigResponse: {
      provider: "ollama", model_id: "qwen3.5:9b", execution_mode: execution, approval_mode: approval,
    } });
    try {
      await flush(8);
      const { document } = fixture;
      document.querySelector('.tab[data-panel="agent"]').click();
      document.getElementById("agent-policy-control").click();
      await flush();
      assert.equal(fixture.fetchCalls.filter(x => x.path === "/agent/config" && x.method === "POST").length, 0);
      for (const [name, expected, raw] of [["exec", choice, execution], ["approval", approvalChoice, approval]]) {
        const active = document.querySelector(`input[name="${name}"]:checked`);
        assert.equal(active?.value ?? null, expected);
        assert.equal(document.querySelector(`.radio-card.selected input[name="${name}"]`), active);
        if (!active) assert.ok(document.getElementById(`agent-${name}-unknown`).textContent.includes(raw));
      }
    } finally {
      fixture.cleanup();
    }
  }
});

test("mudanças explícitas de política preservam os demais campos e a ordem dos cliques", async () => {
  let allowFirst;
  const held = new Promise(resolve => { allowFirst = resolve; });
  let saves = 0;
  const fixture = createFixture({
    agentConfigResponse: {
      provider: "ollama", model_id: "qwen3.5:9b", execution_mode: "read_only", approval_mode: "compat-approver",
      temperature: 0.3,
    },
    beforeAgentConfigSave: () => ++saves === 1 ? held : undefined,
  });
  try {
    await flush(8);
    const { document } = fixture;
    const writes = () => fixture.fetchCalls.filter(x => x.path === "/agent/config" && x.method === "POST").map(x => x.body);
    document.querySelector('input[name="approval"][value="risk_based"]').click();
    document.querySelector('input[name="exec"][value="locked"]').click();
    await flush();
    assert.deepEqual(writes().map(x => [x.execution_mode, x.approval_mode]), [["read_only", "risk_based"]]);
    allowFirst();
    await flush(8);
    assert.deepEqual(writes().map(x => [x.execution_mode, x.approval_mode]), [
      ["read_only", "risk_based"], ["locked", "risk_based"],
    ]);
    assert.ok(writes().every(x => x.temperature === 0.3));
    assert.equal(document.getElementById("agent-composer-policy").textContent, "Blocked");
    assert.match(document.getElementById("agent-policy-control").getAttribute("aria-label"), /Risk-based/);
  } finally {
    allowFirst();
    fixture.cleanup();
  }
});

test("salvar um modo preserva uma política desconhecida no outro grupo", async () => {
  const fixture = createFixture({ agentConfigResponse: {
    provider: "ollama", model_id: "qwen3.5:9b", execution_mode: "future-mode", approval_mode: "future-approval",
  } });
  try {
    await flush(8);
    fixture.document.getElementById("agent-save-provider-profiles").click();
    await flush();
    fixture.document.querySelector('input[name="exec"][value="dry-run"]').click();
    await flush();
    const writes = fixture.fetchCalls.filter(x => x.path === "/agent/config" && x.method === "POST");
    assert.deepEqual(writes.map(x => [x.body.execution_mode, x.body.approval_mode]), [
      ["future-mode", "future-approval"], ["dry-run", "future-approval"],
    ]);
  } finally {
    fixture.cleanup();
  }
});

test("histórico do agente reabre a conversa e mantém o foco ao navegar pelo teclado", async () => {
  const fixture = createFixture();
  try {
    await flush(8);
    const { document } = fixture;
    document.querySelector('.tab[data-panel="agent"]').click();
    await flush(3);
    const row = document.querySelector('#agent-session-list button[data-session-id="sess-2"]');
    row.focus();
    row.click();
    await flush(4);
    const transcript = document.getElementById("agent-chat-messages");
    assert.match(transcript.textContent, /Qual é o próximo passo/);
    assert.equal(transcript.querySelector(".assistant-message strong").textContent, "a conversa");
    assert.equal(document.getElementById("agent-current-session").textContent, "Channels");
    assert.equal(document.activeElement.dataset.sessionId, "sess-2");
    const toggle = document.getElementById("agent-history-toggle");
    toggle.click();
    assert.equal(toggle.getAttribute("aria-expanded"), "false");
    assert.ok(document.getElementById("agent-history-rail").hidden);
    const auditFeed = document.getElementById("audit-feed");
    auditFeed.replaceChildren();
    document.getElementById("agent-policy-control").click();
    const config = document.getElementById("agent-tab-config");
    assert.equal(config.getAttribute("aria-selected"), "true");
    config.dispatchEvent(new fixture.window.KeyboardEvent("keydown", {key:"ArrowLeft", bubbles:true}));
    assert.equal(document.activeElement.id, "agent-tab-workspace");
    await flush();
    assert.ok(auditFeed.childElementCount > 0);
  } finally {
    fixture.cleanup();
  }
});

test("agent workspace shortcuts render deterministic diagnostics", async () => {
  const fixture = createFixture();

  try {
    await flush();

    fixture.document.querySelector(".agent-prompt-card")?.click();
    const input = fixture.document.getElementById("agent-command-input");
    assert.match(input?.value || "", /Review the agent's current configuration/i);

    fixture.document.getElementById("agent-send-btn")?.click();
    await flush();

    assert.ok(!fixture.fetchCalls.some((entry) => entry.path === "/agent/stream"));
    assert.ok(fixture.fetchCalls.some((entry) => entry.path === "/agent/config"));
    assert.ok(fixture.fetchCalls.some((entry) => entry.path === "/agent/tools"));
    assert.match(fixture.document.getElementById("agent-chat-messages")?.textContent || "", /Runtime and policies/);
    assert.match(fixture.document.getElementById("agent-chat-messages")?.textContent || "", /Enabled tools/);
    assert.match(fixture.document.getElementById("console-feed")?.textContent || "", /agent-shortcut/);
  } finally {
    fixture.cleanup();
  }
});

test("agent workspace freeform submits runs and creates sessions", async () => {
  const fixture = createFixture({ agentStreamMetrics: { generation_tps: 22.4 } });

  try {
    await flush();

    const input = fixture.document.getElementById("agent-command-input");
    input.value = "Liste os arquivos do workspace.";
    input.dispatchEvent(new fixture.window.Event("input", { bubbles: true }));
    fixture.document.getElementById("agent-send-btn")?.click();
    await flush();

    const runCall = fixture.fetchCalls.find((entry) => entry.path === "/agent/stream");
    assert.ok(runCall);
    assert.equal(runCall.body.model_id, "ollama::qwen3.5:9b");
    assert.ok(!Object.hasOwn(runCall.body, "execution_mode"));
    assert.ok(!Object.hasOwn(runCall.body, "approval_mode"));
    assert.match(fixture.document.getElementById("agent-chat-messages")?.textContent || "", /Resposta do agent/);
    assert.match(fixture.document.getElementById("agent-chat-messages")?.textContent || "", /read_file/);
    assert.match(fixture.document.querySelector("#agent-chat-messages .thinking-content")?.textContent || "", /Validando politica final/);
    assert.match(fixture.document.getElementById("console-feed")?.textContent || "", /agent-tool/);
    const agentAssistantHtml = fixture.document.querySelector("#agent-chat-messages .assistant-message .msg-content")?.innerHTML || "";
    assert.match(agentAssistantHtml, /<h2>Resposta do agent<\/h2>/);
    assert.match(agentAssistantHtml, /<li>Ajuste aplicado<\/li>/);
    assert.equal(fixture.document.querySelector("#agent-chat-messages .assistant-message .msg-metrics")?.textContent.trim(), "Decode 22.4 tokens/s");
    assert.ok(fixture.document.querySelector("#agent-chat-messages .assistant-message .answer-copy"));
    assert.match(fixture.document.querySelector("#agent-chat-messages .agent-activity").textContent, /read_file/);
    assert.doesNotMatch(fixture.document.querySelector("#agent-chat-messages .thinking-content").textContent, /read_file/);

    fixture.document.getElementById("btn-new-session")?.click();
    await flush();

    assert.equal(fixture.document.getElementById("agent-session-count")?.textContent, "3");
    assert.equal(fixture.document.getElementById("btn-export-session")?.disabled, false);
  } finally {
    fixture.cleanup();
  }
});

test("chat composer whitespace focuses the editor while controls keep their own clicks", async (t) => {
  const { window, document, fetchCalls, cleanup } = createFixture();
  t.after(cleanup);
  await flush();

  const input = document.getElementById("chat-input");
  for (const selector of [".chat-input-wrapper", ".chat-input-actions", ".input-toggles"]) {
    input.blur();
    document.querySelector(selector).click();
    assert.equal(document.activeElement, input, selector);
  }

  const webSearch = document.getElementById("web-search-toggle");
  assert.equal(webSearch.getAttribute("aria-pressed"), "false");
  webSearch.focus();
  webSearch.click();
  assert.equal(document.activeElement, webSearch);
  assert.equal(webSearch.classList.contains("active"), true);
  webSearch.click();
  assert.equal(webSearch.getAttribute("aria-pressed"), "false");

  input.value = "Keep my keyboard shortcut";
  const keydown = (shiftKey) => new window.KeyboardEvent("keydown", {
    key: "Enter", shiftKey, bubbles: true, cancelable: true,
  });
  assert.equal(input.dispatchEvent(keydown(true)), true);
  assert.equal(fetchCalls.some(({ path }) => path === "/chat/stream"), false);
  assert.equal(input.dispatchEvent(keydown(false)), false);
  await flush(6);
  assert.equal(fetchCalls.filter(({ path }) => path === "/chat/stream").length, 1);
});

test("chat only sends supported, per-model reasoning levels captured at send time", async (t) => {
  const models = [
    { id: "strata::qwen4", provider: "strata", reasoning_levels: ["off", "low", "high", "xhigh"], reasoning_default: "high" },
    { id: "llama::hybrid.gguf", provider: "llamacpp", reasoning_levels: ["off", "on"] },
    { id: "ollama::plain", provider: "ollama" },
  ];
  const fixture = createFixture({
    modelsResponse: models.map(model => ({ ...model, name: model.id, is_available: true })),
    cachedCurrentModel: models[0].id, language: "pt-BR",
  });
  t.after(() => fixture.cleanup());
  await flush(10);
  const { document, window, fetchCalls } = fixture;
  const select = document.getElementById("reasoning-effort");
  const picker = document.getElementById("reasoning-picker");
  const switchTo = index => document.querySelector(`#model-menu [data-model="${models[index].id}"]`).click();
  const choose = value => {
    select.value = value;
    select.dispatchEvent(new window.Event("change", { bubbles: true }));
  };
  const send = () => {
    document.getElementById("chat-input").value = "Hello";
    document.getElementById("send-btn").click();
    assert.ok(select.disabled);
  };
  assert.equal(picker.hidden, false);
  assert.equal(select.getAttribute("aria-label"), "Nível de raciocínio");
  assert.deepEqual([...select.options].map(o => o.value), ["", "off", "low", "high", "xhigh"]);
  assert.equal(document.getElementById("reasoning-label").textContent, "Padrão (Alto)");
  select.focus();
  select.click();
  assert.equal(document.activeElement, select);
  choose("xhigh");
  send();
  switchTo(1);
  await flush(8);
  assert.equal(select.disabled, false);
  assert.deepEqual([...select.options].map(o => o.value), ["", "off", "on"]);
  assert.equal(select.value, "");
  choose("off");
  send();
  await flush(8);
  switchTo(2);
  assert.ok(picker.hidden);
  send();
  await flush(8);
  switchTo(0);
  assert.equal(select.value, "xhigh");
  choose("");
  send();
  await flush(8);
  switchTo(1);
  assert.equal(select.value, "off");
  const requests = fetchCalls.filter(call => call.path === "/chat/stream").map(call => call.body);
  assert.deepEqual(requests.map(r => r.model_id), [models[0].id, models[1].id, models[2].id, models[0].id]);
  assert.deepEqual(requests.map(r => r.options.reasoning_effort), ["xhigh", "off", undefined, undefined]);
});

test("forcing AirLLM suspends the MLX effort without changing an in-flight request", async (t) => {
  const model = { id: "mlx::hybrid", name: "Hybrid", provider: "mlx", is_available: true, reasoning_levels: ["off", "on"] };
  const fixture = createFixture({
    modelsResponse: [model], cachedCurrentModel: model.id,
    startupResponse: { phase: "ready", app_ready: true, providers: [{ provider: "mlx", ready: true, phase: "ready" }] },
  });
  t.after(() => fixture.cleanup());
  await flush(10);
  const { document, window, fetchCalls } = fixture;
  const select = document.getElementById("reasoning-effort");
  const toggle = document.getElementById("airllm-toggle");
  select.value = "on";
  select.dispatchEvent(new window.Event("change"));
  for (const message of ["MLX", "AirLLM"]) {
    document.getElementById("chat-input").value = message;
    document.getElementById("send-btn").click();
    toggle.click();
    assert.equal(document.getElementById("reasoning-picker").hidden, message === "MLX");
    await flush(8);
  }
  assert.equal(select.value, "on");
  const requests = fetchCalls.filter(call => call.path === "/chat/stream").map(call => call.body.options);
  assert.deepEqual(requests.map(o => [o.airllm_enabled, o.reasoning_effort]), [[false, "on"], [true, undefined]]);
});

test("chat stream shows thinking and renders markdown output", async () => {
  const fixture = createFixture({ chatStreamMetrics: [
    { generation_tps: 24.56, reasoning_tokens: 3, model_load_duration_ms: 0,
      time_to_first_token_ms: 120, time_to_first_answer_ms: 131, prefill_duration_ms: 95, decode_duration_ms: 163,
      prompt_tps: 549.4, end_to_end_tps: 12.5 },
    { end_to_end_tps: 10.4 },
  ] });

  try {
    await flush();

    const changes = [];
    const observer = new fixture.window.MutationObserver(records => changes.push(...records));
    observer.observe(fixture.document.getElementById("chat-messages"), { childList: true, subtree: true });
    const input = fixture.document.getElementById("chat-input");
    input.value = "Diagnostique o runtime atual";
    fixture.document.getElementById("web-search-toggle").click();
    fixture.document.getElementById("send-btn")?.click();
    await flush(6);

    const streamCall = fixture.fetchCalls.find((entry) => entry.path === "/chat/stream");
    assert.ok(streamCall);
    assert.ok(fixture.fetchCalls.some((entry) => entry.path === "/web/brave/search"));
    assert.equal(streamCall.body.messages[0].role, "system");
    assert.match(streamCall.body.messages[0].content, /Recent web search context/);
    assert.match(streamCall.body.messages[0].content, /MLX Pilot release notes/);

    const thinkingText = fixture.document.querySelector("#chat-messages .assistant-message .thinking-content")?.textContent || "";
    const answerHtml = fixture.document.querySelector("#chat-messages .assistant-message .msg-content")?.innerHTML || "";

    assert.match(thinkingText, /Mapeando estado inicial/);
    assert.match(thinkingText, /Consolidando contexto interno/);
    assert.match(answerHtml, /<h2>Diagnostico<\/h2>/);
    assert.match(answerHtml, /<li>Runtime conectado<\/li>/);
    assert.match(answerHtml, /code-block/);
    const answer = fixture.document.querySelector("#chat-messages .assistant-message .msg-content");
    const [reading, attachment] = answer.querySelectorAll("a");
    assert.equal(new URL(reading.href).searchParams.get("q"), '"livros"');
    assert.equal(new URL(reading.href).searchParams.get("edicao"), "2");
    assert.equal(attachment.getAttribute("href"), "#");
    assert.equal(answer.querySelector("nota"), null);
    assert.ok(answer.textContent.includes("<nota>"));
    observer.disconnect();
    assert.equal(changes.filter(record => record.target === answer && [...record.addedNodes].some(node => node.tagName === "H2")).length, 1);
    const thinking = answer.closest(".msg-body").querySelector(".thinking-content");
    assert.equal(changes.filter(record => record.target === thinking).length, 2);
    const firstFooter = answer.closest(".msg-body").querySelector(".msg-metrics");
    const copy = firstFooter.querySelector('button.answer-copy[aria-label="Copy answer"]');
    assert.ok(copy);
    assert.ok(firstFooter.querySelector('.msg-timing-details').compareDocumentPosition(copy) & fixture.window.Node.DOCUMENT_POSITION_FOLLOWING);
    assert.ok(copy.querySelector('svg[aria-hidden="true"]'));
    assert.equal(copy.textContent.trim(), "");
    copy.focus();
    assert.equal(fixture.document.activeElement, copy);
    let clipboard;
    fixture.window.navigator.clipboard.writeText = async text => { clipboard = text; };
    copy.click();
    await flush();
    assert.match(clipboard, /^## Diagnostico/);
    assert.match(clipboard, /console.log\('ok'\)/);
    assert.doesNotMatch(clipboard, /Mapeando|Consolidando|Decode|<think>/);
    assert.equal(copy.hasAttribute('data-result'), false);
    assert.match(firstFooter?.textContent || "", /Decode 24\.6 tokens\/s/);
    const details = firstFooter.querySelector("details");
    assert.equal(details.open, false);
    const timings = Object.fromEntries([...details.querySelectorAll("dt")].map(term => [term.textContent, term.nextElementSibling.textContent]));
    assert.deepEqual(timings, {
      "Reasoning tokens": "3", "Model load": "0 ms", "Time to first token": "120 ms",
      "Time to first answer": "131 ms", "Prefill time": "95 ms", "Prefill speed": "549.4 tokens/s", "Decode time": "163 ms",
      "End-to-end speed": "12.5 tokens/s",
    });

    input.value = "Mostre outra resposta.";
    fixture.document.getElementById("send-btn")?.click();
    await flush(6);
    const footers = fixture.document.querySelectorAll("#chat-messages .assistant-message .msg-metrics");
    assert.equal(footers.length, 2);
    assert.match(footers[0].textContent, /24\.6 tokens\/s/);
    assert.doesNotMatch(footers[1].textContent, /Decode|Prefill|Time to first token|Reasoning/);
    assert.equal(footers[1].querySelector("dd")?.textContent, "10.4 tokens/s");
  } finally {
    fixture.cleanup();
  }
});

test("chat reopens the saved transcript with its decode rate and keeps new chats separate", async () => {
  let finish;
  const delayedAnswer = new Promise(resolve => { finish = resolve; });
  const fixture = createFixture({
    chatStreamMetrics: [{ generation_tps: 24.56 }],
    beforeChatStream: body => body.messages.at(-1).content.startsWith("Continue") ? delayedAnswer : undefined,
  });
  const { document } = fixture;
  const send = async (text) => {
    document.getElementById("chat-input").value = text;
    document.getElementById("send-btn").click();
    await flush(10);
  };
  try {
    await flush();
    await send("Pergunta da primeira conversa");
    assert.ok(!fixture.fetchCalls.some(call => call.path === "/web/brave/search"));
    document.getElementById("btn-new-chat").click();
    await send("Pergunta da segunda conversa");

    const first = [...document.querySelectorAll("#chat-history .history-item")]
      .find(item => item.textContent.includes("Sessao 3"));
    assert.ok(first);
    first.click();
    await flush();
    const thread = document.getElementById("chat-messages").textContent;
    assert.match(thread, /Pergunta da primeira conversa/);
    assert.match(thread, /Runtime conectado/);
    assert.match(thread, /24\.6 tokens\/s/);
    assert.doesNotMatch(thread, /Pergunta da segunda conversa/);

    await send("Continue a primeira conversa");
    const latest = fixture.fetchCalls.filter(call => call.path === "/chat/stream").at(-1);
    assert.deepEqual(latest.body.messages.map(message => message.role), ["user", "assistant", "user"]);
    assert.equal(latest.body.messages[0].content, "Pergunta da primeira conversa");
    const second = [...document.querySelectorAll("#chat-history .history-item")]
      .find(item => item.textContent.includes("Sessao 4"));
    second.click();
    await flush();
    finish();
    await flush(10);
    assert.doesNotMatch(document.getElementById("chat-messages").textContent, /Continue a primeira conversa/);
    assert.equal(fixture.fetchCalls.filter(call => call.path === "/agent/sessions/sess-3/messages").length, 4);
    assert.equal(fixture.fetchCalls.filter(call => call.path === "/agent/sessions/sess-4/messages").length, 2);
  } finally {
    finish();
    fixture.cleanup();
  }
});

test("stop cancels a pending stream before the first token, leaves no spinner and accepts the next prompt", async () => {
  const { document, window, cleanup } = createFixture({ useRealTimers: true });
  try {
    await flush();
    const original = window.fetch;
    let pending;
    window.fetch = (url, options) => {
      if (!url.endsWith('/chat/stream')) return original(url, options);
      pending = options.signal;
      const read = () => new Promise((resolve, reject) => {
        pending.addEventListener('abort', () => reject(new window.DOMException('cancelled', 'AbortError')));
      });
      return { ok: true, status: 200, body: { getReader: () => ({ read }) } };
    };
    const input = document.getElementById('chat-input');
    const send = document.getElementById('send-btn');
    const stop = document.getElementById('stop-chat');
    input.value = "First question";
    send.click();
    await flush(8);
    assert.equal(stop.hidden, false);
    assert.equal(send.hidden, true);
    assert.equal(pending.aborted, false);
    stop.click();
    await flush(8);
    assert.equal(pending.aborted, true);
    assert.equal(stop.hidden, true);
    assert.equal(document.querySelector('#chat-messages .thinking-indicator'), null);
    assert.equal(document.querySelector('#chat-messages .assistant-message'), null);
    input.value = "Draft ";
    document.querySelector('#chat-messages .user-message .message-action').click();
    assert.equal(input.value, "Draft First question");
    window.fetch = original;
    send.click();
    await flush(10);
    assert.equal(document.querySelectorAll('#chat-messages .assistant-message').length, 1);
    assert.ok(document.querySelector('#chat-messages .msg-metrics'));
  } finally { cleanup(); }
});

test("Ctrl+. aborts the original request and keeps exactly one copyable partial response", async t => {
  const fixture = createFixture({ useRealTimers: true, language: 'pt-BR' });
  t.after(() => fixture.cleanup());
  const { document, window, fetchCalls } = fixture;
  await flush();
  const original = window.fetch;
  let signal;
  window.fetch = (url, options) => {
    if (!url.endsWith('/chat/stream')) return original(url, options);
    signal = options.signal;
    const stream = streamingResponse([JSON.stringify({ event: 'answer_delta', delta: '**parcial**' })]);
    const reader = stream.body.getReader();
    const first = reader.read();
    stream.body.getReader = () => ({ read() {
      this.read = () => new Promise((resolve, reject) => signal.addEventListener('abort', () => reject(signal.reason)));
      return first;
    } });
    return stream;
  };
  document.getElementById('chat-input').value = 'Olá';
  document.getElementById('send-btn').click();
  await flush(8);
  assert.equal(document.querySelector('#chat-messages .assistant-message strong').textContent, 'parcial');
  assert.equal(document.querySelector('#chat-messages .answer-copy'), null);
  document.dispatchEvent(new window.KeyboardEvent('keydown', { key: '.', ctrlKey: true }));
  await flush(8);
  assert.equal(signal.aborted, true);
  const writes = fetchCalls.filter(call => call.path === '/agent/sessions/sess-3/messages' && call.body.role === 'assistant');
  assert.equal(writes.length, 1);
  assert.equal(writes[0].body.content, '**parcial**');
  assert.equal(writes[0].body.interrupted, true);
  assert.equal(fetchCalls.some(call => call.path === '/chat'), false);
  const copy = document.querySelector('#chat-messages .msg-actions .answer-copy');
  assert.equal(copy.getAttribute('aria-label'), 'Copiar resposta');
  const feedback = copy.parentNode.querySelector('[role="status"]');
  let markdown;
  window.navigator.clipboard.writeText = async value => { markdown = value; };
  copy.click();
  await flush();
  assert.equal(markdown, '**parcial**');
  assert.equal(copy.dataset.result, 'success');
  assert.equal(feedback.textContent, 'Copiado');
  window.navigator.clipboard.writeText = async () => { throw new Error('Denied'); };
  copy.click();
  await flush();
  assert.equal(copy.dataset.result, 'error');
  assert.equal(feedback.textContent, 'Falha ao copiar');
});

test("HTTP errors retain the body and never replay a chat, including a missing model", async t => {
  const fixture = createFixture();
  t.after(() => fixture.cleanup());
  const { document, window } = fixture;
  await flush();
  const original = window.fetch;
  const requests = [];
  const statuses = [404, 405, 503];
  window.fetch = (url, options) => {
    if (!url.includes('/chat')) return original(url, options);
    requests.push(url);
    return jsonResponse({ error: 'runtime failed' }, statuses[requests.length - 1]);
  };
  for (const status of statuses) {
    document.getElementById('chat-input').value = 'Question';
    document.getElementById('send-btn').click();
    await flush(8);
    assert.match(document.getElementById('chat-messages').textContent, new RegExp(`HTTP ${status}.*runtime failed`));
  }
  assert.equal(requests.length, statuses.length);
  assert.ok(requests.every(url => url.endsWith('/chat/stream')));
  assert.equal(document.querySelector('#chat-messages .assistant-message'), null);
});

test("an in-stream error is terminal after a partial answer, even if a done frame follows", async t => {
  const fixture = createFixture();
  t.after(() => fixture.cleanup());
  const { document, window, fetchCalls } = fixture;
  await flush();
  const original = window.fetch;
  let requests = 0;
  let cancelled = false;
  window.fetch = (url, options) => {
    if (!url.includes('/chat')) return original(url, options);
    requests += 1;
    const stream = streamingResponse([
      JSON.stringify({ event: 'answer_delta', delta: 'partial text' }),
      JSON.stringify({ event: 'error', message: 'HTTP 503 runner failed' }),
      JSON.stringify({ event: 'done', status: 'completed', total_tokens: 5 }),
    ]);
    const reader = stream.body.getReader();
    reader.cancel = async () => { cancelled = true; };
    stream.body.getReader = () => reader;
    return stream;
  };
  document.getElementById('chat-input').value = 'Question';
  document.getElementById('send-btn').click();
  await flush(8);
  assert.equal(requests, 1);
  assert.equal(cancelled, true);
  assert.match(document.getElementById('chat-messages').textContent, /HTTP 503 runner failed/);
  const writes = fetchCalls.filter(call => call.path === '/agent/sessions/sess-3/messages' && call.body.role === 'assistant');
  assert.equal(writes.length, 1);
  assert.equal(writes[0].body.interrupted, true);
  assert.equal(writes[0].body.content, 'partial text');
  assert.equal(document.querySelector('#chat-messages .msg-metrics'), null);
});

test("chat saves the text already received when the stream ends early", async () => {
  const fixture = createFixture({ truncateChatStream: true, chatStreamMetrics: [{ generation_tps: 22 }] });
  const { document } = fixture;
  try {
    await flush();
    document.getElementById("chat-input").value = "Responda antes da interrupção";
    document.getElementById("send-btn").click();
    await flush(10);
    const writes = fixture.fetchCalls.filter(call => call.path === "/agent/sessions/sess-3/messages");
    assert.equal(writes.length, 2);
    assert.match(writes[1].body.content, /Runtime conectado/);
    assert.equal(writes[1].body.interrupted, true);
    assert.deepEqual(writes[1].body.metrics, {});
    document.getElementById("btn-new-chat").click();
    document.querySelector("#chat-history .history-item").click();
    await flush();
    const response = document.querySelector("#chat-messages .assistant-message");
    assert.match(response.textContent, /Runtime conectado/);
    assert.match(response.textContent, /Incomplete response/);
    assert.ok(response.querySelector(".msg-actions .answer-copy"));
    assert.equal(response.querySelector(".msg-metrics"), null);
    assert.doesNotMatch(response.textContent, /tokens\/s/);
  } finally {
    fixture.cleanup();
  }
});

test("workspace preserves cached model shell when no installed model is returned", async () => {
  const fixture = createFixture({
    modelsResponse: [],
    cachedModels: [
      {
        id: "cached/qwen-local",
        name: "Qwen Local",
        provider: "mlx",
        is_available: true,
      },
    ],
    cachedCurrentModel: "cached/qwen-local",
  });

  try {
    await flush();

    assert.equal(fixture.document.getElementById("current-model")?.textContent, "Qwen Local");
    assert.match(fixture.document.getElementById("installed-count")?.textContent || "", /installed model/);
  } finally {
    fixture.cleanup();
  }
});

test("library keeps downloaded metadata inert, sorts unknown sizes last, and supports keyboard filtering", async () => {
  const f = createFixture({
    language: 'pt-BR',
    modelsResponse: [
      { id: 'ollama::qwen', name: 'Qwen', provider: 'ollama', is_available: true, agent_tool_mode: 'tool_ready' },
      { id: 'mlx::llama', name: 'Llama', provider: 'mlx', is_available: true, agent_tool_mode: 'chat_only' },
    ],
    catalogModelsResponse: [
      { model_id: 'acme/unknown', name: 'Unknown', downloads: 4 },
      { model_id: 'acme/small', name: '<svg onload=alert(1)>', downloads: 2, size_bytes: 1024, tags: ['<script>'], summary: '<img src=x>' },
    ],
  });
  try {
    await flush(8);
    const { window, document } = f;
    const byId = id => document.getElementById(id);
    document.querySelector('[data-panel="discover"]').click();
    await flush();
    const sort = byId('catalog-sort');
    assert.equal(document.querySelector('.download-btn').dataset.mid, 'acme/unknown');
    sort.value = 'size_bytes';
    sort.dispatchEvent(new window.Event('change'));
    assert.equal(document.querySelector('.download-btn').dataset.mid, 'acme/small');
    assert.equal(document.querySelector('#catalog-results :is(img,script,[onload])'), null);
    assert.match(document.querySelector('.catalog-specs').textContent, /Detalhes do modelo/);
    byId('library-density').click();
    assert.equal(window.localStorage.getItem('mlxPilotCompactLibrary'), 'true');
    assert.ok(byId('panel-discover').classList.contains('library-compact'));

    byId('tab-catalog').dispatchEvent(new window.KeyboardEvent('keydown', { key: 'ArrowRight' }));
    assert.equal(document.activeElement.id, 'tab-installed');
    assert.equal(byId('dtab-catalog').hidden, true);
    byId('installed-filter').value = 'tools';
    byId('installed-filter').dispatchEvent(new window.Event('change'));
    assert.deepEqual([...document.querySelectorAll('.installed-name')].map(el => el.textContent), ['Qwen']);
    byId('installed-search').value = 'llama';
    byId('installed-search').dispatchEvent(new window.Event('input'));
    assert.equal(document.querySelectorAll('.installed-item').length, 0);
    document.querySelector('.library-empty button').click();
    assert.ok(document.querySelectorAll('.installed-item').length >= 2);
  } finally { f.cleanup(); }
});

test("library does not invent progress and keeps active downloads cancellable past the recent history limit", async () => {
  const pending = { id: 'job', model_id: 'demo/pending', status: 'queued', can_cancel: true, progress_percent: 0 };
  const f = createFixture({
    useRealTimers: true,
    initialDownloads: [
      ...Array.from({ length: 7 }, (_, i) => ({ id: String(i), model_id: 'demo/' + i, status: 'completed', progress_percent: 100 })),
      pending,
    ],
  });
  try {
    await flush(8);
    f.document.querySelector('[data-panel="discover"]').click();
    await flush();
    const row = f.document.querySelector('[data-job="job"]');
    assert.equal(row.querySelector('[role="progressbar"]').hasAttribute('aria-valuenow'), false);
    assert.doesNotMatch(row.textContent, /%/);
    row.querySelector('[data-download-cancel]').click();
    await flush();
    assert.ok(f.fetchCalls.some(call => call.path === '/catalog/downloads/job/cancel' && call.method === 'POST'));
    assert.equal(f.document.querySelector('[data-download-cancel]'), null);
  } finally { f.cleanup(); }
});

test("engines expose only reported runtime facts and link to available models", async () => {
  const f = createFixture({
    language: 'pt-BR',
    startupResponse: { phase: 'ready', app_ready: true, providers: [
      { provider: 'ollama', phase: 'ready', ready: true, version: 'v-test', backend: 'Vulkan', gpu_name: 'Test GPU', vram_bytes: 8e9 },
    ] },
    modelsResponse: [{ id: 'ollama::family', name: 'Family', provider: 'ollama', is_available: true }],
    strataHandler: () => jsonResponse({ phase: 'not_installed', version: 'unknown' }),
  });
  try {
    await flush(8);
    const { document } = f;
    document.querySelector('[data-panel="discover"]').click();
    document.getElementById('tab-engines').click();
    await flush(8);
    const engine = document.querySelector('.engine-row[data-ready="true"]');
    assert.match(engine.textContent, /v-test · Vulkan · Test GPU · 8.0 GB VRAM/);
    assert.match(document.getElementById('engine-list').textContent, /Não instalado/);
    engine.querySelector('button').click();
    assert.equal(document.getElementById('dtab-installed').hidden, false);
    assert.equal(document.querySelector('.installed-name').textContent, 'Family');
  } finally { f.cleanup(); }
});

test("catalog shows download percentage and supports cancellation", async () => {
  const fixture = createFixture({
    useRealTimers: true,
    catalogModelsResponse: [
      {
        source: "huggingface",
        model_id: "acme/model-7b",
        name: "model-7b",
        author: "acme",
        downloads: 1200,
        likes: 42,
        size_bytes: 1000,
      },
    ],
  });

  try {
    await flush(8);

    fixture.document.querySelector('.tab[data-panel="discover"]')?.click();
    await flush(5);
    fixture.document.querySelector(".download-btn")?.click();
    await flush(5);

    const progress = fixture.document.querySelector(".download-progress-track");
    assert.equal(progress?.getAttribute("aria-valuenow"), "37");
    assert.match(fixture.document.getElementById("catalog-download-list")?.textContent || "", /Downloading 37%/);
    assert.equal(fixture.document.querySelector(".download-btn")?.disabled, true);

    fixture.document.querySelector(".download-cancel-btn")?.click();
    await flush(5);

    assert.ok(fixture.fetchCalls.some((entry) =>
      entry.path === "/catalog/downloads/dl-test-1/cancel"
      && entry.method === "POST"
    ));
    assert.match(fixture.document.getElementById("catalog-download-list")?.textContent || "", /Canceled 37%/);
    assert.equal(fixture.document.querySelector(".download-cancel-btn"), null);
  } finally {
    fixture.cleanup();
  }
});

test("desktop installs and controls Strata and saves an installed model's engine", async () => {
  const modelId = 'llama::owner/Qwen-GGUF';
  let selected = 'auto';
  let runtime = { phase: 'not_installed', version: 'v-test', message: 'Installation required' };
  const choices = [
    { backend: 'llamacpp', state: 'Compatible' },
    { backend: 'mlx', state: 'RequiresConversion', reason: 'MLX weights required' },
    { backend: 'strata', state: 'CompatibleWithWarnings', reason: 'Vision projector absent' },
  ];
  const fixture = createFixture({
    modelsResponse: [{ id: modelId, name: 'Qwen GGUF', provider: 'llamacpp', is_available: true }],
    strataHandler({ method, requestUrl, body }) {
      switch (requestUrl.pathname) {
        case '/runtime/strata': return jsonResponse(runtime);
        case '/runtime/strata/metrics': return jsonResponse({
          schema_version: 1,
          rates: { answer_tok_s: 17.3, prefill_tok_s: null },
          model: { context: 8192 },
          ram: { used: 8e9, total: 32e9 },
          work: { active: 0, queued: 0 },
          devices: [{ name: 'Test GPU', mem_used: 5e9, mem_total: 12e9, util: 43 }],
          recent: [{ first_engine_token_s: 0.14 }],
        });
        case '/runtime/strata/install':
        case '/runtime/strata/stop':
          runtime = { ...runtime, phase: 'stopped', message: 'Strata stopped' };
          return jsonResponse(runtime);
        case '/runtime/strata/start':
          assert.equal(body.model_id, modelId);
          runtime = { ...runtime, phase: 'ready', message: 'Model ready' };
          return jsonResponse(runtime);
        case '/models/backend':
          if (method === 'POST') {
            assert.equal(body.model_id, modelId);
            selected = body.backend;
          } else {
            assert.equal(requestUrl.searchParams.get('model_id'), modelId);
          }
          return jsonResponse({ selected, choices });
        default: assert.fail(`unexpected Strata request ${requestUrl.pathname}`);
      }
    },
  });

  try {
    await flush(12);
    const { document, window, fetchCalls } = fixture;
    const action = name => document.querySelector(`[data-strata-action="${name}"]`);
    const settings = document.querySelector('[data-panel="settings"]');
    settings.click();
    await flush(4);
    assert.match(document.getElementById('strata-runtime-status').textContent, /Not installed/);
    assert.equal(action('start').disabled, true);
    action('install').click();
    await flush(4);
    assert.match(document.getElementById('strata-runtime-status').textContent, /Stopped/);
    assert.ok(fetchCalls.some(call => call.path === '/runtime/strata/install' && call.method === 'POST'));

    document.querySelector('.tab[data-panel="discover"]').click();
    document.querySelector('[data-dtab="installed"]').click();
    const modelRow = document.querySelector(`[data-act="chat"][data-id="${modelId}"]`).closest('.installed-item');
    const details = modelRow.querySelector('details');
    assert.ok(!fetchCalls.some(call => call.path.startsWith('/models/backend')));
    details.open = true;
    details.dispatchEvent(new window.Event('toggle'));
    await flush(4);
    const selector = details.querySelector('select');
    assert.equal(selector.value, 'auto');
    assert.ok(selector.querySelector('[value="mlx"]').disabled);
    assert.match(details.textContent, /Requires conversion · MLX weights required/);
    assert.match(details.textContent, /Compatible with warnings · Vision projector absent/);
    selector.value = 'strata';
    selector.dispatchEvent(new window.Event('change'));
    await flush(4);
    assert.equal(details.querySelector('select').value, 'strata');
    assert.match(details.querySelector('summary').textContent, /Strata/);
    assert.equal(selected, 'strata');
    details.querySelector('button').click();
    await flush(4);
    assert.match(details.querySelector('[role="status"]').textContent, /Model ready/);
    assert.deepEqual(fetchCalls.find(call => call.path === '/runtime/strata/start').body, { model_id: modelId });

    modelRow.querySelector('[data-act="chat"]').click();
    document.getElementById('chat-input').value = 'Say hello.';
    document.getElementById('send-btn').click();
    await flush(4);
    assert.equal(fetchCalls.find(call => call.path === '/chat/stream')?.body.model_id, modelId);

    document.querySelector('.tab[data-panel="agent"]').click();
    document.querySelector(`[data-model="${modelId}"]`).click();
    await flush(4);
    document.getElementById('agent-command-input').value = 'Say hello.';
    document.getElementById('agent-send-btn').click();
    await flush(4);
    assert.equal(fetchCalls.find(call => call.path === '/agent/stream')?.body.model_id, modelId);

    settings.click();
    await flush(4);
    assert.match(document.getElementById('strata-runtime-status').textContent, /Ready/);
    const telemetry = document.getElementById('strata-telemetry');
    assert.equal(telemetry.hidden, false);
    assert.match(telemetry.textContent, /Answer speed · 17.3 tok\/s/);
    assert.match(telemetry.textContent, /Active requests · 0/);
    assert.match(telemetry.textContent, /Test GPU VRAM · 5.0 GB \/ 12.0 GB/);
    assert.match(telemetry.textContent, /First engine token \(last request\) · 0.14 s/);
    assert.doesNotMatch(telemetry.textContent, /Prefill speed/);
    action('stop').click();
    await flush(4);
    assert.match(document.getElementById('strata-runtime-status').textContent, /Stopped/);
    assert.equal(telemetry.hidden, true);
    assert.ok(fetchCalls.some(call => call.path === '/runtime/strata/stop' && call.method === 'POST'));

    const contextSize = document.getElementById('strata-context-size');
    contextSize.value = '4096.5';
    action('start').click();
    await flush(4);
    assert.match(document.getElementById('strata-runtime-status').textContent, /whole-number context size/);
    assert.equal(fetchCalls.filter(call => call.path === '/runtime/strata/start').length, 1);
    contextSize.value = '16384';
    action('start').click();
    await flush(4);
    assert.deepEqual(fetchCalls.filter(call => call.path === '/runtime/strata/start').at(-1).body, {
      model_id: modelId, context_size: 16384,
    });
  } finally {
    fixture.cleanup();
  }
});

test("agent mantem modelo local chat-only visivel e selecionado", async () => {
  const fixture = createFixture({
    agentConfigResponse: {
      provider: "ollama",
      model_id: "deepseek-r1:8b",
      execution_mode: "full",
      approval_mode: "ask",
    },
  });

  try {
    await flush(12);

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    await flush(4);

    const menu = fixture.document.getElementById("model-menu");
    fixture.document.getElementById("model-trigger").click();
    assert.equal(menu.classList.contains("hidden"), false);
    await flush(2);

    assert.match(fixture.document.getElementById("current-model")?.textContent || "", /deepseek-r1:8b/i);
    assert.ok(menu?.textContent.includes("Tool-ready"));
    assert.ok(menu?.textContent.includes("deepseek-r1:8b [Ollama]"));
    assert.ok(menu?.textContent.includes("Chat-only"));
    assert.ok(!fixture.fetchCalls.some((entry) =>
      entry.path === "/agent/config"
      && entry.method === "POST"
      && entry.body?.model_id === "qwen3.5:9b"
    ));
  } finally {
    fixture.cleanup();
  }
});

test("agent provider selector agrupa local como MLX-Pilot e mostra cloud apenas com secret configurado", async () => {
  const fixture = createFixture({
    beforeAgentConfigSave: body => { if (body.provider === "openai") body.provider_profile_id = "ollama-local"; },
    agentConfigResponse: {
      provider: "ollama",
      model_id: "qwen3.5:9b",
      execution_mode: "full",
      approval_mode: "ask",
      provider_profiles: [
        {
          id: "ollama-local",
          provider: "ollama",
          model_id: "qwen3.5:9b",
          base_url: "http://127.0.0.1:11434",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
        {
          id: "openai-prod",
          provider: "openai",
          model_id: "gpt-4o-mini",
          base_url: "https://api.openai.com/v1",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
        {
          id: "anthropic-prod",
          provider: "anthropic",
          model_id: "claude-3.5-sonnet",
          base_url: "",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
      ],
    },
    environmentResponseHidden: {
      variables: [
        {
          key: "OPENAI_API_KEY",
          value: "",
          masked: "sk-****abcd",
          source: "env_file",
          present: true,
          is_secret: true,
        },
        {
          key: "ANTHROPIC_API_KEY",
          value: "",
          masked: "-",
          source: "catalog",
          present: false,
          is_secret: true,
        },
      ],
    },
  });

  try {
    await flush(12);

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    fixture.document.querySelector('.agent-view-tab[data-agent-view="config"]')?.click();
    await flush(3);

    const providerSelect = fixture.document.getElementById("agent-provider-select");
    const options = Array.from(providerSelect?.options || []).map((option) => option.textContent);
    assert.deepEqual(options, ["MLX-Pilot (local)", "OpenAI (gpt-4o-mini)"]);

    providerSelect.value = "cloud:openai";
    providerSelect.dispatchEvent(new fixture.window.Event("change", { bubbles: true }));
    await flush(4);

    const saveCall = fixture.fetchCalls.find((entry) =>
      entry.path === "/agent/config"
      && entry.method === "POST"
      && entry.body?.provider === "openai"
    );
    assert.ok(saveCall);
    assert.equal(saveCall.body.model_id, "gpt-4o-mini");
    assert.equal(providerSelect.value, "cloud:openai");
    assert.match(fixture.document.getElementById("agent-provider-pill")?.textContent || "", /OpenAI/);
  } finally {
    fixture.cleanup();
  }
});

test("agent provider profiles podem ser editados e salvos pela aba do agent", async () => {
  const fixture = createFixture({
    agentConfigResponse: {
      provider: "ollama",
      model_id: "qwen3.5:9b",
      execution_mode: "full",
      approval_mode: "ask",
      provider_profiles: [
        {
          id: "ollama-local",
          provider: "ollama",
          model_id: "qwen3.5:9b",
          base_url: "http://127.0.0.1:11434",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
        {
          id: "openai-prod",
          provider: "openai",
          model_id: "gpt-4o-mini",
          base_url: "https://api.openai.com/v1",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
      ],
    },
  });

  try {
    await flush(12);

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    fixture.document.querySelector('.agent-view-tab[data-agent-view="config"]')?.click();
    await flush(3);

    const profileRow = fixture.document.querySelector('[data-profile-id="openai-prod"]');
    const modelInput = profileRow?.querySelector('[data-field="model_id"]');
    const secretRefInput = profileRow?.querySelector('[data-field="api_key_ref"]');
    const runtimeSelect = profileRow?.querySelector('[data-field="runtime_variant"]');

    modelInput.value = "gpt-4.1-mini";
    modelInput.dispatchEvent(new fixture.window.Event("input", { bubbles: true }));
    secretRefInput.value = "OPENAI_API_KEY";
    secretRefInput.dispatchEvent(new fixture.window.Event("input", { bubbles: true }));
    runtimeSelect.value = "internal";
    assert.equal(runtimeSelect.selectedOptions[0].textContent, "MLX-Pilot Agent");
    runtimeSelect.dispatchEvent(new fixture.window.Event("change", { bubbles: true }));

    fixture.document.getElementById("agent-save-provider-profiles")?.click();
    await flush(4);

    const saveCall = fixture.fetchCalls.find((entry) =>
      entry.path === "/agent/config"
      && entry.method === "POST"
      && Array.isArray(entry.body?.provider_profiles)
      && entry.body.provider_profiles.some((profile) => profile.id === "openai-prod" && profile.model_id === "gpt-4.1-mini")
    );
    assert.ok(saveCall);

    const savedProfile = saveCall.body.provider_profiles.find((profile) => profile.id === "openai-prod");
    assert.equal(savedProfile.api_key_ref, "OPENAI_API_KEY");
    assert.equal(savedProfile.runtime_variant, "internal");
    assert.equal(fixture.document.querySelector('[data-profile-id="openai-prod"] [data-field="runtime_variant"]').value, "internal");

    const providerOptions = Array.from(fixture.document.getElementById("agent-provider-select")?.options || []).map((option) => option.textContent);
    assert.ok(providerOptions.includes("OpenAI (gpt-4.1-mini)"));
  } finally {
    fixture.cleanup();
  }
});

test("Agent saves and activates staged planning on a local Strata profile", async t => {
  const id = "strata::qwen4-35b-a3b-compact";
  const profile = { id: "strata-local", provider: "strata", model_id: "qwen4-35b-a3b-compact", runtime_variant: "classic" };
  const fixture = createFixture({
    language: "pt-BR", cachedCurrentModel: id,
    modelsResponse: [{ id, provider: "strata", name: "Qwen4", is_available: true, agent_tool_mode: "tool_ready" }],
    agentConfigResponse: { ...profile, provider_profiles: [profile], execution_mode: "read_only", approval_mode: "ask" },
  });
  t.after(fixture.cleanup);
  await flush(12);
  const { document, window, fetchCalls } = fixture;
  document.querySelector('.tab[data-panel="agent"]').click();
  document.querySelector('.agent-view-tab[data-agent-view="config"]').click();
  await flush();
  const picker = () => document.querySelector('[data-profile-id="strata-local"] [data-field="runtime_variant"]');
  assert.equal(picker().value, "classic");
  assert.equal(document.querySelector('[data-profile-id="strata-local"] [data-action="use"]').textContent, "Usar no Agent");
  assert.equal(picker().querySelector('option[value="internal"]').textContent, "Agente do MLX-Pilot");
  assert.match(document.querySelector(".settings-note").textContent, /O agente faz parte do MLX-Pilot/);
  picker().value = "ooda";
  picker().dispatchEvent(new window.Event("change", { bubbles: true }));
  assert.equal(picker().selectedOptions[0].textContent, "Planejamento por etapas (OODA)");
  document.getElementById("agent-save-provider-profiles").click();
  await flush();
  assert.equal(picker().value, "ooda");
  document.querySelector('[data-profile-id="strata-local"] [data-action="use"]').click();
  await flush();
  const config = fetchCalls.findLast(r => r.path === "/agent/config" && r.method === "POST").body;
  assert.equal(config.provider_profile_id, profile.id);
  assert.equal(config.runtime_variant, "ooda");
  assert.equal(config.provider_profiles[0].runtime_variant, "ooda");
  document.getElementById("agent-command-input").value = "Inspect the two files.";
  document.getElementById("agent-send-btn").click();
  await flush(8);
  const request = fetchCalls.find(r => r.path === "/agent/stream").body;
  assert.equal(request.model_id, id);
  assert.equal(request.provider, "strata");
  assert.equal(request.runtime_variant ?? config.runtime_variant, "ooda");
});

test("agent provider profile pode ser ativado direto na configuracao", async () => {
  const fixture = createFixture({
    agentConfigResponse: {
      provider: "ollama",
      model_id: "qwen3.5:9b",
      execution_mode: "full",
      approval_mode: "ask",
      provider_profiles: [
        {
          id: "ollama-local",
          provider: "ollama",
          model_id: "qwen3.5:9b",
          base_url: "http://127.0.0.1:11434",
          api_key_ref: null,
          custom_headers: {},
          runtime_variant: "classic",
        },
        {
          id: "openai-prod",
          provider: "openai",
          model_id: "gpt-4o-mini",
          base_url: "https://api.openai.com/v1",
          api_key_ref: "OPENAI_API_KEY",
          custom_headers: {},
          runtime_variant: "classic",
        },
      ],
    },
  });

  try {
    await flush(12);

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    fixture.document.querySelector('.agent-view-tab[data-agent-view="config"]')?.click();
    await flush(3);

    fixture.document.querySelector('[data-profile-id="openai-prod"] [data-action="use"]')?.click();
    await flush(4);

    const useCall = fixture.fetchCalls.find((entry) =>
      entry.path === "/agent/config"
      && entry.method === "POST"
      && entry.body?.provider_profile_id === "openai-prod"
      && entry.body?.provider === "openai"
    );
    assert.ok(useCall);
    assert.equal(useCall.body.model_id, "gpt-4o-mini");
    assert.match(fixture.document.getElementById("agent-provider-pill")?.textContent || "", /OpenAI/);
  } finally {
    fixture.cleanup();
  }
});

test("environment reveal mostra secret salvo e nao depende de campo vazio", async () => {
  const fixture = createFixture({
    environmentResponseHidden: {
      variables: [
        {
          key: "OPENAI_API_KEY",
          value: "",
          masked: "sk-****1234",
          source: "env_file",
          present: true,
          is_secret: true,
        },
      ],
    },
    environmentResponseRevealed: {
      variables: [
        {
          key: "OPENAI_API_KEY",
          value: "sk-live-123456",
          masked: "sk-****1234",
          source: "env_file",
          present: true,
          is_secret: true,
        },
      ],
    },
  });

  try {
    await flush(6);

    const revealButton = fixture.document.querySelector("#env-table .reveal-btn");
    const secretInput = fixture.document.querySelector("#env-table .env-val");
    assert.equal(secretInput?.value, "sk-****1234");
    assert.equal(secretInput?.type, "password");

    revealButton?.click();
    await flush(3);

    assert.equal(secretInput?.value, "sk-live-123456");
    assert.equal(secretInput?.type, "text");
    assert.equal(revealButton?.textContent, "Hide");

    revealButton?.click();
    await flush(2);

    assert.equal(secretInput?.type, "password");
    assert.equal(secretInput?.value, "sk-****1234");
  } finally {
    fixture.cleanup();
  }
});

test("sidebar global aparece apenas no chat e some nas outras abas", async () => {
  const fixture = createFixture();

  try {
    await flush();

    assert.equal(fixture.document.getElementById("app")?.classList.contains("chat-sidebar-visible"), true);

    fixture.document.querySelector('.tab[data-panel="agent"]')?.click();
    await flush(2);
    assert.equal(fixture.document.getElementById("app")?.classList.contains("chat-sidebar-visible"), false);

    fixture.document.querySelector('.tab[data-panel="chat"]')?.click();
    await flush(2);
    assert.equal(fixture.document.getElementById("app")?.classList.contains("chat-sidebar-visible"), true);
  } finally {
    fixture.cleanup();
  }
});

test("folha de estilos preserva o layout do editor de fluxos", () => {
  const errors = [];
  const virtualConsole = new VirtualConsole().on("jsdomError", (error) => errors.push(error.message));
  const dom = new JSDOM('<!doctype html><style></style><section class="workflow-builder flow-editor-primary"></section>', { virtualConsole });

  try {
    const style = dom.window.document.querySelector("style");
    style.textContent = stylesCss;
    assert.deepEqual(errors, [], "a folha de estilos deve ser aceita pelo parser");
    assert.ok(style.sheet?.cssRules.length, "as regras de estilo devem estar disponíveis");
    const builder = dom.window.document.querySelector(".workflow-builder");
    const computed = dom.window.getComputedStyle(builder);
    assert.equal(computed.minWidth, "0px");
    assert.equal(computed.overflow, "hidden");
  } finally {
    dom.window.close();
  }
});

test("editor de fluxos monta o grafo e salva no formato nativo", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(6);

    // A paleta vem do catalogo publicado pelo daemon.
    assert.ok(fixture.document.querySelector('[data-flow-node-kind="data.set"]'));
    assert.equal(fixture.document.querySelectorAll("#flow-nodes .workflow-node").length, 1);

    fixture.document.querySelector('[data-flow-node-kind="data.set"]')?.click();
    await flush(2);
    assert.equal(fixture.document.querySelectorAll("#flow-nodes .workflow-node").length, 2);
    assert.match(fixture.document.getElementById("flow-inspector")?.textContent || "", /Editar campos/);

    fixture.document.getElementById("flow-save-btn")?.click();
    await flush(6);

    const saveCall = fixture.fetchCalls.find((entry) => entry.path === "/flows" && entry.method === "POST");
    assert.ok(saveCall, "deveria ter chamado POST /flows");
    assert.equal(saveCall.body.schema, "mlxflow.v1");
    assert.equal(saveCall.body.nodes.length, 2);
    assert.equal(saveCall.body.nodes[1].kind, "data.set");
    assert.equal(fixture.document.getElementById("flow-save-state")?.textContent, "Saved");
    // Executar so libera com o fluxo gravado.
    assert.equal(fixture.document.getElementById("flow-run-btn")?.disabled, false);
  } finally {
    fixture.cleanup();
  }
});

test("no de agente nasce com o provedor e o modelo ativos do MLX Pilot", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);

    fixture.document.querySelector('[data-flow-node-kind="agent.run"]')?.click();
    await flush(3);

    const provider = fixture.document.querySelector('[data-field-key="provider"]');
    const model = fixture.document.querySelector('[data-field-key="model_id"]');
    assert.ok(provider, "campo provedor deveria ser um select");
    assert.equal(provider.tagName, "SELECT");
    assert.equal(model.tagName, "SELECT");

    // Herda o que esta ativo no resto do app (agent config: ollama / qwen3.5:9b).
    assert.equal(provider.value, "ollama");
    assert.match(model.value, /qwen3\.5:9b/);

    // Agrupado em Local / Cloud.
    const groups = [...provider.querySelectorAll("optgroup")].map((group) => group.label);
    assert.ok(groups.includes("Local (MLX Pilot)"), `grupos: ${groups.join(",")}`);

    // Base URL e herdada: nao aparece entre os campos principais.
    const mainFields = [...fixture.document.querySelectorAll("#flow-inspector .settings-field [data-field-key]")]
      .filter((field) => !field.closest(".workflow-inspector-advanced"))
      .map((field) => field.dataset.fieldKey);
    assert.ok(!mainFields.includes("base_url"), `campos visiveis: ${mainFields.join(",")}`);
  } finally {
    fixture.cleanup();
  }
});

test("escolher outro modelo sincroniza o provedor do no de agente", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);
    fixture.document.querySelector('[data-flow-node-kind="agent.run"]')?.click();
    await flush(3);

    const model = fixture.document.querySelector('[data-field-key="model_id"]');
    // Todos os modelos locais instalados aparecem no grupo local.
    const localGroup = [...model.querySelectorAll("optgroup")].find((g) => g.label === "Local (MLX Pilot)");
    const values = [...localGroup.querySelectorAll("option")].map((option) => option.value);
    assert.equal(values.length, 3, `modelos locais: ${values.join(",")}`);

    // Trocar para um modelo MLX deve mudar o provedor junto.
    model.value = "mlx-community/Qwen3-4B-4bit";
    model.dispatchEvent(new fixture.window.Event("change", { bubbles: true }));
    await flush(3);

    const provider = fixture.document.querySelector('[data-field-key="provider"]');
    assert.equal(provider.value, "mlx");
  } finally {
    fixture.cleanup();
  }
});

test("arrastar da porta de saida ate outro no cria a conexao", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);

    // Dois nos desconectados: adiciona o segundo numa posicao explicita para
    // evitar a conexao automatica.
    fixture.document.querySelector('[data-flow-node-kind="debug.log"]')?.click();
    await flush(2);
    const nodes = [...fixture.document.querySelectorAll("#flow-nodes .workflow-node")];
    assert.equal(nodes.length, 2);

    const before = fixture.document.querySelectorAll("#flow-connections .workflow-connection-group").length;

    const source = nodes[0];
    const outputPort = source.querySelector('[data-port="output"]');
    const targetPort = nodes[1].querySelector('[data-port="input"]');
    const pointer = (type, target, x) => target.dispatchEvent(
      new fixture.window.MouseEvent(type, { bubbles: true, button: 0, clientX: x, clientY: 0 }),
    );

    pointer("pointerdown", outputPort, 0);
    pointer("pointermove", fixture.document, 80);
    pointer("pointerup", targetPort, 80);
    await flush(3);

    const after = fixture.document.querySelectorAll("#flow-connections .workflow-connection-group").length;
    assert.ok(after > before, `conexoes antes=${before} depois=${after}`);
  } finally {
    fixture.cleanup();
  }
});

test("clicar na saida e depois na entrada tambem conecta", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);
    fixture.document.querySelector('[data-flow-node-kind="debug.log"]')?.click();
    await flush(2);

    const click = (element) => {
      element.dispatchEvent(new fixture.window.MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: 0, clientY: 0 }));
      element.dispatchEvent(new fixture.window.MouseEvent("pointerup", { bubbles: true, button: 0, clientX: 0, clientY: 0 }));
      element.dispatchEvent(new fixture.window.MouseEvent("click", { bubbles: true, button: 0 }));
    };

    let nodes = [...fixture.document.querySelectorAll("#flow-nodes .workflow-node")];
    click(nodes[0].querySelector('[data-port="output"]'));
    await flush(2);

    nodes = [...fixture.document.querySelectorAll("#flow-nodes .workflow-node")];
    click(nodes[1].querySelector('[data-port="input"]'));
    await flush(3);

    assert.equal(fixture.document.querySelectorAll("#flow-connections .workflow-connection-group").length, 1);
  } finally {
    fixture.cleanup();
  }
});

test("no MCP lista os servidores habilitados e as ferramentas do escolhido", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);

    fixture.document.querySelector('[data-flow-node-kind="mcp.call"]')?.click();
    await flush(3);

    const server = fixture.document.querySelector('[data-field-key="server"]');
    const values = [...server.querySelectorAll("option")].map((option) => option.value);
    // O servidor desativado nao aparece.
    assert.deepEqual(values, ["arquivos"]);

    // Ja nasce apontando para o primeiro servidor habilitado e sua primeira
    // ferramenta: o que a tela mostra e o que o no guarda.
    assert.equal(server.value, "arquivos");
    const tool = fixture.document.querySelector('[data-field-key="tool"]');
    assert.equal(tool.value, "read_text_file");
    const raw = JSON.parse(fixture.document.getElementById("flow-node-parameters").value);
    assert.equal(raw.server, "arquivos");
    assert.equal(raw.tool, "read_text_file");

    const toolValues = [...tool.querySelectorAll("option")].map((option) => option.value);
    assert.ok(toolValues.includes("write_file"), `ferramentas: ${toolValues.join(",")}`);
  } finally {
    fixture.cleanup();
  }
});

test("select dinamico sem valor guardado mostra Selecione em vez de mentir", async () => {
  // Sem servidor MCP configurado, o campo nao pode exibir uma escolha que o no
  // nao tem — era isso que fazia o fluxo falhar em tempo de execucao.
  const fixture = createFixture({ mcpServersResponse: [] });

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);
    fixture.document.querySelector('[data-flow-node-kind="mcp.call"]')?.click();
    await flush(3);

    const server = fixture.document.querySelector('[data-field-key="server"]');
    assert.equal(server.value, "");
    assert.equal(
      JSON.parse(fixture.document.getElementById("flow-node-parameters").value).server,
      "",
    );
  } finally {
    fixture.cleanup();
  }
});

test("servidor MCP pode ser cadastrado e sondado pela aba", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);

    // A lista mostra os servidores e quantas ferramentas cada um expos.
    const list = fixture.document.getElementById("mcp-server-list");
    assert.match(list.textContent, /arquivos/);
    assert.match(list.textContent, /2 tools/);
    assert.match(list.textContent, /Disabled/);

    fixture.document.getElementById("mcp-server-name").value = "github";
    fixture.document.getElementById("mcp-server-command").value = "npx";
    fixture.document.getElementById("mcp-server-args").value = "-y\n@modelcontextprotocol/server-github";
    fixture.document.getElementById("mcp-server-env").value = "GITHUB_TOKEN=abc";
    fixture.document.getElementById("mcp-server-save-btn").click();
    await flush(8);

    const saveCall = fixture.fetchCalls.find(
      (entry) => entry.path === "/flows/mcp/servers" && entry.method === "POST",
    );
    assert.ok(saveCall, "deveria ter chamado POST /flows/mcp/servers");
    assert.equal(saveCall.body.name, "github");
    assert.deepEqual(saveCall.body.args, ["-y", "@modelcontextprotocol/server-github"]);
    assert.deepEqual(saveCall.body.env, { GITHUB_TOKEN: "abc" });

    // Salvar ja sonda, senao o no ficaria sem lista de ferramentas.
    assert.ok(fixture.fetchCalls.some((entry) => entry.path.endsWith("/probe")));
  } finally {
    fixture.cleanup();
  }
});

test("erro de JSON aparece ao lado do proprio campo", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);
    fixture.document.querySelector('[data-flow-node-kind="data.set"]')?.click();
    await flush(3);

    const field = fixture.document.querySelector('[data-field-key="assignments"]');
    field.value = "{nao json";
    field.dispatchEvent(new fixture.window.Event("change", { bubbles: true }));
    await flush(3);

    const errorBox = fixture.document.querySelector('[data-field-error="assignments"]');
    assert.ok(errorBox, "o campo deveria ter seu proprio espaco de erro");
    assert.ok(errorBox.textContent.trim().length > 0, "o erro deveria estar preenchido");
    // E fora da secao recolhida de avancado, senao ninguem ve.
    assert.equal(errorBox.closest(".workflow-inspector-advanced"), null);
  } finally {
    fixture.cleanup();
  }
});

test("secao avancada continua aberta entre edicoes", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(8);
    fixture.document.querySelector('[data-flow-node-kind="agent.run"]')?.click();
    await flush(3);

    const details = fixture.document.querySelector(".workflow-inspector-advanced");
    details.open = true;
    details.dispatchEvent(new fixture.window.Event("toggle", { bubbles: true }));
    await flush(2);

    // Uma alteracao qualquer re-renderiza o inspetor.
    const message = fixture.document.querySelector('[data-field-key="message"]');
    message.value = "novo texto";
    message.dispatchEvent(new fixture.window.Event("change", { bubbles: true }));
    await flush(3);

    assert.equal(fixture.document.querySelector(".workflow-inspector-advanced")?.open, true);
  } finally {
    fixture.cleanup();
  }
});

test("condicional expoe as duas portas de saida no canvas", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(6);

    fixture.document.querySelector('[data-flow-node-kind="flow.if"]')?.click();
    await flush(2);

    const ports = [...fixture.document.querySelectorAll("#flow-nodes .workflow-node-port.output")]
      .map((port) => port.dataset.portName);
    assert.ok(ports.includes("true"), `portas encontradas: ${ports.join(",")}`);
    assert.ok(ports.includes("false"), `portas encontradas: ${ports.join(",")}`);
  } finally {
    fixture.cleanup();
  }
});

test("executar um fluxo salvo mostra o resultado por no", async () => {
  const fixture = createFixture();

  try {
    await flush(8);
    fixture.document.querySelector('.tab[data-panel="workflows"]')?.click();
    await flush(6);

    fixture.document.querySelector('[data-flow-open="flow-1"]')?.click();
    await flush(6);

    fixture.document.getElementById("flow-run-btn")?.click();
    await flush(6);

    const runCall = fixture.fetchCalls.find((entry) => entry.path === "/flows/flow-1/run");
    assert.ok(runCall, "deveria ter chamado POST /flows/{id}/run");

    const result = fixture.document.getElementById("flow-run-result");
    assert.equal(result?.hidden, false);
    assert.match(result?.textContent || "", /Success/);
    assert.match(result?.textContent || "", /Gatilho manual/);
  } finally {
    fixture.cleanup();
  }
});

test("console mostra diagnostico nativo e permite limpar logs", async () => {
  const fixture = createFixture();

  try {
    await flush(8);

    fixture.document.querySelector('.tab[data-panel="console"]')?.click();
    await flush(4);

    assert.equal(fixture.document.getElementById("panel-console")?.classList.contains("active"), true);
    assert.equal(fixture.document.getElementById("console-health")?.textContent, "Online");
    assert.match(fixture.document.getElementById("console-process")?.textContent || "", /PID 4242/);
    assert.match(fixture.document.getElementById("console-log-path")?.textContent || "", /desktop\.log/);
    assert.match(fixture.document.getElementById("console-feed")?.textContent || "", /desktop shell starting/);
    assert.ok(fixture.nativeCalls.some((entry) => entry.command === "desktop_runtime_info"));
    assert.ok(fixture.nativeCalls.some((entry) => entry.command === "desktop_log_snapshot"));

    fixture.document.getElementById("clear-console")?.click();
    await flush(2);

    assert.ok(fixture.nativeCalls.some((entry) => entry.command === "desktop_log_clear"));
    assert.match(fixture.document.getElementById("console-feed")?.textContent || "", /Console cleared/);
  } finally {
    fixture.cleanup();
  }
});

test("single-provider models replace cached aliases without duplicating the model picker", async () => {
  const id = "qwen3.5:9b";
  const fixture = createFixture({
    modelsResponse: [{ id, name: id, provider: "ollama", is_available: true }],
    cachedCurrentModel: "ollama::" + id,
  });
  try {
    await flush(8);
    const { document } = fixture;
    const options = document.querySelectorAll("#model-menu [data-model]");
    assert.deepEqual([...options].map(option => option.dataset.model), [id]);
    assert.equal(options[0].getAttribute("aria-current"), "true");
    document.getElementById("chat-input").value = "Hello";
    document.getElementById("send-btn").click();
    await flush(6);
    assert.equal(fixture.fetchCalls.find(call => call.path === "/chat/stream").body.model_id, id);
  } finally {
    fixture.cleanup();
  }
});

test("chat canoniza modelos legados decorados antes de chamar o backend", async () => {
  const fixture = createFixture({
    modelsResponse: [
      {
        id: "ollama::dolphin3:8b",
        name: "dolphin3:8b [Ollama]",
        provider: "ollama",
        is_available: true,
      },
    ],
    cachedCurrentModel: "dolphin3:8b [Ollama]",
  });

  try {
    await flush();

    const input = fixture.document.getElementById("chat-input");
    input.value = "Mostre o estado do runtime";
    fixture.document.getElementById("send-btn")?.click();
    await flush(6);

    const streamCall = fixture.fetchCalls.find((entry) => entry.path === "/chat/stream");
    assert.ok(streamCall);
    assert.equal(streamCall.body.model_id, "ollama::dolphin3:8b");
  } finally {
    fixture.cleanup();
  }
});

test("a fresh profile can send a local GGUF immediately, without starting Ollama or changing the agent", async t => {
  const providers = ['llamacpp', 'ollama'].map(provider => ({ provider, phase: 'idle', ready: false }));
  const fixture = createFixture({
    defaultAgentConfig: true,
    healthResponse: () => jsonResponse({ ...healthOk, status: 'idle', provider_ready: false }),
    startupResponse: { phase: 'idle', app_ready: true, providers },
    modelsResponse: [{ id: 'llama::qwen.gguf', name: 'Qwen GGUF', provider: 'llamacpp', is_available: true }],
  });
  t.after(() => fixture.cleanup());
  const { document, fetchCalls } = fixture;
  await flush(8);
  assert.equal(document.getElementById('splash').hidden, true);
  assert.equal(document.getElementById('agent-daemon-status').textContent, 'Online');
  assert.equal(document.getElementById('selected-runtime-status').textContent, 'llama.cpp · On demand');
  assert.equal(document.getElementById('runtime-notice').hidden, true);
  assert.equal(document.getElementById('current-model').textContent, 'Qwen GGUF');
  assert.equal(fetchCalls.filter(call => call.path === '/runtime/startup').length, 1);
  assert.equal(fetchCalls.some(call => call.path.startsWith('/runtime/startup/') ||
    call.path === '/chat/stream' || (call.path === '/agent/config' && call.method === 'POST')), false);
  document.getElementById('chat-input').value = 'Hello';
  document.getElementById('send-btn').click();
  providers[0].phase = 'ready';
  providers[0].ready = true;
  await flush(10);
  assert.deepEqual(fetchCalls.filter(call => call.path.startsWith('/chat')).map(call => call.body.model_id), ['llama::qwen.gguf']);
  assert.equal(document.getElementById('selected-runtime-status').textContent, 'llama.cpp · Ready');
  document.querySelector('.tab[data-panel="agent"]').click();
  document.getElementById('agent-command-input').value = 'Hello';
  document.getElementById('agent-send-btn').click();
  await flush(8);
  assert.equal(fetchCalls.find(call => call.path === '/agent/stream')?.body.provider, 'ollama');
});

test("an explicit Ollama profile cannot resolve to an identically named GGUF", async t => {
  const fixture = createFixture({
    agentConfigResponse: { provider: 'ollama', model_id: 'qwen' },
    startupResponse: { phase: 'idle', app_ready: true, providers: [
      { provider: 'ollama', phase: 'idle', ready: false },
      { provider: 'llamacpp', phase: 'idle', ready: false },
    ] },
    modelsResponse: [
      { id: 'llama::qwen', name: 'qwen', provider: 'llamacpp', is_available: true },
      { id: 'other.gguf', name: 'Other GGUF', provider: 'llamacpp', is_available: true },
    ],
  });
  t.after(() => fixture.cleanup());
  const { document, fetchCalls } = fixture;
  await flush(8);
  document.getElementById('chat-input').value = 'Hello';
  document.getElementById('send-btn').click();
  await flush(8);
  assert.equal(fetchCalls.find(call => call.path === '/chat/stream').body.model_id, 'ollama::qwen');
  document.querySelector('[data-model="other.gguf"]').click();
  assert.equal(document.getElementById('selected-runtime-status').textContent, 'llama.cpp · On demand');
  assert.equal(fetchCalls.some(call => call.path.startsWith('/runtime/startup/')), false);
});

test("connecting Ollama only installs after explicit consent to the reported version, size and destination", async t => {
  const engine = { provider: 'ollama', phase: 'idle', ready: false };
  const startupResponse = { phase: 'idle', app_ready: true, providers: [engine] };
  const fixture = createFixture({ language: 'pt-BR', startupResponse });
  t.after(() => fixture.cleanup());
  const { window, document, fetchCalls } = fixture;
  await flush(8);
  document.querySelector('[data-panel="discover"]').click();
  document.getElementById('tab-engines').click();
  await flush(8);
  const button = action => document.querySelector(`#engine-list [data-provider="ollama"] [data-runtime-action="${action}"]`);
  const requests = () => fetchCalls.filter(call => call.path === '/runtime/startup/retry').map(call => call.body);
  assert.deepEqual(requests(), []);
  assert.equal(button('retry').textContent, 'Conectar Ollama');
  startupResponse.phase = 'install_required';
  Object.assign(engine, { phase: 'install_required', install_version: 'v42', install_size_bytes: 200000000, install_path: 'D:/test/install' });
  button('retry').click();
  await flush(10);
  assert.deepEqual(requests(), [{ provider: 'ollama' }]);
  assert.equal(document.getElementById('agent-daemon-status').textContent, 'Online');
  let question;
  window.confirm = message => { question = message; return false; };
  button('install').click();
  await flush();
  assert.match(question, /Instalar Ollama\?[\s\S]*v42[\s\S]*200.0 MB[\s\S]*D:\/test\/install/);
  assert.equal(requests().length, 1);
  window.confirm = () => true;
  button('install').click();
  await flush(8);
  assert.deepEqual(requests(), [{ provider: 'ollama' }, { provider: 'ollama', install: true }]);
});

test("startup renders real download telemetry and cancellation", async () => {
  const fixture = createFixture({
    startupResponse: {
      phase: "downloading",
      step: "downloading",
      message: "Baixando Ollama",
      progress_percent: 42,
      bytes_downloaded: 420,
      bytes_total: 1000,
      bytes_per_second: 100,
      can_cancel: true,
      app_ready: true,
      degraded: true,
      operation_id: "startup-cancel",
      providers: [
        {
          provider: "ollama",
          phase: "downloading",
          ready: false,
          applicable: true,
          message: "Baixando Ollama",
        },
        {
          provider: "llamacpp",
          phase: "ready",
          ready: true,
          applicable: true,
          message: "llama.cpp pronto",
        },
      ],
      error: null,
    },
  });

  try {
    await flush(8);
    assert.equal(fixture.document.getElementById("startup-progress")?.getAttribute("aria-valuenow"), "42");
    assert.match(fixture.document.getElementById("startup-meta")?.textContent || "", /42%/);
    fixture.document.getElementById("startup-cancel")?.click();
    await flush(3);
    assert.ok(fixture.fetchCalls.some((entry) =>
      entry.path === "/runtime/startup/cancel" && entry.method === "POST" && entry.body.provider === "ollama"
    ));
  } finally {
    fixture.cleanup();
  }
});

test("the daemon stays Online when only the selected backend is unavailable", async () => {
  const fixture = createFixture({
    modelsResponse: [
      { id: "ollama::qwen3.5:9b", name: "Qwen", provider: "ollama", is_available: true },
      { id: "llama::ready.gguf", name: "Ready GGUF", provider: "llamacpp", is_available: true },
    ],
    startupResponse: {
      phase: "ready",
      step: "ready",
      message: "Aplicacao pronta em modo degradado",
      progress_percent: null,
      bytes_downloaded: 0,
      bytes_total: null,
      bytes_per_second: null,
      can_cancel: false,
      app_ready: true,
      degraded: true,
      operation_id: "startup-degraded",
      providers: [
        {
          provider: "ollama",
          phase: "failed",
          ready: false,
          applicable: true,
          message: "GPU nao detectada",
          error: "Ollama iniciou somente em CPU",
        },
        {
          provider: "llamacpp",
          phase: "ready",
          ready: true,
          applicable: true,
          message: "llama.cpp pronto",
        },
        {
          provider: "mlx",
          phase: "unsupported",
          ready: false,
          applicable: false,
          message: "Nao aplicavel",
        },
      ],
      error: "Ollama iniciou somente em CPU",
    },
  });

  try {
    await flush(10);
    const input = fixture.document.getElementById("chat-input");
    input.value = "Ola";
    fixture.document.getElementById("send-btn")?.click();
    await flush(3);
    assert.ok(!fixture.fetchCalls.some((entry) => entry.path === "/chat/stream"));
    assert.match(fixture.document.getElementById("chat-messages")?.textContent || "", /Ollama is not ready/);
    assert.equal(fixture.document.getElementById("agent-daemon-status")?.textContent, "Online");
    assert.equal(fixture.document.getElementById("selected-runtime-status")?.textContent, "Ollama · Not ready");
    assert.match(fixture.document.getElementById("runtime-notice-text")?.textContent || "", /Ollama iniciou somente em CPU/);
    fixture.document.querySelector('[data-model="llama::ready.gguf"]').click();
    assert.equal(fixture.document.getElementById("selected-runtime-status")?.textContent, "llama.cpp · Ready");
    assert.equal(fixture.document.getElementById("runtime-notice").hidden, true);
    input.value = "Ola";
    fixture.document.getElementById("send-btn").click();
    await flush(3);
    assert.equal(fixture.fetchCalls.find(entry => entry.path === "/chat/stream")?.body.model_id, "llama::ready.gguf");
  } finally {
    fixture.cleanup();
  }
});

test("the model picker supports keyboard selection and restores focus", async (t) => {
  const fixture = createFixture();
  t.after(() => fixture.cleanup());
  await flush(10);
  const { window, document } = fixture;
  const trigger = document.getElementById("model-trigger");
  const key = (key, ctrlKey = false) => document.activeElement.dispatchEvent(
    new window.KeyboardEvent("keydown", { key, ctrlKey, bubbles: true })
  );
  key("k", true);
  assert.equal(trigger.getAttribute("aria-expanded"), "true");
  key("ArrowDown");
  assert.equal(document.activeElement, document.querySelector("#model-menu button"));
  key("Escape");
  assert.equal(document.activeElement, trigger);
  assert.equal(trigger.getAttribute("aria-expanded"), "false");
  key("ArrowUp");
  const model = document.activeElement.dataset.model;
  assert.ok(model);
  document.activeElement.click();
  assert.equal(document.querySelector('#model-menu [aria-current="true"]').dataset.model, model);
  assert.equal(trigger.getAttribute("aria-expanded"), "false");
  assert.equal(document.activeElement, trigger);
});

test("shortcuts activate tab listeners and research opens its own chat session", async (t) => {
  const fixture = createFixture({ language: "pt-BR" });
  t.after(() => fixture.cleanup());
  await flush(10);
  const { window, document } = fixture;
  let clicks = 0;
  document.querySelector('[data-panel="historico"]').addEventListener("click", () => clicks++);
  const historyKey = () => document.activeElement.dispatchEvent(
    new window.KeyboardEvent("keydown", { key: "7", bubbles: true })
  );
  document.getElementById("desktop-language").focus();
  historyKey();
  assert.equal(clicks, 0);
  document.getElementById("topbar-brand").focus();
  historyKey();
  assert.equal(clicks, 1);
  document.dispatchEvent(new window.CustomEvent("mlx:open-chat-session", { detail: "sess-2" }));
  await flush(10);
  assert.equal(document.querySelector(".panel.active").id, "panel-chat");
  assert.match(document.getElementById("chat-messages").textContent, /Qual é o próximo passo/);
  document.getElementById("btn-new-chat").click();
  assert.equal(document.querySelector(".welcome-message h1").textContent, "Como posso ajudar hoje?");
  assert.equal(document.activeElement.id, "chat-input");
});

test("global navigation exposes every section and restores keyboard focus after a secondary choice", async () => {
  const fixture = createFixture();
  try {
    await flush();
    const { document, window } = fixture;
    const menu = document.getElementById("more-sections");
    const toggle = document.getElementById("sections-toggle");
    const key = (target, value) => target.dispatchEvent(new window.KeyboardEvent("keydown", { key: value, bubbles: true }));
    assert.equal(document.querySelectorAll(".tab-bar > [data-panel]").length, 5);
    assert.ok(document.querySelector('.tab-bar > [data-panel="engines"]'));
    assert.equal(menu.querySelectorAll("[data-panel]").length, 11);
    for (const id of ["monitor", "notes-tasks"]) {
      assert.ok(menu.querySelector(`[data-panel="${id}"]`));
      assert.ok(document.getElementById("panel-" + id));
    }
    assert.equal(document.querySelector('[data-panel="ai-interaction"], #panel-ai-interaction, #ai-canvas, #ai-input, #ai-send-btn'), null);
    assert.equal(menu.hidden, true);

    toggle.focus();
    key(toggle, "ArrowUp");
    assert.equal(toggle.getAttribute("aria-expanded"), "true");
    assert.equal(document.activeElement.dataset.panel, "settings");
    key(document.activeElement, "ArrowDown");
    assert.equal(document.activeElement.dataset.panel, "console");
    key(document.activeElement, "Escape");
    assert.equal(menu.hidden, true);
    assert.equal(document.activeElement, toggle);

    toggle.click();
    const secondary = menu.querySelector('[data-panel="plugins"]');
    secondary.focus();
    secondary.click();
    assert.ok(document.getElementById("panel-plugins").classList.contains("active"));
    assert.equal(secondary.getAttribute("aria-current"), "page");
    assert.equal(toggle.textContent.trim(), "Plugins");
    assert.equal(document.activeElement, toggle);
    assert.equal(menu.hidden, true);

    toggle.click();
    document.getElementById("model-trigger").focus();
    assert.equal(menu.hidden, true);
    toggle.click();
    document.getElementById("model-trigger").click();
    assert.equal(menu.hidden, true);
    document.querySelector('[data-panel="chat"]').click();
    assert.equal(document.querySelectorAll('.tab-bar [aria-current="page"]').length, 1);
    assert.equal(toggle.textContent.trim(), "More");
  } finally {
    fixture.cleanup();
  }
});

test("number shortcuts preserve section bindings and leave 5 unassigned", async (t) => {
  const fixture = createFixture();
  t.after(() => fixture.cleanup());
  await flush();
  const { document, window } = fixture;
  const shortcuts = ["settings", "chat", "discover", "agent", "workflows", null, "console", "historico", "memoria", "comparar"];
  for (const [number, panel] of shortcuts.entries()) {
    const button = document.querySelector(`.tab-bar [aria-keyshortcuts="${number}"]`);
    assert.equal(button?.dataset.panel ?? null, panel);
    document.getElementById("topbar-brand").focus();
    const current = document.querySelector(".panel.active").id;
    document.activeElement.dispatchEvent(new window.KeyboardEvent("keydown", { key: String(number), bubbles: true }));
    assert.equal(document.querySelector(".panel.active").id, panel ? `panel-${panel}` : current);
  }
  await flush();
});

test("an available engine leaves the desktop usable while Ollama downloads", async () => {
  const fixture = createFixture({
    startupResponse: {
      phase: "downloading", step: "downloading", message: "Retomando Ollama",
      progress_percent: 16, bytes_downloaded: 160, bytes_total: 1000,
      can_cancel: true, app_ready: true, degraded: true,
      providers: [
        {provider: "ollama", phase: "downloading", ready: false, applicable: true},
        {provider: "llamacpp", phase: "ready", ready: true, applicable: true},
      ],
    },
  });
  try {
    await flush(10);
    assert.equal(fixture.document.getElementById("runtime-notice").hidden, false);
    assert.match(fixture.document.getElementById("runtime-notice").textContent, /Preparing local runtimes.*16%/);
    assert.ok(fixture.fetchCalls.some(r => r.path === "/agent/config"));
    assert.equal(fixture.document.getElementById("agent-daemon-status").textContent, "Degraded");
  } finally { fixture.cleanup(); }
});

test("continuing during first preparation opens settings without cancelling the download", async () => {
  const fixture = createFixture({
    useRealTimers: true,
    startupResponse: {
      phase: "downloading", step: "downloading", message: "Baixando Ollama",
      progress_percent: 5, bytes_downloaded: 50, bytes_total: 1000,
      can_cancel: true, app_ready: false, degraded: false,
      providers: [{provider: "ollama", phase: "downloading", ready: false, applicable: true}],
    },
  });
  try {
    await flush(10);
    const open = fixture.document.getElementById("startup-open");
    assert.equal(open.hidden, false);
    open.click();
    await new Promise(resolve => setTimeout(resolve, 700));
    assert.ok(fixture.fetchCalls.some(r => r.path === "/agent/config"));
    assert.equal(fixture.fetchCalls.filter(r => r.path === "/runtime/startup/cancel").length, 0);
    assert.equal(fixture.fetchCalls.filter(r => r.path === "/chat/stream").length, 0);
  } finally { fixture.cleanup(); }
});

test("a failed background runtime exposes retry after the splash is dismissed", async () => {
  const fixture = createFixture({
    startupResponse: {
      phase: "degraded", step: "degraded", app_ready: true, degraded: true,
      providers: [
        {provider: "ollama", phase: "failed", ready: false, applicable: true, error: "Download interrompido; os bytes foram preservados"},
        {provider: "llamacpp", phase: "ready", ready: true, applicable: true},
      ],
    },
  });
  try {
    await flush(10);
    const retry = fixture.document.getElementById("runtime-retry");
    assert.equal(retry.hidden, false);
    assert.match(fixture.document.getElementById("runtime-notice-text").textContent, /bytes foram preservados/);
    retry.click();
    await flush(5);
    assert.deepEqual(fixture.fetchCalls.filter(r => r.path === "/runtime/startup/retry" && r.method === "POST").map(r => r.body), [{ provider: "ollama" }]);
  } finally { fixture.cleanup(); }
});

for (const panel of ['chat', 'agent']) {
  for (const [daemonUrl, local] of [
    ['http://127.0.0.1:11436', true],
    [panel === 'chat' ? 'http://localhost:11436' : 'https://[::1]:11436', true],
    [panel === 'chat' ? 'https://example.invalid' : 'https://127.0.0.1.example.invalid', false],
  ]) test(`${panel} keeps a 4K source private with ${daemonUrl}`, async t => {
    const id = 'ollama::vision';
    const fixture = createFixture({
      daemonUrl,
      modelsResponse: [{ id, name: 'Vision', provider: 'ollama', is_available: true, vision_status: 'ready', vision_tools: true }],
      cachedCurrentModel: id,
      agentConfigResponse: { provider: 'ollama', model_id: 'vision', execution_mode: 'full', approval_mode: 'ask' },
      language: 'pt-BR',
    });
    t.after(fixture.cleanup);
    await flush(12);
    const { window, document, fetchCalls } = fixture;
    const source = new window.File(['4K'], 'screen.png', { type: panel === 'chat' ? '' : 'image/png' });
    const urls = new Map();
    window.URL.createObjectURL = blob => {
      const url = 'blob:' + window.crypto.randomUUID();
      urls.set(url, blob);
      return url;
    };
    window.URL.revokeObjectURL = url => urls.delete(url);
    window.HTMLImageElement.prototype.decode = async function () {
      const full = urls.get(this.src).size === source.size;
      Object.defineProperties(this, {
        naturalWidth: { value: full ? 3840 : 1921 }, naturalHeight: { value: full ? 2160 : 1080 },
      });
    };
    window.HTMLDialogElement.prototype.showModal = function () { this.open = true; };
    window.HTMLDialogElement.prototype.close = function () { this.dispatchEvent(new window.Event('close')); };
    window.HTMLElement.prototype.scrollIntoView = () => {};
    const crops = [];
    window.HTMLCanvasElement.prototype.getContext = () => ({ drawImage: (_, ...coords) => crops.push(coords) });
    window.HTMLCanvasElement.prototype.toBlob = callback => callback(new window.Blob(['region'], { type: 'image/png' }));
    const fetch = window.fetch;
    const ocr = [];
    window.fetch = async (url, options) => {
      if (!url.endsWith('/vision/ocr')) return fetch(url, options);
      ocr.push(options);
      return jsonResponse({ text: 'file01.txt', neural_available: true });
    };
    document.querySelector(`.tab[data-panel="${panel}"]`).click();
    await flush();
    const section = document.getElementById('panel-' + panel);
    const paste = new window.Event('paste', { bubbles: true, cancelable: true });
    Object.defineProperty(paste, 'clipboardData', { value: { files: [source], getData: () => '' } });
    section.querySelector('.composer-editor textarea').dispatchEvent(paste);
    const send = document.getElementById(panel === 'agent' ? 'agent-send-btn' : 'send-btn');
    send.click();
    await flush(8);
    const uploads = () => fetchCalls.filter(call => call.path === '/api/uploads');
    assert.equal(uploads().length, 0);
    const preview = () => section.querySelector('.composer-attachments .attachment-preview');
    const action = name => document.querySelector(`[data-image-action="${name}"]`);
    for (let i = 0; i < 2; i++) {
      preview().click();
      await flush();
      assert.equal(action('ocr').disabled, true);
      assert.equal(action('apply').textContent, 'Usar recorte');
      action('select').click();
      const stage = document.querySelector('.image-stage');
      for (const [key, shiftKey] of [['ArrowDown', false], ['ArrowRight', true]]) {
        stage.dispatchEvent(new window.KeyboardEvent('keydown', { key, shiftKey }));
      }
      action('ocr').click();
      await flush();
      if (!local) {
        assert.equal(ocr.length, 0);
        assert.equal(uploads().length, 0);
        assert.match(document.querySelector('.image-feedback').textContent, /daemon local.*não foi enviada/);
        return;
      }
      assert.equal(ocr[i].redirect, 'error');
      assert.equal(ocr[i].headers['Content-Type'], 'image/png');
      assert.notEqual(ocr[i].body, source);
      assert.equal(document.querySelector('.image-ocr-text').value, 'file01.txt');
      action('apply').click();
      await flush();
      assert.deepEqual(crops.at(-1), [960, 541, 1921, 1080, 0, 0, 1921, 1080]);
      assert.equal(document.activeElement, preview());
      if (!i) {
        preview().click();
        await flush();
        action('restore').click();
        await flush();
      }
    }
    send.click();
    await flush(8);
    assert.equal(uploads().length, 1);
    assert.equal(uploads()[0].body.get('file').name, 'screen-crop.png');
    assert.equal(uploads()[0].body.get('file').type, 'image/png');
  });

  test(`${panel} pastes an image-only message and sends the chosen reasoning level`, async t => {
    const id = 'ollama::vision';
    const fixture = createFixture({
      modelsResponse: [{ id, name: 'Vision', provider: 'ollama', is_available: true,
        vision_status: 'ready', vision_tools: true, reasoning_levels: ['off', 'high'], reasoning_default: 'high' }],
      cachedCurrentModel: id,
      agentConfigResponse: { provider: 'ollama', model_id: 'vision', execution_mode: 'full', approval_mode: 'ask' },
    });
    t.after(fixture.cleanup);
    await flush(12);
    const { window, document, fetchCalls } = fixture;
    document.querySelector(`.tab[data-panel="${panel}"]`).click();
    await flush();
    const section = document.getElementById('panel-' + panel);
    const input = section.querySelector('.composer-editor textarea');
    assert.equal(section.querySelector('.composer-attach').hidden, false);
    const select = document.getElementById(panel === 'agent' ? 'agent-reasoning-effort' : 'reasoning-effort');
    select.value = 'off';
    select.dispatchEvent(new window.Event('change'));
    const paste = new window.Event('paste', { bubbles: true, cancelable: true });
    Object.defineProperty(paste, 'clipboardData', { value: {
      files: [new window.File(['image'], 'capture.png', { type: 'image/png' })], getData: () => '',
    } });
    assert.equal(input.dispatchEvent(paste), false);
    assert.match(section.querySelector('.composer-attachments').textContent, /capture.png/);
    assert.equal(fetchCalls.filter(call => call.path === '/api/uploads').length, 0);
    document.getElementById(panel === 'agent' ? 'agent-send-btn' : 'send-btn').click();
    await flush(8);
    const upload = fetchCalls.find(call => call.path === '/api/uploads');
    const run = fetchCalls.find(call => call.path === '/' + panel + '/stream');
    assert.ok(upload);
    assert.ok(run);
    assert.equal(run.body.attachment_scope, upload.body.get('scope'));
    const message = panel === 'chat' ? run.body.messages.at(-1) : run.body;
    assert.deepEqual(message.attachments, ['upload-1']);
    assert.equal(panel === 'chat' ? message.content : message.message, '');
    assert.equal(panel === 'chat' ? run.body.options.reasoning_effort : run.body.reasoning_effort, 'off');
    assert.equal(section.querySelector('.composer-attachments').hidden, true);
    assert.match(section.querySelector('.user-message .message-attachments').textContent, /capture.png/);
  });
}

test('Agent aborts the current stream and preserves a copyable partial answer', async t => {
  let capturedSignal;
  const fixture = createFixture({ agentStreamHandler: (body, options) => {
    capturedSignal = options.signal;
    const encoder = new TextEncoder();
    let pending = false;
    return {
      ok: true,
      body: { getReader: () => ({
        read() {
          if (!pending) {
            pending = true;
            return Promise.resolve({ value: encoder.encode(JSON.stringify({
              event: 'answer_delta', delta: 'A partial answer.', session_id: body.session_id, run_id: 'active',
            }) + '\n') });
          }
          return new Promise((resolve, reject) => capturedSignal.addEventListener('abort', () => reject(capturedSignal.reason), { once: true }));
        },
        cancel() { return Promise.resolve(); },
      }) },
    };
  } });
  t.after(fixture.cleanup);
  await flush(12);
  const { window, document, fetchCalls } = fixture;
  document.querySelector('.tab[data-panel="agent"]').click();
  await flush();
  document.getElementById('agent-command-input').value = 'Interrupt this.';
  document.getElementById('agent-send-btn').click();
  await flush(8);
  assert.ok(capturedSignal);
  document.dispatchEvent(new window.KeyboardEvent('keydown', { ctrlKey: true, key: '.', bubbles: true }));
  await flush(8);
  assert.equal(capturedSignal.aborted, true);
  assert.equal(fetchCalls.filter(call => call.path === '/agent/run').length, 0);
  assert.equal(document.getElementById('stop-agent').hidden, true);
  const assistant = document.querySelector('#agent-chat-messages .assistant-message');
  assert.match(assistant.textContent, /A partial answer/);
  assert.match(assistant.querySelector('.msg-time').textContent, /Incomplete response/);
  assert.ok(assistant.querySelector('.answer-copy'));
});

test('Agent never repeats a request when an accepted stream has no reader', async t => {
  const fixture = createFixture({ agentStreamHandler: () => ({ ok: true, status: 200, body: null }) });
  t.after(fixture.cleanup);
  await flush(12);
  const { document, fetchCalls } = fixture;
  document.querySelector('.tab[data-panel="agent"]').click();
  await flush();
  document.getElementById('agent-command-input').value = 'Run once.';
  document.getElementById('agent-send-btn').click();
  await flush(8);
  assert.equal(fetchCalls.filter(call => call.path === '/agent/stream').length, 1);
  assert.equal(fetchCalls.filter(call => call.path === '/agent/run').length, 0);
  assert.match(document.getElementById('agent-chat-messages').textContent, /stream ended early/);
});

test('Agent edits and validates the whole OCR batch without approving tools or replacing a draft', async t => {
  const id = 'strata::vision';
  const review = { key: 'session-image-review', plural: true, suggestions: [
    { name: 'lima10.txt', alternate: '<img src=x>', reason: 'ambiguous', image: 0 },
    { name: 'segundo.md', reason: 'small', image: 0 },
  ] };
  const fixture = createFixture({
    language: 'pt-BR',
    modelsResponse: [{ id, name: 'Vision', provider: 'strata', is_available: true, vision_status: 'ready', vision_tools: true }],
    cachedCurrentModel: id,
    agentConfigResponse: { provider: 'strata', model_id: 'vision', execution_mode: 'full', approval_mode: 'ask' },
    agentStreamHandler: body => streamingResponse([
      ...(body.attachments ? [JSON.stringify({ event: 'filename_review', message: JSON.stringify(review) })] : []),
      JSON.stringify({ event: 'answer_delta', delta: 'Confira os nomes.' }),
      JSON.stringify({ event: 'done', status: 'completed', session_id: 'sess-1' }),
    ]),
  });
  t.after(fixture.cleanup);
  const { document, window, fetchCalls } = fixture;
  await flush(12);
  document.querySelector('.tab[data-panel="agent"]').click();
  await flush();
  const input = document.getElementById('agent-command-input');
  input.value = 'Leia os arquivos da foto.';
  const paste = new window.Event('paste', { bubbles: true, cancelable: true });
  Object.defineProperty(paste, 'clipboardData', { value: {
    files: [new window.File(['image'], 'foto.png', { type: 'image/png' })], getData: () => '',
  } });
  input.dispatchEvent(paste);
  document.getElementById('agent-send-btn').click();
  await flush(8);
  const card = document.querySelector('.filename-review');
  assert.ok(card);
  assert.match(card.textContent, /Confira os nomes antes da leitura/);
  assert.match(card.textContent, /<img src=x>/);
  assert.equal(card.querySelector('img'), null);
  const zoom = [...card.querySelectorAll('button')].find(b => b.textContent === 'Ampliar');
  let inspected;
  window.MLXPilotImageInspector.open = options => { inspected = options; };
  zoom.click();
  await flush();
  assert.equal(inspected.name, 'foto.png');
  assert.equal(inspected.replace, undefined);
  const runs = () => fetchCalls.filter(call => call.path === '/agent/stream');
  const first = card.querySelector('input');
  const confirm = card.querySelector('button[type=submit]');
  for (const invalid of ['../file.txt', 'SEGUNDO.md', 'secret.exe', 'a.txt"; run']) {
    first.value = invalid;
    confirm.click();
    assert.match(card.querySelector('[role=status]').textContent, /sem repetição/);
  }
  first.value = 'lima1O.txt';
  input.value = 'Continue este rascunho';
  confirm.click();
  assert.match(card.querySelector('[role=status]').textContent, /rascunho alterado/);
  assert.equal(input.value, 'Continue este rascunho');
  assert.equal(runs().length, 1);
  input.value = '';
  confirm.click();
  await flush(8);
  assert.equal(runs().length, 2);
  assert.equal(runs()[1].body.filename_review, 'session-image-review');
  assert.equal(runs()[1].body.message, 'Leia "lima1O.txt", "segundo.md" com read_file.');
  assert.equal(runs()[1].body.attachments, undefined);
  assert.equal(runs()[1].body.session_id, 'sess-1');
  assert.equal(card.isConnected, false);
  assert.equal(fetchCalls.some(call => call.path === '/agent/approve'), false);
});

test('Filename review limits additions, allows removal and never submits on cancel', async t => {
  const fixture = createFixture();
  t.after(fixture.cleanup);
  await flush(12);
  const { window, document } = fixture;
  const suggestions = Array.from({ length: 24 }, (_, i) => ({ name: 'file' + i + '.md', image: 0 }));
  let submissions = 0;
  window.mountFilenameReview(document.body, { suggestions, plural: true }, [], null, () => { submissions++; }, s => s);
  const card = document.querySelector('.filename-review');
  const button = text => [...card.querySelectorAll('button')].find(b => b.textContent === text);
  assert.equal(button('Add filename').disabled, true);
  button('Remove').click();
  assert.equal(button('Add filename').disabled, false);
  button('Add filename').click();
  assert.equal(button('Add filename').disabled, true);
  assert.equal(card.querySelectorAll('input').length, 24);
  button('Cancel').click();
  assert.equal(card.isConnected, false);
  assert.equal(submissions, 0);
});

test('Agent tool approval waits for an explicit action and sends the scoped decision once', async t => {
  let finish;
  const resolution = new Promise(resolve => { finish = resolve; });
  const fixture = createFixture({
    agentStreamHandler: () => ({
      ok: true,
      body: { getReader: () => {
        let pending = false;
        const frame = payload => ({ value: new TextEncoder().encode(JSON.stringify({ run_id: 'approval-run', ...payload }) + '\n') });
        return {
          async read() {
            if (pending) {
              await resolution;
              return frame({ event: 'done', status: 'completed' });
            }
            pending = true;
            return frame({
              event: 'approval_required',
              approval: { id: 'permission-1', tool_name: 'read_file', description: 'Read fixture', params_summary: '<file>', risk: 'low' },
            });
          },
          cancel: async () => {},
        };
      } },
    }),
    agentApprovalHandler: body => {
      assert.deepEqual(body, { id: 'permission-1', decision: 'allow_once' });
      finish();
      return jsonResponse({ message: 'ok' });
    },
  });
  t.after(fixture.cleanup);
  const { document, fetchCalls } = fixture;
  await flush(12);
  document.querySelector('.tab[data-panel="agent"]').click();
  document.getElementById('agent-command-input').value = 'Please read the fixture.';
  await flush(4);
  document.getElementById('agent-send-btn').click();
  await flush(6);
  const card = document.querySelector('.agent-approval');
  assert.ok(card);
  assert.match(card.textContent, /Read fixture · <file>/);
  assert.equal(card.querySelector('file'), null);
  assert.equal(fetchCalls.filter(call => call.path === '/agent/approve').length, 0);
  const allow = [...card.querySelectorAll('button')].find(button => button.textContent === 'Allow once');
  allow.click();
  allow.click();
  await flush(6);
  assert.equal(fetchCalls.filter(call => call.path === '/agent/approve').length, 1);
  assert.ok([...card.querySelectorAll('button')].every(button => button.disabled));
});
