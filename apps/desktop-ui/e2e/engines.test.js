import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM, VirtualConsole } from "jsdom";

const read = file => readFileSync(new URL("../ui/" + file, import.meta.url), "utf8");
const html = read("index.html");
const payload = '<img id="engine-injection" src=x onerror="alert(1)">';
const file = "Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf";
const first = "strata::q3/" + file;
const second = "strata::other/" + file;
const hardware = {
  profile: {
    platform: "windows", cpu_name: "Test CPU " + payload, cpu_cores: 6,
    ram_gb: 32, available_ram_gb: 19, primary_backend: "cuda",
    gpus: [{ name: "RTX 5070", vram_gb: 12, backend: "cuda", index: 0 }],
  },
  arch: "x86_64", cpu_threads: 12, simd: ["AVX2"], driver: "621.01",
  compute_capability: "12.0", free_vram_mib: 9216, pcie_width: 16, pcie_generation: 4,
};
function inventory(history = []) {
  return {
    kit: true, hardware, history,
    models: [
      { id: first, name: file, compatible: true },
      { id: second, name: "Second model", compatible: true },
      { id: "strata::other.gguf", name: payload, compatible: false },
    ],
    runtime: { phase: "stopped", version: "v0.2.37" },
  };
}

const preview = {
  hardware, blocked: null, active: null, previous: null, revision: 0,
  info: { architecture: "qwen4exp", quantization: "Q3_K", layers: 40, experts: 256, top_k: 8, q3_layers: [0, 1] },
  memory: { gpu_expert_mib: 4096, ram_expert_mib: 6144, file_expert_mib: 2048, kv_mib: 42, bottleneck: "pcie" },
  reference: { args: ["--prefill", "1024", "--vram-reserve-mib", "1024"], drafting: "mtp", context: 4096, parallel: 1 },
};

function run(state) {
  const trial = name => ({
    name, startup_ms: 1000, trace: { down: 1024, mismatches: 0 },
    memory: { rss_mib: 4096, vram_mib: 8192, min_free_mib: 6144 },
    groups: { short: { n: 5, decode: 73.5, prefill: 320, total: 1500, ttft: 125 }, quality: { correct: 7, graded: 8 } },
  });
  return {
    id: "run-1", state, model: first, started: "2026-12-18 18:30:00", elapsed: 45,
    spec: { model: first, suite: "probe", minutes: 60 },
    trials: ["A1", "B1", "C1"].map(trial),
    comparisons: [{ base: "A1", candidate: "C1", score: { speedup: 1, eligible: false, reasons: ["gain-below-5pct"] } }],
  };
}

const flush = () => new Promise(resolve => setImmediate(resolve));

