import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { validateMemory } from "./inference-memory.mjs";
import { describe, sampling, schema, suiteHash } from "./inference-run.mjs";
import { workloads } from "./inference-workloads.mjs";

const plan = workloads().map(describe);
const empty = createHash("sha256").digest("hex");
const hash = s => typeof s === "string" && /^[0-9a-f]{64}$/.test(s) && s !== empty;
const nonempty = s => typeof s === "string" && s.trim().length > 0;
const positive = n => Number.isFinite(n) && n > 0;
const count = n => Number.isSafeInteger(n) && n > 0;
const graded = row => ["quality", "task"].includes(row.kind);
const assessed = row => graded(row) || row.kind === "speed";
const truncated = row => row.finish_reason === "length" || row.reported.completion_tokens === row.cap;
const correct = row => row.ok && !truncated(row);
const floors = { quality: 6, json: 3, reasoning: 2, code: 2, conversation: 2, documents: 2 };

// Never rank a partial group or estimate native decode speed from stream chunks.
function stats(values) {
  if (!values.every(Number.isFinite)) return null;
  const xs = values.toSorted((a, b) => a - b);
  const mid = Math.floor(xs.length / 2);
  return {
    median: xs.length % 2 ? xs[mid] : (xs[mid - 1] + xs[mid]) / 2,
    p95: xs[Math.ceil(0.95 * xs.length) - 1],
  };
}

function summarize(rows) {
  return {
    n: rows.length, correct: graded(rows[0]) ? rows.filter(correct).length : null,
    at_limit: rows.filter(truncated).length,
    cached: rows.filter(r => r.reported.cached_prompt_tokens > 0).length,
    unknown_cache: rows.filter(r => r.reported.cached_prompt_tokens == null).length,
    ttft_ms: stats(rows.map(r => r.ttft_ms)),
    total_ms: stats(rows.map(r => r.total_ms)),
    prompt_tokens: stats(rows.map(r => r.reported.prompt_tokens)),
    completion_tokens: stats(rows.map(r => r.reported.completion_tokens)),
    prefill_tps: stats(rows.map(r => r.reported.prompt_tps)),
    generation_tps: stats(rows.map(r => r.reported.generation_tps)),
    e2e_tps: stats(rows.map(r => count(r.reported.completion_tokens)
      ? r.reported.completion_tokens * 1000 / r.total_ms : null)),
  };
}

function validateReport(report) {
  const { environment: env, runtime, model, samples } = report;
  assert(report.schema === schema && report.suite_sha256 === suiteHash &&
    isDeepStrictEqual(report.sampling, sampling), "Incompatible benchmark protocol or suite");
  assert(nonempty(report.run_id) && Date.parse(report.started_at) < Date.parse(report.finished_at), "Invalid run identity or time");
  assert(hash(env.host_sha256) && count(env.ram_bytes) &&
    [env.machine, env.platform, env.os, env.arch, env.cpu, env.node].every(nonempty), "Missing machine identity");
  assert(nonempty(runtime.engine) && ["daemon", "openai"].includes(runtime.protocol) &&
    hash(runtime.model_id_sha256), "Missing engine identity");
  assert(nonempty(model.quant) && count(model.context) && model.context >= 4096 &&
    Array.isArray(model.artifacts) && model.artifacts.length &&
    model.artifacts.every(a => hash(a.sha256) && count(a.bytes)), "Missing model identity");
  assert(Array.isArray(samples) && samples.length === plan.length, "Incomplete corpus");
  for (const [i, row] of samples.entries()) {
    const task = plan[i];
    assert(Object.keys(task).every(k => task[k] === row[k]), "Wrong workload or order at " + task.id);
    assert(hash(row.answer_sha256) && typeof row.ok === "boolean" && typeof row.thinking === "boolean" &&
      positive(row.first_output_ms) && row.first_output_ms <= row.ttft_ms && positive(row.ttft_ms) &&
      row.ttft_ms <= row.total_ms && positive(row.total_ms) && row.reported &&
      (row.finish_reason === null || nonempty(row.finish_reason)), "Invalid evidence at " + task.id);
  }
}

// An under-instrumented server still gets a diagnostic report. The comparison
// fails closed on absent cache counters, short speed tests and unknown usage.
export function analyze(report) {
  validateReport(report);
  const issues = [];
  try { validateMemory(report.memory, report.collectors); }
  catch (error) { issues.push(error.message); }
  for (const row of report.samples.filter(assessed)) {
    const { prompt_tokens: prompt, completion_tokens: tokens, cached_prompt_tokens: cached,
      generation_tps: rate, decode_duration_ms: ms } = row.reported;
    const issue = reason => issues.push(row.id + "/" + reason);
    if (!count(prompt) || !count(tokens) || tokens > row.cap || prompt + row.cap > report.model.context) issue("tokens");
    if (row.reported.total_tokens != null && row.reported.total_tokens !== prompt + tokens) issue("total-tokens");
    if (cached !== 0) issue(cached == null ? "cache-unknown" : "cache");
    if (row.thinking) issue("thinking");
    if (row.kind === "speed" && (tokens !== row.cap || !row.ok)) issue("short-output");
    if (![null, "stop", "length"].includes(row.finish_reason) ||
      (row.finish_reason === null && report.runtime.protocol === "openai") ||
      (row.finish_reason === "length" && tokens !== row.cap)) issue("finish");
    if (rate != null && (!positive(rate) || (ms != null && tokens >= 128 &&
        (!positive(ms) || Math.abs(1000 * tokens / ms / rate - 1) > 0.05)))) issue("decode");
  }
  const groups = Object.fromEntries(Object.entries(Object.groupBy(report.samples, r => r.group))
    .map(([key, rows]) => [key, summarize(rows)]));
  const control_issues = Object.keys(floors).filter(group => !groups[group].correct)
    .map(group => group + "/empty-baseline");
  const failed_cases = report.samples.filter(r => graded(r) && !correct(r)).map(r => r.id);
  return { groups, issues, control_issues, failed_cases };
}

