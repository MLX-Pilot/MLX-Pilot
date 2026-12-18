import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const source = name => readFileSync(new URL("../ui/" + name, import.meta.url), "utf8");
const settle = () => new Promise(resolve => setImmediate(resolve));

async function workspace(t, routes = {}, lang = "en-US") {
  const { window } = new JSDOM(source("index.html"), {
    url: "http://localhost/?lang=" + lang,
    runScripts: "outside-only",
  });
  t.after(() => window.close());
  const { document } = window;
  const requests = [];
  window.fetch = async (url, options = {}) => {
    const { pathname, searchParams } = new URL(url);
    requests.push({ pathname, searchParams, body: options.body && JSON.parse(options.body) });
    return Response.json(routes[pathname] ?? []);
  };
  for (const file of ["locale-catalog.js", "locale.js", "wave1.js", "wave5.js"]) window.eval(source(file));
  await settle();
  const find = selector => document.querySelector(selector);
  const click = async selector => { find(selector).click(); await settle(); };
  return { window, find, click, requests };
}

test("comparison records zero temperature, excludes errors, and keeps blind metrics anonymous", async t => {
  const cmp = { id: "run1", blind: true, prompt: "private question", entries: [
    { label: "A", model_id: "secret-a", provider_id: "local", latency_ms: 81, content: "first answer" },
    { label: "B", model_id: "secret-b", latency_ms: 162, content: "second answer" },
    { label: "C", model_id: "secret-c", latency_ms: 810, error: "secret-c failed" }
  ] };
  const { find, click, requests, window } = await workspace(t, {
    "/models": cmp.entries.map(e => ({ id: e.model_id })),
    "/compare/run": cmp, "/compare/history": [cmp], "/compare/run1": cmp
  });
  await click('[data-panel="comparar"]');
  find("#cmp-prompt").value = cmp.prompt;
  find("#cmp-temp").value = "0";
  for (const input of find("#cmp-models").querySelectorAll("input")) input.checked = true;
  await click("#cmp-run");
  assert.equal(requests.find(r => r.pathname === "/compare/run").body.temperature, 0);
  assert.equal(find("#cmp-result").querySelectorAll(".latency-row").length, 2);
  assert.equal(find('[data-response="A"] i').style.width, "50%");
  assert.doesNotMatch(find("#cmp-result").textContent, /secret-/);
  assert.match(find(".comparison-chart").textContent, /Temperature 0/);
  let captured;
  window.Blob = Blob;
  window.URL.createObjectURL = blob => { captured = blob; return "blob:test"; };
  window.HTMLAnchorElement.prototype.click = () => {};
  await click("#cmp-export");
  assert.doesNotMatch(await captured.text(), /secret-|private question|first answer/);
  await click("#cmp-reveal");
  assert.match(find("#cmp-result").textContent, /secret-a/);
  await click("#cmp-setup summary");
  await click("#cmp-history [data-open]");
  assert.doesNotMatch(find(".comparison-chart").textContent, /Temperature 0/);
  assert.match(find(".comparison-chart").textContent, /not saved/);
});

test("history accepts nested daemon messages, keeps event IDs, and separates measured prefill and decode", async t => {
  const { find, click } = await workspace(t, {
    "/agent/sessions": [{ id: "s", name: "Session", message_count: 1 }],
    "/agent/sessions/s/messages": [{ event_id: 79, message: {
      role: "assistant", content: "Reply <img>", metadata_json: {
        chat_metrics: { prompt_tps: 100, generation_tps: 31, latency_ms: 860, time_to_first_token_ms: -1 }
      }
    }}]
  }, "pt-BR");
  await click('[data-panel="historico"]');
  await click("#hist-list .title");
  assert.equal(find('[data-eid="79"] .mcontent').textContent, "Reply <img>");
  assert.equal(find('[data-edit="79"]').textContent, "Editar");
  assert.match(find(".history-metrics").textContent, /Processamento do prompt100 tok\/s.*Geração31 tok\/s/);
  assert.doesNotMatch(find(".history-metrics").textContent, /-1/);
});