async function fixture(t, history, kit = true) {
  const dom = new JSDOM(html, {
    url: "http://localhost/?lang=pt-BR", runScripts: "outside-only",
    virtualConsole: new VirtualConsole(), pretendToBeVisual: true,
  });
  const { window } = dom;
  t.after(() => window.close());
  const { document } = window;
  const errors = [];
  window.addEventListener("error", e => errors.push(e.message));
  t.after(() => assert.deepEqual(errors, []));
  window.TextEncoder = TextEncoder;
  window.TextDecoder = TextDecoder;
  window.HTMLCanvasElement.prototype.getContext = () => null;
  window.requestAnimationFrame = () => 1;
  window.__MLX_PILOT_DAEMON_URL__ = "http://127.0.0.1:11436";
  window.fetch = async url => {
    const path = new URL(url, window.location.href).pathname;
    const data = {
      "/health": { status: "ok", provider: "auto", provider_ready: true, degraded: false },
      "/runtime/startup": { phase: "ready", app_ready: true, providers: [] },
      "/config": {}, "/models": [], "/sessions": [], "/environment": { variables: [] },
      "/runtime/strata": { phase: "stopped" },
    }[path] ?? [];
    return { url: String(url), ok: true, status: 200, text: async () => JSON.stringify(data), json: async () => data };
  };

  const state = { inventory: { ...inventory(history), kit }, preview: { ...preview }, status: null };
  const requests = [];
  window.__TAURI__ = { core: { async invoke(command, args) {
    if (command === "desktop_runtime_info") return { daemon_url: window.__MLX_PILOT_DAEMON_URL__, embedded_daemon_enabled: true };
    if (command !== "engine_request") return null;
    const req = structuredClone(args.request);
    requests.push(req);
    switch (req.action) {
      case "inventory": return structuredClone(state.inventory);
      case "omlx_plan": return state.memory(req.options);
      case "preview": {
        const result = { ...structuredClone(state.preview), model: req.model };
        result.drafting = req.suite === "drafting";
        result.runtime_profile = req.suite === "runtime";
        if (req.suite === "extended" || result.drafting) result.reference.context = 8192;
        return result;
      }
      case "set_drafting":
        state.preview.draft_active = req.id;
        return { revision: ++state.preview.draft_revision, active: req.id };
      case "status": return structuredClone(state.status);
      case "build":
        state.status = { id: "job-1", status: "running", progress: {
          percent: 37, elapsed: 18, phase: "CUDA", message: "Kernel Q3_K",
          recent: [{ phase: "CUDA", message: payload, elapsed: 18, percent: 37 }],
        } };
        return { id: "job-1" };
      case "cancel":
        state.status = { ...state.status, status: "cancelled" };
        return { cancelling: true };
      case "apply":
      case "restore":
      case "reset":
        state.preview.active = req.id ?? null;
        return { revision: ++state.preview.revision, active: state.preview.active };
      default: throw new Error("Unexpected engine request " + req.action);
    }
  } } };
  for (const name of ["locale-catalog.js", "locale.js", "image-inspector.js", "filename-review.js", "engines.js", "app.js"]) {
    window.eval(read(name));
  }
  const el = id => document.getElementById("engines-" + id);
  const tab = name => document.querySelector(`.tab-bar > [data-panel="${name}"]`);
  async function change(id, value) {
    const control = el(id);
    control.value = value;
    assert.equal(control.value, value);
    control.dispatchEvent(new window.Event("change", { bubbles: true }));
    await flush();
  }
  const mutations = () => requests.filter(r => !["inventory", "preview", "status"].includes(r.action));
  await flush();
  assert.deepEqual(requests, []);
  assert.ok(tab("chat").classList.contains("active"));
  tab("engines").click();
  await flush();
  return { document, window, state, requests, mutations, el, tab, change };
}

test("Runtime calibration uses a 4K preview and starts only on click without a CUDA kit", async t => {
  const { el, change, requests, mutations } = await fixture(t, [run("recommended")], false);
  assert.equal(el("suite").value, "runtime");
  assert.match(el("runtime").textContent, /v0\.2\.37/);
  assert.match(el("reference").textContent, /4096/);
  assert.ok(el("build-note").hidden && !el("runtime-note").hidden);
  assert.match(el("runtime-note").textContent, /sem compilar/);
  assert.equal(el("apply").disabled, true, "old kernel still requires the kit");
  await change("suite", "full");
  assert.equal(el("build").disabled, true);
  await change("suite", "runtime");
  assert.deepEqual(requests.at(-1), { action: "preview", model: first, suite: "runtime" });
  assert.equal(el("build").disabled, false);
  assert.match(el("build").textContent, /Calibrar Strata/);
  assert.deepEqual(mutations(), []);
  el("build").click();
  await flush();
  assert.deepEqual(mutations(), [{ action: "build", spec: {
    model: first, suite: "runtime", minutes: 120, min_ram_mib: 1024, max_vram_mib: null,
  } }]);
});

