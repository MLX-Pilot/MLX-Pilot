#!/usr/bin/env node
import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { lstat, mkdir, readdir, readFile, realpath, rename, unlink, writeFile } from "node:fs/promises";
import { freemem } from "node:os";
import { basename, join, relative, resolve, toNamespacedPath } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { measurableGain } from "./inference-score.mjs";
import { defaultPrompt, measureChat, parseDaemon, request } from "./strata-hardware-smoke.mjs";
import { probe, profilePrompts } from "./strata-profile-probe.mjs";

const usage = "node scripts/strata-profile-bench.mjs --data MLX-Pilot-Data --model RELATIVE.gguf --output NEW_DIR [--daemon http://127.0.0.1:11435] [--apply | --warmup short|reference|adaptive]";
function median(values) {
  const sorted = values.toSorted((a, b) => a - b);
  const mid = Math.floor(values.length / 2);
  return values.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}
const json = obj => JSON.stringify(obj, null, 2) + "\n";
const hash = data => createHash("sha256").update(data).digest("hex");

// Compare the same three long prompts in consecutive passes. A slow plateau
// counts as stable too. No measured request participates in the stopping rule.
async function prefillProbe(daemon, model, policy, signal) {
  const prompts = profilePrompts().filter(p => p.group === "long");
  const warmup = [], samples = [], counts = new Map();
  const report = { policy, stop: "fixed", warmup, samples, median: null, issues: [] };
  async function sample(rows, text, cap) {
    signal?.throwIfAborted();
    const row = { prompt_sha256: hash(text), cap, started_at: new Date().toISOString(), free_ram_bytes: freemem(), thinking: false };
    Object.assign(row, await measureChat(daemon, model, text, cap, undefined, {
      signal, precise: true, redactErrors: true,
      onEvent(event) { if (event.event === "thinking_delta" && event.delta) row.thinking = true; },
    }));
    rows.push(row);
    const { prompt_tokens: n, completion_tokens: tokens, cached_prompt_tokens: cache,
      prompt_tps: rate, prefill_duration_ms: ms, generation_tps: decode } = row.reported;
    const issue = reason => report.issues.push((rows === warmup ? "warmup" : "sample") + "-" + rows.length + "/" + reason);
    if (cache !== 0) issue(cache == null ? "cache-unknown" : "cache");
    if (!Number.isSafeInteger(n) || n <= 0 || n + cap > 4096 || (cap === 128 && n < 2048) ||
      !Number.isSafeInteger(tokens) || tokens !== cap || (counts.has(text) && counts.get(text) !== n)) issue("tokens");
    counts.set(text, n);
    if (row.thinking) issue("thinking");
    if (!(rate > 0 && ms > 0 && decode > 0 && Math.abs(n * 1000 / ms / rate - 1) <= 0.05)) issue("native-timing");
    if (report.issues.length) report.stop = "invalid";
    else row.prefill_tps = n * 1000 / ms;
    return report.stop !== "invalid";
  }
  if (!await sample(warmup, defaultPrompt, 48)) return report;
  for (let pass = 0; policy !== "short" && pass < 4; pass++) {
    for (const { text, cap } of prompts) if (!await sample(warmup, text, cap)) return report;
    if (policy !== "adaptive") continue;
    const rates = warmup.slice(1).map(r => r.prefill_tps);
    const n = prompts.length;
    if (pass && rates.slice(-n).every((rate, i) => {
      const previous = rates[rates.length - 2 * n + i];
      return Math.max(rate, previous) <= 1.05 * Math.min(rate, previous);
    })) {
      report.stop = "stable";
      break;
    }
    report.stop = "limit";
  }
  for (let pass = 0; pass < 4; pass++) {
    for (const { text, cap } of prompts) if (!await sample(samples, text, cap)) return report;
  }
  if (report.stop === "limit") report.issues.push("warmup-not-stable");
  report.median = {
    prefill_tps: median(samples.map(r => r.prefill_tps)),
    prefill_ms: median(samples.map(r => r.reported.prefill_duration_ms)),
    decode_tps: median(samples.map(r => r.reported.generation_tps)),
    first_output_ms: median(samples.map(r => r.client_first_output_ms)),
    first_answer_ms: median(samples.map(r => r.client_first_answer_ms)),
    total_ms: median(samples.map(r => r.client_completion_ms)),
  };
  return report;
}

