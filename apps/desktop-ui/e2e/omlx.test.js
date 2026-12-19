import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM, VirtualConsole } from "jsdom";

const ui = file => readFileSync(new URL("../ui/" + file, import.meta.url), "utf8");
const alias = "local/Qwen4:perfil";
const id = "omlx::" + alias;
const flush = async () => {
  for (let n = 0; n < 4; n++) await new Promise(resolve => setImmediate(resolve));
};

async function desktop(t, enabled = false) {
  const { window } = new JSDOM(ui("index.html"), {
    url: "http://localhost/", runScripts: "outside-only", virtualConsole: new VirtualConsole(),
  });
  t.after(() => window.close());
  const daemon = "http://127.0.0.1:11436";
  window.__MLX_PILOT_DAEMON_URL__ = daemon;
  window.localStorage.setItem("mlxPilotLanguage", "pt-BR");
  window.requestAnimationFrame = () => 1;
  window.TextDecoder = TextDecoder;
  window.HTMLCanvasElement.prototype.getContext = () => ({});
  const calls = [];
  const server = { ids: [alias], offline: false, rejectSave: false };
  let config = { omlx_enabled: enabled, omlx_base_url: "http://127.0.0.1:8000/v1", models_dir: "models" };
  let agent = {
    provider: "mlx", model_id: alias, provider_profiles: [{ id: "local", provider: "mlx", model_id: alias }],
  };
  window.fetch = async (url, options = {}) => {
    const path = new URL(url).pathname;
    const body = options.body && JSON.parse(options.body);
    calls.push({ url, path, body });
    if (path === "/health") return { status: 200, url, text: async () => JSON.stringify({
      status: "ok", provider: "auto", provider_ready: true, degraded: false,
    }) };
    if (path === "/runtime/startup") return Response.json({
      ready: true, app_ready: true, phase: "ready", providers: [{provider: "mlx", phase: "unsupported"}],
    });
    if (path === "/config") {
      if (body && server.rejectSave) return Response.json({ error: "save failed" }, { status: 400 });
      if (body) config = { ...body, omlx_base_url: body.omlx_base_url.replace("localhost", "127.0.0.1").replace(/\/$/, "") };
      return Response.json({ ...config, agent });
    }
    if (path === "/runtime/omlx") return server.offline
      ? Response.json({ error: "sensitive diagnostic" }, { status: 503 })
      : Response.json({ enabled: config.omlx_enabled, models: server.ids });
    if (path === "/models") return Response.json([
      { id: "mlx::" + alias, name: alias + " [MLX]", provider: "mlx", is_available: true },
      ...(config.omlx_enabled && !server.offline ? server.ids.map(name => ({
        id: "omlx::" + name, name: name + " [oMLX]", provider: "omlx", is_available: true, agent_tool_mode: "unknown",
      })) : []),
    ]);
    if (path === "/agent/config") {
      if (body) agent = body;
      return Response.json(agent);
    }
    if (path === "/agent/sessions" && body) return Response.json({ id: "test" });
    if (path === "/chat/stream" || path === "/agent/stream") {
      return new Response('{"event":"answer_delta","delta":"OK"}\n{"event":"done","status":"completed"}\n');
    }
    return Response.json([]);
  };
  for (const file of ["locale-catalog.js", "locale.js", "image-inspector.js", "filename-review.js", "app.js"]) {
    window.eval(ui(file));
  }
  await flush();
  const $ = selector => window.document.querySelector(selector);
  const edit = value => {
    $("#set-omlx-url").value = value;
    $("#set-omlx-url").dispatchEvent(new window.Event("input"));
  };
  const click = async selector => { $(selector).click(); await flush(); };
  t.after(() => assert.ok(calls.every(call => new URL(call.url).origin === daemon)));
  return { $, server, edit, calls, click };
}

