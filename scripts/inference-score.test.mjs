import assert from "node:assert/strict";
import { test } from "node:test";
import { describe, sampling, schema, suiteHash } from "./inference-run.mjs";
import { analyze, compare } from "./inference-score.mjs";
import { workloads } from "./inference-workloads.mjs";

function fixture() {
  const sha = "0".repeat(64);
  return ["A", "B", "B", "A"].map((engine, i) => ({
    schema, suite_sha256: suiteHash, sampling: { ...sampling },
    run_id: String(i), started_at: new Date(i * 2000).toISOString(), finished_at: new Date(i * 2000 + 1000).toISOString(),
    environment: { machine: "local", host_sha256: sha, platform: "os", os: "v", arch: "arch", cpu: "cpu", ram_bytes: 8192, node: "22" },
    model: { quant: "4bit", context: 4096, artifacts: [{ sha256: sha, bytes: 1234 }] },
    runtime: { engine, protocol: engine === "A" ? "daemon" : "openai", model_id_sha256: sha },
    collectors: { pid: i + 1, gpu: 0 },
    memory: { samples: 100, interval_ms: 400, min_free_mib: 3, peak_rss_mib: 100, peak_vram_mib: 100, errors: [] },
    samples: workloads().map(task => {
      const speed = task.kind === "speed";
      return {
        ...describe(task), ok: true, answer_sha256: sha, first_output_ms: 5, ttft_ms: 10,
        total_ms: engine === "A" ? 1280 : 1024, thinking: false, finish_reason: speed ? "length" : "stop",
        reported: { prompt_tokens: 40, completion_tokens: speed ? task.cap : 4, cached_prompt_tokens: task.group === "repeat" ? 30 : 0 },
      };
    }),
  }));
}
const group = (r, name) => r.samples.filter(row => row.group === name);

test("use visible TTFT, median and nearest-rank p95, keep native and end-to-end rates separate", () => {
  const [r] = fixture();
  for (const [i, row] of group(r, "short").entries()) {
    row.total_ms = [1300, 2000, 1280, 1270, 1220][i];
    Object.assign(row.reported, { generation_tps: 160, decode_duration_ms: 800 });
  }
  const { groups, issues } = analyze(r);
  assert.deepEqual(issues, []);
  assert.equal(groups.repeat.cached, 3);
  assert.deepEqual(groups.short.ttft_ms, { median: 10, p95: 10 });
  assert.deepEqual(groups.short.total_ms, { median: 1280, p95: 2000 });
  assert.equal(groups.short.e2e_tps.median, 100);
  assert.equal(groups.short.generation_tps.median, 160);
  assert.equal(groups.long.generation_tps, null);
  assert.deepEqual(analyze(r).control_issues, []);
  assert.deepEqual(analyze(r).failed_cases, []);
  delete group(r, "short")[1].reported.completion_tokens;
  assert.equal(analyze(r).groups.short.e2e_tps, null);
});

test("A B is screening only, A B B A requires independent wins on the same weights and machine", () => {
  const reports = fixture();
  assert.equal(compare(reports.slice(0, 2)).status, "needs-confirmation");
  for (const row of reports[1].samples.filter(x => ["diagnostic", "repeat", "warmup"].includes(x.kind))) {
    row.total_ms = 50000;
    row.reported.cached_prompt_tokens = 10;
  }
  const result = compare(reports);
  assert.equal(result.status, "approved");
  assert.deepEqual(result.pairs.map(p => p.speedup), [1.25, 1.25]);
  for (const r of group(reports[2], "short")) r.total_ms = 1400;
  const retry = compare(reports);
  assert.equal(retry.status, "rejected");
  assert.deepEqual(retry.pairs[1].reasons, ["short/throughput"]);
});

test("a 2% time saving wins even without native decode measurements", () => {
  const reports = fixture();
  const b = reports[1];
  for (const row of b.samples) {
    row.total_ms = 1280 * 0.98;
    row.ttft_ms = 11;
  }
  b.memory.peak_rss_mib = 110;
  assert.equal(compare(reports).status, "approved");
  for (const row of group(b, "long")) row.total_ms += 10;
  assert.deepEqual(compare(reports).pairs[0].reasons, ["no-measurable-gain"]);
});

test("native decode can justify a gain and caps regressions in each workload", () => {
  const reports = fixture();
  for (const r of reports) {
    for (const row of r.samples.filter(s => s.kind === "speed")) {
      row.total_ms = 1280;
      row.reported.generation_tps = r.runtime.engine === "A" ? 100 : 102;
    }
  }
  assert.equal(compare(reports).status, "approved");
  for (const row of group(reports[1], "long")) {
    row.reported.generation_tps = 96;
    row.total_ms = 1024;
  }
  assert.deepEqual(compare(reports).pairs[0].reasons, ["long/decode"]);
});