// Keep numeric evidence only. The engine log can contain paths and model text.
function prefillTrace(log, report) {
  const number = pattern => {
    const match = pattern.exec(log);
    return match ? Number(match[1]) : null;
  };
  const reads = [...log.matchAll(/since the start RAM \d+ blobs, files (\d+) blobs ([\d.]+) MB read/g)];
  const fused = log.indexOf("strata: prompt experts on the fused int8 kernels");
  const trace = {
    cuda_registered: /expert arena: cudaHostRegister .* ok/.test(log),
    arena_gib: number(/strata generate: loaded ([\d.]+) GiB at /),
    expert_load_gib_s: number(/strata generate: loaded [\d.]+ GiB at ([\d.]+) GiB\/s/),
    resident_gib: number(/resident RAM mode: ([\d.]+) GiB/),
    expert_slots: number(/expert cache (\d+) slots,/),
    free_vram_mib: number(/(\d+) MiB of VRAM free with everything loaded/),
    gemm_warmup_ms: number(/warmed the .* GEMM libraries on GPU \d+ in (\d+) ms/),
    window_warmup_ms: number(/window warm-up: .*?, total (\d+) ms/),
    fused_layers: number(/run (\d+) of \d+ layers on the fused kernels/),
    fused_request: fused < 0 ? null : 1 + [...log.slice(0, fused).matchAll(/strata serve: prompt \d+ tokens/g)].length,
    adaptive_fetch: number(/strata serve: STRATA_ADAPT_FETCH=(\d+):/),
    w8a8_observed: log.includes("W8A8 INT8 Tensor Core path active"),
    pcie_fractions: [...log.matchAll(/CpuMoeMissPool: .*pcie_frac[= ]([\d.]+)/g)].map(m => Number(m[1])),
    cache_hit_pct: [...log.matchAll(/decode expert cache hit rate: ([\d.]+)%/g)].map(m => Number(m[1])),
    cumulative_file_reads: reads.map(m => ({ blobs: Number(m[1]), mb: Number(m[2]) })),
  };
  if (!trace.cuda_registered || trace.arena_gib !== 11.77 || trace.resident_gib ||
      log.includes("experts via mmap")) report.issues.push("full-arena-unverified");
  if (trace.cumulative_file_reads.some(r => r.blobs || r.mb) || /[1-9]\d* blob reads from the file/.test(log))
    report.issues.push("expert-file-reads");
  if (new Set(trace.pcie_fractions).size > 1) report.issues.push("pcie-changed");
  if (trace.cache_hit_pct.length !== report.warmup.length + report.samples.length) report.issues.push("log-count-mismatch");
  return trace;
}

// Only prompt chunking and reserved VRAM vary. Keep the other user flags intact.
export function profileWith(profile, prefill, reserve) {
  assert([256, 512, 1024, 4096, "auto"].includes(prefill) && [1024, 1536].includes(reserve));
  const args = [...(profile.user_args ?? [])];
  assert(Array.isArray(profile.user_args ?? []) && args.every(x => typeof x === "string"));
  for (const [flag, value] of [["--prefill", prefill], ["--vram-reserve-mib", reserve]]) {
    const index = args.indexOf(flag);
    assert(!args.some(s => s.startsWith(flag + "=")) && index === args.lastIndexOf(flag), "Ambiguous engine flag");
    if (index === -1) args.push(flag, String(value));
    else {
      assert(/^(auto|[0-9]+)$/.test(args[index + 1]), "Unexpected engine flag value");
      args[index + 1] = String(value);
    }
  }
  return { ...profile, user_args: args };
}