test("Runtime history shows paired timings, settings and time saved before manual apply and restore", async t => {
  const report = run("recommended");
  const profile = { prefill: "4096", reserve: 1024, tuning: {
    pcie_pct: 55, spec: 4, min_p_pct: 65, adapt_fetch: 2, w8a8: false, cpu_share_max: 1024,
  } };
  report.spec.suite = "runtime";
  report.plan = { manifest: { profile, context: 4096 } };
  report.trials.pop();
  report.trials[0].first_request = { ttft: 123, total: 543 };
  report.trials[0].trace = { resident_gib: 7.3, full_arena: false, cache_slots: 4329, file_reads: 0 };
  report.skipped = [{ reason: "memory" }];
  report.trials[1].mode = { profile };
  report.comparisons = [
    { base: "base", candidate: "probe", score: { speedup: 1, total_speedup: 1, reasons: ["no-measurable-gain", "rp-0"] } },
    { base: "A1", candidate: "B1", score: { speedup: 1.01, total_speedup: 1.25, reasons: [] } },
  ];
  const { el, mutations } = await fixture(t, [report], false);
  const text = el("results").textContent;
  for (const label of ["Perfil candidato", "MTP 4", "min-p 65%", "PCIe 55%", "W8A8 Não", "ADAPT_FETCH 2",
    "CPU_SHARE_MAX", "Rodada 1", "Primeiro token (ms)", "Sem ganho mensurável", "Compra e estoque",
    "pelo menos 2%", "+1%", "-20%", "Primeiro pedido e repetição", "Perfis ignorados por falta de memória",
    "Transferência de especialistas", "Leituras do arquivo", "7,3"]) {
    assert.ok(text.includes(label), label);
  }
  assert.match(el("apply").textContent, /Aplicar perfil/);
  assert.deepEqual(mutations(), []);
  el("apply").click();
  await flush();
  assert.equal(el("apply").disabled, true);
  el("restore").click();
  await flush();
  assert.deepEqual(mutations(), [
    { action: "apply", id: report.id, model: first, revision: 0 },
    { action: "restore", model: first, revision: 1 },
  ]);
});

test("Drafting is independent from CUDA compilation and requires a measured choice and a separate click", async t => {
  const report = run("recommended");
  report.spec.suite = "drafting";
  report.drafting = { winner: "mtp", dflash2_candidate: false };
  report.trials = ["off", "mtp"].map(name => ({name, groups: {novo: {decode: 25}, extenso: {decode: 52}}}));
  const { el, state, mutations, change } = await fixture(t, [report]);
  state.inventory.kit = false;
  state.preview.draft_revision = 0;
  await change("suite", "drafting");
  assert.equal(el("build").disabled, false);
  assert.match(el("build").textContent, /Comparar drafting/);
  assert.match(el("results").textContent, /DFlash2/);
  assert.ok(el("apply").disabled);
  assert.deepEqual(mutations(), []);
  el("draft-apply").click();
  await flush();
  assert.deepEqual(mutations()[0], {action: "set_drafting", model: first, revision: 0, id: report.id});
  el("draft-reset").click();
  await flush();
  assert.deepEqual(mutations()[1], {action: "set_drafting", model: first, revision: 1, id: null});
  await change("suite", "extended");
  assert.equal(el("build").disabled, true);
});

test("Engines is a primary tab and inventory, model selection and refresh are passive", async t => {
  const { document, el, tab, requests, mutations, change, state } = await fixture(t);
  assert.ok(tab("agent"));
  assert.match(tab("engines").textContent, /Motores de inferência/i);
  assert.equal(tab("engines").getAttribute("aria-current"), "page");
  assert.ok(document.querySelector("#panel-engines.active"));
  assert.match(el("hardware").textContent, /RTX 5070/);
  assert.match(el("reference").textContent, /1024/);
  assert.equal(el("model").value, first);
  assert.equal(el("build").disabled, false);
  await change("suite", "extended");
  assert.match(el("reference").textContent, /8192/);
  await change("suite", "full");
  assert.match(el("reference").textContent, /4096/);
  assert.equal(mutations().length, 0);
  await change("model", second);
  assert.deepEqual(requests.filter(r => r.action === "preview").at(-1), { action: "preview", model: second });
  await change("model", "strata::other.gguf");
  assert.equal(el("build").disabled, true);
  assert.ok(!requests.some(r => r.model === "strata::other.gguf"));
  await change("model", first);
  el("refresh").click();
  await flush();
  state.preview.blocked = payload;
  el("refresh").click();
  await flush();
  assert.equal(el("build").disabled, true);
  assert.equal(document.querySelector("#engine-injection"), null);
  tab("agent").click();
  assert.equal(tab("agent").getAttribute("aria-current"), "page");
  tab("chat").click();
  assert.ok(document.querySelector("#panel-chat.active"));
  assert.deepEqual(mutations(), []);
});