test("oMLX is opt-in, validates the saved endpoint and tests only on request", async t => {
  const { $, server, edit, calls, click } = await desktop(t);
  const checks = () => calls.filter(c => c.path === "/runtime/omlx");
  const writes = () => calls.filter(c => c.path === "/config" && c.body);
  assert.equal($("#set-omlx-enabled").checked, false);
  assert.equal($("#test-omlx").disabled, true);
  assert.equal($("#test-omlx").textContent, "Testar conexão");
  await click("#set-omlx-enabled");
  for (const bad of ["https://127.0.0.1:8000/v1", "http://example.com:8000/v1", "http://127.0.0.1:0/v1",
    "http://127.0.0.1:65536/v1", "http://user:pass@127.0.0.1:80/v1", "http://localhost:8080/v1?key=x"]) {
    edit(bad);
    await click("#save-settings-btn");
    assert.match($("#omlx-status").textContent, /HTTP local/);
  }
  assert.equal(writes().length, 0);
  edit("http://localhost:8081/v1/");
  server.rejectSave = true;
  await click("#save-settings-btn");
  assert.equal($("#test-omlx").disabled, true);
  server.rejectSave = false;
  await click("#save-settings-btn");
  assert.equal(writes().at(-1).body.models_dir, "models");
  assert.equal($("#set-omlx-url").value, "http://127.0.0.1:8081/v1");
  assert.equal(checks().length, 0);
  assert.ok($('[data-model="' + id + '"]'));
  await click("#test-omlx");
  assert.equal(checks().length, 1);
  assert.match($("#omlx-status").textContent, /Modelos disponíveis · 1/);
  server.ids = [];
  await click("#test-omlx");
  assert.match($("#omlx-status").textContent, /Nenhum modelo/);
  edit("http://[::1]:8000/v1");
  assert.equal($("#test-omlx").disabled, true);
  await click("#save-settings-btn");
  server.offline = true;
  await click("#test-omlx");
  assert.match($("#omlx-status").textContent, /Não foi possível conectar/);
  assert.doesNotMatch($("#omlx-status").textContent, /sensitive/);
});

test("oMLX and MLX stay separate when aliases overlap in Chat and Agent", async t => {
  const { $, calls, click } = await desktop(t, true);
  const row = $('[data-act="chat"][data-id="' + id + '"]').closest("article");
  assert.equal(row.querySelector(".installed-name").textContent, alias);
  assert.ok(row.querySelector(".installed-meta").textContent.includes("oMLX"));
  assert.equal(row.querySelector('[data-act="del"], .model-backend-panel'), null);
  assert.ok($('[data-act="del"][data-id="mlx::' + alias + '"]'));
  const select = '[data-model="' + id + '"]';
  await click(select);
  assert.ok($("#airllm-toggle").hidden);
  $("#chat-input").value = "Olá";
  await click("#send-btn");
  assert.equal(calls.find(c => c.path === "/chat/stream")?.body.model_id, id);
  await click('.tab[data-panel="agent"]');
  await click(select);
  const saved = () => calls.filter(c => c.path === "/agent/config" && c.body);
  assert.equal(saved().at(-1)?.body.provider, "omlx");
  assert.equal(saved().at(-1)?.body.model_id, alias);
  $("#agent-command-input").value = "Explique";
  await click("#agent-send-btn");
  const run = calls.find(c => c.path === "/agent/stream")?.body;
  assert.equal(run?.provider, "omlx");
  assert.equal(run.model_id, id);
  await click("#set-omlx-enabled");
  await click("#save-settings-btn");
  const updated = calls.find(c => c.path === "/config" && c.body).body;
  assert.equal(updated.agent.provider, "omlx");
  assert.equal(updated.agent.model_id, alias);
  assert.equal($(select), null);
  assert.equal(saved().length, 1);
  assert.equal($("#test-omlx").disabled, true);
  $("#agent-command-input").value = "Não reencaminhar";
  await click("#agent-send-btn");
  assert.equal(calls.filter(c => c.path === "/agent/stream").length, 1);
});