export function compare(base, run) {
  const reasons = [];
  let ratio = 1, time = 1;
  for (const [group, count] of Object.entries({ short: 5, long: 3, quality: 8 })) {
    const a = base[group], b = run[group];
    assert(a.length === count && b.length === count);
    for (const [i, sample] of b.entries()) {
      assert.equal(sample.prompt, a[i].prompt, "Different input token counts");
      assert(sample.cached === 0 && a[i].cached === 0, "Cached trial");
      if (group === "quality") {
        assert(typeof sample.ok === "boolean" && typeof a[i].ok === "boolean");
        if (a[i].ok && !sample.ok) reasons.push("quality-" + i);
      } else {
        assert(sample.tokens === 128 && a[i].tokens === 128, "Truncated benchmark");
      }
    }
    if (group === "quality") continue;
    for (const metric of ["decode", "ttft", "total"]) {
      const value = rows => median(rows.map(r => {
        assert(Number.isFinite(r[metric]) && r[metric] > 0, "Bad benchmark metric");
        return r[metric];
      }));
      const change = value(b) / value(a);
      if (metric === "decode") ratio *= change;
      if (metric === "total") time *= change;
      if (metric === "decode" ? change < 0.97 : change > 1.10) reasons.push(group + "-" + metric);
    }
  }
  if (!base.quality.some(q => q.ok)) reasons.push("no-quality-baseline");
  const speedup = Math.sqrt(ratio), timeRatio = Math.sqrt(time);
  if (!measurableGain(speedup, timeRatio)) reasons.push("no-measurable-gain");
  return { speedup, total_speedup: 1 / timeRatio, reasons };
}

async function replace(path, expected, next) {
  const temp = path + "." + randomUUID() + ".tmp";
  await writeFile(temp, next, { flag: "wx", mode: 0o600 });
  try {
    assert(await readFile(path, "utf8") === expected, "Profile changed during calibration");
    await rename(temp, path);
  } catch (error) {
    await unlink(temp);
    throw error;
  }
}

// A manual profile is copied into the daemon's temporary directory at startup.
// Restore the exact original as soon as setup returns, even if loading fails.
export async function withProfile(path, original, trial, start) {
  const next = json(trial);
  await replace(path, original, next);
  try { return await start(); }
  finally { await replace(path, next, original); }
}