test("A build requires a click, survives navigation, and can be cancelled by job ID", async t => {
  const { document, el, tab, mutations, change } = await fixture(t);
  await change("minutes", "0");
  el("build").click();
  await flush();
  assert.deepEqual(mutations(), []);
  await change("suite", "full");
  await change("minutes", "120");
  await change("min-ram", "2048");
  await change("max-vram", "11264");
  assert.deepEqual(mutations(), []);
  el("build").click();
  el("build").click();
  await flush();
  const request = { action: "build", spec: {
    model: first, suite: "full", minutes: 120, min_ram_mib: 2048, max_vram_mib: 11264,
  } };
  assert.deepEqual(mutations(), [request]);
  assert.equal(el("build").disabled, true);
  tab("chat").click();
  await flush();
  assert.deepEqual(mutations(), [request]);
  tab("engines").click();
  await flush();
  assert.match(el("phase").textContent, /CUDA/);
  assert.equal(el("progress").value, 37);
  assert.match(el("elapsed").textContent, /18/);
  assert.match(el("log").textContent, /engine-injection/);
  assert.equal(document.querySelector("#engine-injection"), null);
  assert.equal(el("cancel").disabled, false);
  el("cancel").click();
  await flush();
  assert.deepEqual(mutations(), [request, { action: "cancel", id: "job-1" }]);
});

test("Polling a completed run with no gain opens its history without applying anything", async t => {
  const { el, mutations, state, window } = await fixture(t);
  const schedule = window.setTimeout.bind(window);
  let poll;
  window.setTimeout = (callback, delay, ...args) => {
    if (delay !== 1500) return schedule(callback, delay, ...args);
    poll = callback;
    return 0;
  };
  el("build").click();
  await flush();
  assert.equal(typeof poll, "function");
  state.status = { id: "job-1", status: "done", result: { state: "no_gain" } };
  state.inventory.history = [{ ...run("no_gain"), id: "job-1" }];
  await poll();
  assert.equal(el("run").value, "job-1");
  assert.match(el("history").textContent, /sem ganho/i);
  assert.match(el("results").textContent, /73[.,]5/);
  assert.match(el("results").textContent, /Ganho inferior a 5%/);
  assert.doesNotMatch(el("results").textContent, /NaN|undefined|—%|pelo menos 2%/);
  assert.ok(el("apply").disabled || el("apply").hidden);
  el("apply").click();
  await flush();
  assert.deepEqual(mutations().map(r => r.action), ["build"]);
});

test("Applying and restoring use separate clicks with the corresponding binding revision", async t => {
  const recommended = run("recommended");
  recommended.comparisons[0].score = { eligible: true, speedup: 1.07, reasons: [] };
  const { el, mutations } = await fixture(t, [recommended]);
  assert.equal(el("apply").disabled, false);
  assert.deepEqual(mutations(), []);
  el("apply").click();
  await flush();
  const apply = { action: "apply", id: "run-1", model: first, revision: 0 };
  assert.deepEqual(mutations(), [apply]);
  assert.equal(el("restore").disabled, false);
  el("restore").click();
  await flush();
  assert.deepEqual(mutations(), [apply, { action: "restore", model: first, revision: 1 }]);
});

