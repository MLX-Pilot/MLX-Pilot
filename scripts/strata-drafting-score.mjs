// One score per machine/model/context. Only data from an explicit smoke run
// with the same engine generation at both ends can authorize a cache entry.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { measurableGain } from "./inference-score.mjs";

const hash = /^[a-f0-9]{64}$/;
const empty = createHash("sha256").digest("hex");
const positive = n => Number.isFinite(n) && n > 0;
const count = n => Number.isSafeInteger(n) && n > 0;
const modes = ["off", "mtp", "dflash2"];

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

function validateSample(sample, mode, tokens, context) {
  const m = sample?.reported;
  assert(m && m.completion_tokens === tokens && count(m.prompt_tokens) &&
    m.prompt_tokens + tokens <= context, "Truncated or incomparable token counts");
  assert(positive(m.generation_tps) && positive(m.decode_duration_ms) &&
    positive(sample.client_first_output_ms) && positive(sample.client_completion_ms) &&
    sample.client_completion_ms >= sample.client_first_output_ms, "Missing native decode or latency metrics");
  const derived = tokens * 1000 / m.decode_duration_ms;
  assert(Math.abs(derived / m.generation_tps - 1) <= 0.05, "Decode counters inconsistent");
  assert(hash.test(sample.answer_sha256) && sample.answer_sha256 !== empty, "Missing answer hash");
  if (mode === "off") {
    assert([undefined, 0].includes(m.draft_tokens) && [undefined, 0].includes(m.accepted_draft_tokens),
      "Off arm unexpectedly drafted");
  } else {
    assert(count(m.draft_tokens) && Number.isSafeInteger(m.accepted_draft_tokens) &&
      m.accepted_draft_tokens >= 0 && m.accepted_draft_tokens <= m.draft_tokens,
      "Requested drafter did not produce verified drafts");
  }
}

export function score(reports) {
  assert(Array.isArray(reports) && reports.length, "No evidence");
  let identity;
  const groups = new Map();
  for (const report of reports) {
    const { requested_drafting: mode, max_tokens: tokens, strata_context_size: context, repeats } = report;
    assert(report.results?.length === 1 && count(repeats) && repeats >= 3, "Expected one model and at least three repeats");
    const { model_id, strata_start: start, samples, warmup, verified_drafting: end } = report.results[0];
    const d = start?.drafting_decision;
    const p = start?.launch_profile;
    assert(modes.includes(mode) && d?.source === "manual" && d.mode === mode && d.effective === mode &&
      count(d.engine_generation) && end?.engine_generation === d.engine_generation &&
      end.effective === mode && end.fingerprint === d.fingerprint, "Effective engine mode or generation mismatch");
    assert(hash.test(d.fingerprint) && Number.isInteger(context) && context >= 4096 && context <= 131072 &&
      start.context === context && p?.requested_context === context, "Fingerprint or effective context mismatch");
    assert(typeof model_id === "string" && model_id.startsWith("strata::") && start.version &&
      p.family === "qwen4-35b-a3b" && p.variant && p.configured_kv && p.parallel === 1 &&
      typeof p.configured_loop === "boolean" && typeof d.dflash2_candidate === "boolean", "Unknown launch profile");
    const current = { fingerprint: d.fingerprint, context, model_id, version: start.version, variant: p.variant,
      kv: p.configured_kv, ple: p.configured_ple, loop: p.configured_loop, dflash: d.dflash2_candidate, repeats };
    identity ??= current;
    assert.deepEqual(current, identity, "Fingerprint or launch profile mismatch");
    assert(hash.test(report.prompt_sha256) && report.prompt_sha256 !== empty && [512, 2048].includes(tokens), "Invalid workload");
    const key = [tokens, report.prompt_sha256].join("/");
    const group = groups.get(key) ?? new Map();
    assert(!group.has(mode), "Duplicate mode in workload");
    assert(warmup && Array.isArray(samples) && samples.length === repeats, "Incomplete warmup or samples");
    for (const sample of [warmup, ...samples]) {
      validateSample(sample, mode, tokens, context);
      assert(sample.answer_sha256 === warmup.answer_sha256 && sample.reported.prompt_tokens === warmup.reported.prompt_tokens,
        "Output or prompt varies within a workload");
    }
    group.set(mode, {
      tokens, answer: warmup.answer_sha256, prompt: warmup.reported.prompt_tokens,
      decode: median(samples.map(s => s.reported.generation_tps)),
      ttft: median(samples.map(s => s.client_first_output_ms)),
      e2e: median(samples.map(s => s.client_completion_ms)),
    });
    groups.set(key, group);
  }
  const cases = [...groups.values()];
  for (const group of cases) {
    assert(group.has("off") && group.has("mtp"), "Missing off/mtp control");
    assert(group.has("dflash2") === identity.dflash, "Incomplete or incompatible DFlash2 comparison");
    const base = group.get("off");
    for (const arm of group.values()) {
      assert(arm.answer === base.answer && arm.prompt === base.prompt, "Output or prompt mismatch across modes");
    }
  }
  assert([512, 2048].every(n => cases.some(g => g.get("off").tokens === n)), "Require both 512 and 2048 output workloads");

  const ranked = modes.filter(mode => cases[0].has(mode)).map(mode => {
    const comparisons = cases.map(g => {
      const arm = g.get(mode), base = g.get("off");
      return { tokens: arm.tokens, decode_ratio: arm.decode / base.decode,
        ttft_ratio: arm.ttft / base.ttft, e2e_ratio: arm.e2e / base.e2e };
    });
    const mean = key => Math.exp(comparisons.reduce((sum, c) => sum + Math.log(c[key]), 0) / comparisons.length);
    const gain = mean("decode_ratio"), time = mean("e2e_ratio");
    const eligible = mode === "off" || (measurableGain(gain, time) && comparisons.every(c =>
      c.decode_ratio >= 0.97 && c.ttft_ratio <= 1.10 && c.e2e_ratio <= 1.10));
    return { mode, gain, total_speedup: 1 / time, eligible, comparisons };
  }).sort((a, b) => b.total_speedup - a.total_speedup || b.gain - a.gain);
  const winner = ranked.find(r => r.eligible && r.mode !== "off");
  return { fingerprint: identity.fingerprint, mode: winner?.mode ?? "off", ranked };
}