export async function calibrate(args, signal) {
  const { values: v } = parseArgs({ args, options: {
    data: { type: "string" }, model: { type: "string" }, output: { type: "string" },
    daemon: { type: "string", default: "http://127.0.0.1:11435" },
    warmup: { type: "string" },
    apply: { type: "boolean" }, help: { type: "boolean", short: "h" },
  } });
  if (v.help) return console.log(usage);
  assert(v.data && v.model && v.output, usage);
  if (v.warmup !== undefined) assert(!v.apply && ["short", "reference", "adaptive"].includes(v.warmup), usage);
  const url = parseDaemon(v.daemon);
  const api = async (route = "", body) => (await request(url.origin, "/runtime/strata" + route, body)).json();
  const idle = async () => {
    const status = await api();
    assert(status.phase === "stopped" && status.version === "v0.2.37", "Require idle Strata v0.2.37");
  };
  await idle();
  const data = await realpath(v.data);
  const models = await realpath(join(data, "models"));
  const model = await realpath(resolve(models, v.model));
  const id = relative(models, model);
  assert(!id.startsWith("..") && resolve(models, id) === model && !id.includes(":"));
  const variant = /^Qwen4-35B-A3B-GSQ-RCO-(Q3_K(?:_XXS|_XL)?|Q4_K_S)-00001-of-00002\.gguf$/i.exec(basename(id))?.[1];
  assert(variant && (await lstat(model)).isFile(), "Expected installed Qwen4 K-quant");
  const key = hash(toNamespacedPath(model));
  const root = join(data, "strata", "profiles");
  const path = join(root, key + "-4096", "strata-qwen4-35b-a3b-gsq-rco-" + variant.toLowerCase() + ".json");
  assert((await realpath(path)) === path && (await lstat(path)).isFile(), "Expected regular text profile");
  const original = await readFile(path, "utf8");
  const profile = JSON.parse(original);
  const mode = profile.drafting;
  assert(profile.mtp === true && profile.qwen4_mtp_mode === "on" && ["mtp", "dflash2"].includes(mode),
    "Use a prepared, explicit MTP or DFlash2 profile");
  await mkdir(v.output);
  const write = (name, obj) => writeFile(join(v.output, name + ".json"), json(obj), { flag: "wx", mode: 0o600 });
  const lock = path + ".calibrating";
  await writeFile(lock, original, { flag: "wx", mode: 0o600 });
  let expected = original, fingerprint, common;
  const executions = new Map();
  const strata = join(data, "strata");
  const logDirs = async () => (await readdir(strata, { withFileTypes: true }))
    .filter(d => d.isDirectory() && d.name.startsWith(".tmp")).map(d => d.name);
  async function run(name, candidate) {
    await idle();
    signal?.throwIfAborted();
    console.log("Starting", name);
    const previous = new Set(await logDirs());
    let owned, startedHere = false;
    try {
      const start = () => api("/start", { model_id: id, context_size: 4096, drafting: "auto" });
      const free_ram_before_start_bytes = freemem();
      if (v.warmup) assert(await readFile(path, "utf8") === original, "Profile changed before probe");
      owned = v.warmup ? await start() : await withProfile(path, original, candidate, start);
      const decision = owned.drafting_decision;
      assert(owned.base_url && owned.phase === "ready" && owned.context === 4096 &&
        owned.launch_profile?.variant?.toLowerCase() === "gsq-rco-" + variant.toLowerCase() &&
        Number.isInteger(decision?.engine_generation));
      // Control can rewrite parameters. Reject trials that did not reach the engine.
      const dirs = (await logDirs()).filter(d => !previous.has(d));
      assert.equal(dirs.length, 1, "Expected one new local Strata run");
      const log = join(strata, dirs[0], "prepare", basename(path, ".json") + ".log");
      const line = (await readFile(log, "utf8")).split(/\r?\n/).findLast(s => s.includes("engine started:"));
      assert(line, "Missing Strata launch record");
      startedHere = true;
      signal?.throwIfAborted();
      assert(decision.effective === mode && decision.source === "profile" && /^[a-f0-9]{64}$/.test(decision.fingerprint),
        "Expected the configured drafting mode and a hardware fingerprint");
      const { fingerprint: execution, comparison_fingerprint: comparison } = decision;
      assert(/^[a-f0-9]{64}$/.test(comparison), "Missing profile comparison identity");
      fingerprint ??= execution;
      common ??= comparison;
      assert.equal(comparison, common, "Hardware, model or memory layout changed");
      const key = JSON.stringify(candidate.user_args);
      if (executions.has(key)) assert.equal(executions.get(key), execution, "Execution profile changed");
      executions.set(key, execution);
      const flags = line.split(/\s+/);
      const effective = {};
      for (const flag of ["--prefill", "--vram-reserve-mib"]) {
        const i = candidate.user_args?.indexOf(flag) ?? -1;
        const actual = flags.includes(flag) && flags[flags.lastIndexOf(flag) + 1];
        if (i >= 0) assert(actual === candidate.user_args[i + 1], "Strata changed " + flag);
        if (actual && /^(auto|[0-9]+)$/.test(actual)) effective[flag] = actual;
      }
      if (v.warmup) {
        assert(!owned.engine_run && !owned.engine_fallback && owned.version === "v0.2.37", "Unexpected engine overlay or version");
        for (const flag of ["--spec", "--spec-min-p", "--pcie-frac", "--expert-cache", "--conversation-cache-mib"]) {
          const value = flags.includes(flag) && flags[flags.lastIndexOf(flag) + 1];
          if (value && /^(auto|\d+(\.\d+)?)$/.test(value)) effective[flag] = value;
        }
      }
      const measurements = v.warmup
        ? await prefillProbe(url.origin, "strata::" + id, v.warmup, signal)
        : await probe(url.origin, "strata::" + id, signal);
      const current = await api("?verify_drafting=true");
      assert(current.phase === "ready" && current.base_url === owned.base_url &&
        current.model_id === owned.model_id && current.context === owned.context && current.version === owned.version &&
        current.drafting_decision?.engine_generation === decision.engine_generation &&
        current.drafting_decision.fingerprint === execution &&
        current.drafting_decision.comparison_fingerprint === common &&
        current.drafting_decision.effective === mode, "Engine changed during probe");
      if (v.warmup) {
        assert(await readFile(path, "utf8") === original, "Profile changed during probe");
        const trace = prefillTrace(await readFile(log, "utf8"), measurements);
        const { version, launch_profile, context, model_load_duration_ms = null, profile_prepare_duration_ms = null } = owned;
        const report = { schema: 1, protocol: "strata-daemon-prefill", version, context, launch_profile, mode,
          engine_generation: decision.engine_generation, fingerprint: execution, comparison_fingerprint: common,
          original_sha256: hash(original), effective, free_ram_before_start_bytes, model_load_duration_ms, profile_prepare_duration_ms,
          trace, ...measurements };
        await write(name, report);
        assert(report.stop !== "invalid", "Invalid prefill evidence: " + report.issues.join(", "));
        return report;
      }
      await write(name, { fingerprint: execution, comparison_fingerprint: common, mode, effective, measurements });
      console.log(name, "tok/s", Object.fromEntries(["short", "long", "repeat"].map(group =>
        [group, median(measurements[group].map(r => r.decode))])), "quality", measurements.quality.filter(q => q.ok).length, "/ 8");
      return measurements;
    } finally {
      if (startedHere) {
        const active = await api("?verify_drafting=true");
        if (active.phase === "ready" && active.base_url === owned.base_url && active.model_id === owned.model_id &&
          active.context === owned.context && active.drafting_decision?.fingerprint === owned.drafting_decision.fingerprint &&
          Number.isInteger(owned.drafting_decision?.engine_generation) &&
          active.drafting_decision?.engine_generation === owned.drafting_decision.engine_generation) await api("/stop", {});
      }
    }
  }
  try {
    if (v.warmup) return await run("prefill", profile);
    const base = await run("baseline", profile);
    const scores = [];
    for (const [prefill, reserve] of [[4096, 1024], [1024, 1536], [1024, 1024], [512, 1024], [256, 1024], ["auto", 1024]]) {
      const trial = profileWith(profile, prefill, reserve);
      if (JSON.stringify(trial.user_args) === JSON.stringify(profile.user_args)) continue;
      const name = "prefill-" + prefill + "-reserve-" + reserve;
      const score = compare(base, await run(name, trial));
      scores.push({ prefill, reserve, ...score });
      console.log(name, score);
    }
    const best = scores.filter(s => !s.reasons.length)
      .sort((a, b) => b.total_speedup - a.total_speedup || b.speedup - a.speedup)[0];
    let winner = null, confirmation = null;
    if (best) {
      const trial = profileWith(profile, best.prefill, best.reserve);
      const verify = await run("confirm", trial);
      confirmation = compare(await run("control", profile), verify);
      if (!confirmation.reasons.length) winner = best;
    }
    const report = { schema: 1, fingerprint, mode, original_sha256: hash(original), scores, confirmation, winner };
    await write("selection", report);
    signal?.throwIfAborted();
    if (winner && v.apply) {
      await idle();
      const next = json(profileWith(profile, winner.prefill, winner.reserve));
      await writeFile(path + "." + hash(original).slice(0, 16) + ".bak", original, { flag: "wx", mode: 0o600 });
      signal?.throwIfAborted();
      await replace(path, original, next);
      expected = next;
    }
    return report;
  } finally {
    if (await readFile(path, "utf8") === expected) await unlink(lock);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  // Let the in-flight startup finish so the profile and engine can be released.
  const cancel = new AbortController();
  for (const event of ["SIGINT", "SIGTERM"]) process.on(event, () => cancel.abort());
  calibrate(process.argv.slice(2), cancel.signal).then(report => { if (report) console.log(json(report)); })
    .catch(error => { console.error(error.message); process.exitCode = 1; });
}