test("Engine controls fit the desktop viewport at 900 and 1280 pixels", async t => {
  const { chromium } = await import("playwright");
  const channel = existsSync(chromium.executablePath()) ? "chromium"
    : existsSync("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe") ? "msedge" : null;
  if (!channel) return t.skip("Requires local Chromium or Edge for layout measurement");
  const browser = await chromium.launch({ channel, headless: true, args: ["--disable-gpu"] });
  t.after(() => browser.close());
  const page = await browser.newPage();
  await page.route("**/*", route => route.abort());
  await page.setContent(html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "").replace(/<link\b[^>]*>/gi, ""));
  for (const [, file] of html.matchAll(/<link rel="stylesheet" href="([^"]+)"/g)) {
    await page.addStyleTag({ content: read(file) });
  }
  for (const script of ["locale-catalog.js", "locale.js", "engines.js"]) {
    await page.addScriptTag({ content: read(script) });
  }
  await page.evaluate(async ({ inventory, preview }) => {
    document.getElementById("splash").remove();
    document.getElementById("app").className = "app";
    document.querySelectorAll(".panel").forEach(panel => panel.classList.toggle("active", panel.id === "panel-engines"));
    await window.openEngines(async (_, { request }) => {
      if (request.action === "inventory") return inventory;
      if (request.action === "preview") return { ...preview, model: request.model };
      if (request.action === "status") return null;
      throw new Error("Unexpected mutation");
    });
  }, { inventory: inventory([run("no_gain")]), preview });
  await page.waitForSelector("#engines-build:enabled", { timeout: 5000 });
  for (const width of [900, 1280]) {
    await page.setViewportSize({ width, height: 768 });
    for (const target of ['.tab-bar > [data-panel="engines"]', "#engines-model", "#engines-build"]) {
      const box = await page.locator(target).boundingBox();
      assert.ok(box && box.width > 0 && box.x >= 0 && box.x + box.width <= width + 1,
        target + " does not fit " + width + "px");
    }
    const overflow = await page.locator("#panel-engines").evaluate(panel => panel.scrollWidth - panel.clientWidth);
    assert.ok(overflow <= 1, "Engine panel overflows by " + overflow + "px at " + width + "px");
  }
});

test("Native oMLX preview stays opt-in, exports preferences and drops a stale budget", async t => {
  const { el, state, requests, change } = await fixture(t, []);
  assert.ok(el("omlx").hidden);
  state.inventory.omlx_preview = true;
  el("refresh").click();
  await flush();
  assert.equal(el("omlx").hidden, false);
  assert.equal(requests.some(r => r.action === "omlx_plan"), false);
  await change("omlx-bits", "4");
  await change("omlx-context", "8192");
  await change("omlx-chunk", "128");
  await change("omlx-slots", "192");
  await change("omlx-kv", "8");
  const reference = { resident_slots: 192, kv_bits: 8, chunk_bytes: 128 << 20,
    estimated_peak_bytes: 16 * 2 ** 30, resident_bytes: 14 * 2 ** 30, kv_bytes: 115 << 20 };
  state.memory = () => ({ plan: {action:"defer", reason:"insufficient_headroom", budget_bytes: 9 * 2 ** 30}, reference });
  el("omlx-check").click();
  await flush();
  assert.deepEqual(requests.at(-1), {action:"omlx_plan", options: {
    bits:4, context:8192, chunk_mib:128, resident_slots:192, kv_bits:8, allow_kv8:false
  }});
  assert.match(el("omlx-result").textContent, /Carga adiada.*Memória insuficiente/);
  assert.equal(el("omlx-result").querySelector("code"), null);
  state.memory = () => ({plan:{...reference,action:"load",reason:"expert_offload",budget_bytes:17 * 2 ** 30}});
  el("omlx-check").click();
  await flush();
  const command = el("omlx-result").querySelector("code").textContent;
  assert.match(command, /--omlx-plan .*mxq-auto-bit4-kv8:q53:/);
  assert.doesNotMatch(command, /budget|peak|sample/);
  assert.match(el("omlx-result").textContent, /192 \/ 256.*128 MiB/);
  let resolve;
  state.memory = () => new Promise(done => {resolve = done;});
  el("omlx-check").click();
  await change("omlx-slots", "204");
  resolve({plan: reference});
  await flush();
  assert.equal(el("omlx-result").textContent, "");
  const count = requests.length;
  await change("omlx-slots", "7");
  el("omlx-check").click();
  await flush();
  assert.equal(requests.length, count);
});

test("Strata displays missing observations and a real arena above its plan separately", async t => {
  const { el, state } = await fixture(t, []);
  const profile = { metal_expert_cache: {budget_bytes: 64 << 20, arena_floor_bytes: 3010461696, estimated_kv_bytes: 40 << 20} };
  state.inventory.runtime.launch_profile = profile;
  el("refresh").click();
  await flush();
  assert.match(el("runtime").textContent, /Não verificado/);
  profile.metal_observed = {state:"degraded",engine_planned_arena_gb:1.8,arena_gb:3.01,
    arena_status:"over_plan",system:{swap_growth_bytes:768 << 20}};
  el("refresh").click();
  await flush();
  assert.match(el("runtime").textContent, /comprometida.*1,8 GB.*Acima do plano.*768 MiB/);
});
