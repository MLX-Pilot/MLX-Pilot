import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const script = name => readFileSync(new URL("../ui/" + name, import.meta.url), "utf8");
const when = "2026-12-16T14:04:00Z";

function setup(t) {
  const dom = new JSDOM('<section id="panel-monitor"></section>', {
    url: "http://localhost/?lang=pt-BR", runScripts: "outside-only",
  });
  const { window } = dom;
  t.after(() => { window.closeMonitor(); window.close(); });
  window.eval(script("locale.js"));
  window.eval(script("monitor.js"));
  const summary = {
    run_id: "turn", label: "<img src=x onerror=alert(1)>", started_at: when,
    status: "running", can_cancel: true, metrics: { elapsed_ms: 1000, tokens_total: 42, tool_calls: 1 },
  };
  const snapshot = {
    ...summary,
    phases: [{ name: "main", progress: 0, agents: [summary] }],
    events: [{ kind: "started", seq: 1, ts: when }],
  };
  const requests = [];
  const api = async (path, options) => {
    requests.push({ path, method: options.method });
    if (path === "/agent/orchestration") {
      return { runs: [summary], metrics: { total_tokens: 42, total_tool_calls: 1, active_runs: 1, active_elapsed_ms: 1000 } };
    }
    if (path.endsWith("/cancel")) return;
    return snapshot;
  };
  return { window, api, requests, snapshot, document: window.document };
}

test("Monitor appends live events once, escapes external labels and closes its stream", async t => {
  const { window, document, api, requests } = setup(t);
  let stream;
  window.EventSource = class extends window.EventTarget {
    constructor(url) { super(); stream = this; this.url = url; }
    close() { this.closed = true; }
  };
  await window.openMonitor(api, "http://127.0.0.1:11435");
  assert.equal(stream.url, "http://127.0.0.1:11435/agent/orchestration/turn/stream?after=1");
  assert.equal(document.querySelector("img"), null);
  assert.match(document.querySelector("footer").textContent, /Tokens de entrada estimados42/);
  const first = document.querySelector(".monitor-feed li");
  for (let i = 0; i < 2; i++) {
    const data = JSON.stringify({ seq: 2, ts: when, kind: "tool_call", tool: "read_file", text: "private" });
    stream.dispatchEvent(new window.MessageEvent("activity", { data }));
  }
  assert.equal(document.querySelectorAll(".monitor-feed li").length, 2);
  assert.equal(first, document.querySelector(".monitor-feed li"));
  assert.match(document.querySelector(".monitor-feed").textContent, /read_file/);
  assert.doesNotMatch(document.body.textContent, /private/);
  document.querySelector(".monitor-cancel").click();
  assert.deepEqual(requests.at(-1), { path: "/agent/orchestration/turn/cancel", method: "POST" });
  window.closeMonitor();
  assert.equal(stream.closed, true);
});

test("Monitor polls without EventSource and ignores late results after closing", async t => {
  const { window, document, api, snapshot } = setup(t);
  let tick;
  window.setTimeout = callback => { tick = callback; return 1; };
  await window.openMonitor(api, "http://localhost");
  snapshot.events.push({ kind: "completed", seq: 2, ts: when });
  snapshot.status = "completed";
  snapshot.can_cancel = false;
  await tick();
  assert.equal(document.querySelector(".monitor-cancel").hidden, true);
  assert.equal(document.querySelectorAll(".monitor-feed li").length, 2);
  const pending = window.openMonitor(api, "http://localhost");
  window.closeMonitor();
  await pending;
  assert.equal(document.querySelectorAll(".monitor-feed li").length, 0);
});