test("every earlier success matters, even at the same aggregate quality", () => {
  const reports = fixture();
  group(reports[0], "quality")[1].ok = false;
  group(reports[1], "quality")[0].ok = false;
  group(reports[1], "quality")[0].answer_sha256 = "1".repeat(64);
  const decision = compare(reports);
  assert.equal(decision.status, "rejected");
  assert.deepEqual(decision.pairs[0].reasons, ["quality-1/lost"]);
  assert.deepEqual(decision.pairs[0].changed_answers, ["quality-1"]);
});

test("quality floors include complete JSON and each task family, even without lost answers", () => {
  for (const [name, failures] of Object.entries({ quality: 3, code: 2, conversation: 2, reasoning: 2, documents: 2, json: 1 })) {
    const reports = fixture();
    for (const report of reports.slice(0, 2)) {
      for (const row of group(report, name).slice(0, failures)) row.ok = false;
    }
    assert.deepEqual(compare(reports).pairs[0].reasons, [name + "/quality"]);
  }
});

test("a length finish never earns a point, even if the payload happens to parse", () => {
  const reports = fixture();
  const json = group(reports[1], "json")[0];
  json.finish_reason = "length";
  json.reported.completion_tokens = json.cap;
  const result = compare(reports);
  assert.equal(result.runs[1].groups.json.correct, 2);
  assert(result.pairs[0].reasons.includes("json-1/truncated"));
});

test("memory and per-group latency regressions cannot be compensated by throughput", () => {
  const reports = fixture();
  const b = reports[1];
  for (const row of group(b, "documents")) row.ttft_ms = 12;
  for (const row of group(b, "code")) row.total_ms = 1600;
  b.memory.peak_rss_mib = 111;
  b.memory.peak_vram_mib = 120;
  const decision = compare(reports);
  assert.equal(decision.status, "rejected");
  assert.deepEqual(decision.pairs[0].reasons.toSorted(), ["code/total", "documents/ttft", "peak_rss_mib", "peak_vram_mib"]);
});

test("incomparable evidence never produces a winner", () => {
  for (const change of [
    r => { r.environment.machine = "elsewhere"; },
    r => { r.model.artifacts[0].sha256 = "2".repeat(64); },
    r => { r.model.quant = "other"; },
    r => { r.model.context *= 2; },
    r => { r.runtime.engine = "C"; },
    r => { r.started_at = new Date(0).toISOString(); },
    r => { r.run_id = "0"; },
    r => { r.collectors.gpu = 1; },
    r => { r.memory.peak_rss_mib = null; },
    r => { r.memory.errors.push("failed"); },
    (r, row) => { row.reported.cached_prompt_tokens = 1; },
    (r, row) => { delete row.reported.cached_prompt_tokens; },
    (r, row) => { row.reported.completion_tokens--; },
    (r, row) => { row.reported.total_tokens = 2; },
    (r, row) => { row.reported.prompt_tokens++; },
    (r, row) => { row.reported.prompt_tokens = 4096; },
    (r, row) => { row.reported.generation_tps = 200; row.reported.decode_duration_ms = 20; },
    (r, row) => { row.thinking = true; },
    (r, row) => { row.finish_reason = null; },
  ]) {
    const reports = fixture();
    change(reports[2], group(reports[2], "short")[0]);
    const result = compare(reports);
    assert.equal(result.status, "inconclusive", String(change));
    assert(result.issues.length);
    assert(!result.pairs);
  }
  const reports = fixture();
  for (const row of group(reports[0], "json")) row.ok = false;
  assert.equal(compare(reports).status, "inconclusive");
  assert.deepEqual(analyze(reports[0]).control_issues, ["json/empty-baseline"]);
  assert.deepEqual(analyze(reports[0]).failed_cases, ["json-1", "json-2", "json-3"]);
});

test("malformed files, reordered or missing prompts and invalid clocks are rejected", () => {
  for (const change of [
    r => { r.samples.pop(); }, r => { r.schema = "old"; }, r => { r.suite_sha256 = "x"; },
    r => { r.sampling.temperature = 1; }, r => { r.samples[4].ok = 1; },
    r => { r.samples.reverse(); }, r => { r.samples[5].prompt_sha256 = "x"; },
    r => { r.samples[0].ttft_ms = -1; }, r => { r.samples[1].total_ms = 3; },
    r => { r.samples[2].answer_sha256 = ""; },
  ]) {
    const reports = fixture();
    change(reports[3]);
    assert.throws(() => compare(reports), assert.AssertionError);
  }
  assert.throws(() => compare(fixture().slice(0, 3)), /Expected A B/);
});