// Candidate/baseline geometric means. Native decode is optional on portable servers.
export function measurableGain(decode, time) {
  return time <= 0.98 + Number.EPSILON ||
    (decode >= 1.02 - Number.EPSILON && time <= 1.03 + Number.EPSILON);
}

function pair(a, b, base, candidate) {
  const reasons = [];
  const ratios = {};
  const peaks = {};
  const changed_answers = [];
  for (const [i, row] of a.samples.entries()) {
    if (!assessed(row)) continue;
    const next = b.samples[i];
    if (row.answer_sha256 !== next.answer_sha256) changed_answers.push(row.id);
    if (graded(row) && truncated(next)) reasons.push(row.id + "/truncated");
    if (graded(row) && correct(row) && !correct(next)) reasons.push(row.id + "/lost");
  }
  for (const group of ["short", "long", ...Object.keys(floors)]) {
    const x = base.groups[group], y = candidate.groups[group];
    const r = ratios[group] = {};
    for (const key of ["e2e_tps", "generation_tps", "ttft_ms", "total_ms"]) {
      r[key] = x[key] && y[key] ? y[key].median / x[key].median : null;
    }
    if (r.ttft_ms > 1.10) reasons.push(group + "/ttft");
    if (r.total_ms > 1.10) reasons.push(group + "/total");
    if (group in floors) {
      if (y.correct < floors[group]) reasons.push(group + "/quality");
    } else {
      if (r.e2e_tps < 0.97) reasons.push(group + "/throughput");
      if (r.generation_tps != null && r.generation_tps < 0.97) reasons.push(group + "/decode");
    }
  }
  const speedup = Math.sqrt(ratios.short.e2e_tps * ratios.long.e2e_tps);
  for (const key of ["peak_rss_mib", "peak_vram_mib"]) {
    if (a.memory[key] === null) continue;
    peaks[key] = b.memory[key] / a.memory[key];
    if (peaks[key] > 1.10) reasons.push(key);
  }
  const generation_speedup = ratios.short.generation_tps && ratios.long.generation_tps
    ? Math.sqrt(ratios.short.generation_tps * ratios.long.generation_tps) : null;
  const time = Math.sqrt(ratios.short.total_ms * ratios.long.total_ms);
  if (!measurableGain(generation_speedup, time)) reasons.push("no-measurable-gain");
  return { speedup, generation_speedup, total_speedup: 1 / time, ratios, peaks, changed_answers, reasons };
}

// Chronological A B [B A]. Each pair has to win separately, even when pooled
// results would pass. Recompute from raw samples, never trust saved summaries.
export function compare(reports) {
  assert([2, 4].includes(reports.length), "Expected A B or A B B A");
  const summaries = reports.map(analyze);
  const [a, b, confirm, control] = reports;
  const issues = [];
  if (new Set(reports.map(r => r.run_id)).size !== reports.length) issues.push("duplicate-run");
  if (a.runtime.engine === b.runtime.engine) issues.push("same-engine-label");
  for (const [i, report] of reports.entries()) {
    const issue = reason => issues.push((i + 1) + "/" + reason);
    summaries[i].issues.forEach(issue);
    if (i && Date.parse(report.started_at) < Date.parse(reports[i - 1].finished_at)) issue("run-order");
    for (const key of ["environment", "model"]) {
      if (!isDeepStrictEqual(report[key], a[key])) issue(key);
    }
    if (!isDeepStrictEqual(report.runtime, (i === 0 || i === 3 ? a : b).runtime)) issue("runtime");
    if (report.collectors?.gpu !== a.collectors?.gpu ||
      (report.collectors?.pid != null) !== (a.collectors?.pid != null)) issue("memory-scope");
    for (const [j, row] of report.samples.entries()) {
      if (assessed(row) && row.reported.prompt_tokens !== a.samples[j].reported.prompt_tokens) issue(row.id + "/prompt");
    }
  }
  for (const i of control ? [0, 3] : [0]) {
    for (const reason of summaries[i].control_issues) issues.push((i + 1) + "/" + reason);
  }
  const runs = reports.map(({ samples, ...metadata }, i) => ({ ...metadata, ...summaries[i] }));
  if (issues.length) return { status: "inconclusive", issues, runs };
  const pairs = [pair(a, b, summaries[0], summaries[1])];
  if (control) pairs.push(pair(control, confirm, summaries[3], summaries[2]));
  const status = pairs.some(p => p.reasons.length) ? "rejected" : control ? "approved" : "needs-confirmation";
  return { status, pairs, issues, runs };
}