test("memory search preserves pin state and exposes only scores returned by the daemon", async t => {
  const { find, click, window } = await workspace(t, {
    "/agent/memory": [{ id: "pinned", title: "Saved", pin_state: "pinned" }],
    "/agent/memory/search": [
      { id: "pinned", title: "Saved", preview: "excerpt", semantic: true, score: 16 },
      { id: "other", title: "Other", preview: "excerpt" }
    ],
    "/agent/memory/pinned": { content: "Full record" }
  });
  await click('[data-panel="memoria"]');
  assert.equal(find(".memory-score"), null);
  find("#mem-search").value = "saved";
  find("#mem-search").dispatchEvent(new window.Event("input"));
  await click("#mem-pinned");
  assert.equal(find("#mem-list").querySelectorAll(".wave1-card").length, 1);
  assert.equal(find("#mem-list [data-pin]").getAttribute("aria-pressed"), "true");
  assert.match(find(".memory-score").textContent, /Semantic match.*16/);
  await click("#mem-list .memory-expand");
  assert.equal(find("#mem-list .preview").textContent, "Full record");
});

test("hardware uses available RAM only and retrieves profiles for the selected model", async t => {
  const hardware = { platform: "linux", cpu_name: "CPU", cpu_cores: 8, is_cpu_only: true,
    gpus: [], gpu_count: 0, total_vram_gb: 0, primary_backend: "cpu", ram_gb: 16, available_ram_gb: 4 };
  const model = { name: "Local", id: "x/y", architecture: "llama", params_b: 7, context_length: 4096 };
  const { find, click, requests } = await workspace(t, {
    "/api/hwfit/system": hardware, "/api/hwfit/models": { hardware, models: [{
      model, fit_level: "good", estimated_vram_gb: 3.5, estimated_tps: 14, estimated_ctx: 4096, composite_score: 79
    }] }
  });
  await click('[data-panel="hardware"]');
  assert.equal(find(".ram-gauge b").textContent, "25%");
  assert.doesNotMatch(find("#hw-cards").textContent, /GB VRAM/);
  await click("#hw-fit-only");
  assert.equal(requests.at(-1).searchParams.get("fit_only"), "true");
  await click("#hw-model-table-body button");
  assert.equal(requests.at(-1).searchParams.get("model_id"), "x/y");
  assert.equal(find(".hw-profile-row").hidden, false);
});

test("research library opens a report without hiding the viewer and sends the returned chat session", async t => {
  const { window, find, click } = await workspace(t, {
    "/api/research/library": [{ id: "report", query: "Project", status: "done" }],
    "/api/research/spinoff/report": { session_id: "chat-1" }
  });
  let session;
  window.document.addEventListener("mlx:open-chat-session", e => { session = e.detail; });
  await click('[data-panel="research"]');
  await click("[data-report]");
  assert.notEqual(find("#research-report-viewer").parentElement.style.display, "none");
  await click("#btn-report-spinoff");
  assert.equal(session, "chat-1");
  await click("#btn-report-back");
  assert.equal(find("#research-report-viewer").style.display, "none");
});

test("Portuguese insight keys exist and translated templates preserve placeholders", async t => {
  const { window } = await workspace(t, {}, "pt-BR");
  for (const n of [1, 5]) {
    const catalog = window.MLXPilotLocaleCatalog["wave" + n];
    const pattern = /wave[15]Text\('((?:[^'\\]|\\.)*)'\)/g;
    for (const [, raw] of source("wave" + n + ".js").matchAll(pattern)) {
      const key = raw.replaceAll("\\'", "'");
      assert.ok(Object.hasOwn(catalog.text, key), key);
    }
    for (const [original, translated] of Object.entries(catalog.templates)) {
      assert.equal(translated.length, JSON.parse(original).length, original);
    }
  }
});
