import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { appendFile, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join, toNamespacedPath } from "node:path";
import { test } from "node:test";
import { calibrate, compare, profileWith, withProfile } from "./strata-profile-bench.mjs";

const hash = text => createHash("sha256").update(text).digest("hex");
const profile = {
  mtp: true, qwen4_mtp_mode: "on", drafting: "mtp",
  user_args: ["--prefill", "1024", "--vram-reserve-mib", "1536", "--spec", "3"],
};
const original = JSON.stringify(profile) + "\r\n";

test("profileWith replaces only unambiguous approved settings", () => {
  const trial = profileWith(profile, "auto", 1024);
  assert.deepEqual(trial.user_args, ["--prefill", "auto", "--vram-reserve-mib", "1024", "--spec", "3"]);
  assert.deepEqual(profile, JSON.parse(original));
  assert.deepEqual(profileWith({}, 512, 1536).user_args, ["--prefill", "512", "--vram-reserve-mib", "1536"]);
  for (const user_args of [["--prefill=512"], ["--prefill", "256", "--prefill", "512"],
    ["--vram-reserve-mib"], ["--prefill", "--spec"], [4]]) {
    assert.throws(() => profileWith({ user_args }, 256, 1024));
  }
  assert.equal(profileWith(profile, 4096, 1024).user_args[1], "4096");
  assert.throws(() => profileWith(profile, 8192, 1024));
  assert.throws(() => profileWith(profile, 512, 0));
});

function samples(decode = 100) {
  const runs = (n, prompt) => Array.from({ length: n }, () =>
    ({ decode, ttft: 100, total: 1300, tokens: 128, cached: 0, prompt, hash: hash("answer") }));
  return { short: runs(5, 58), long: runs(3, 2774), repeat: runs(3, 41),
    quality: runs(8, 28).map(row => ({ ...row, tokens: 2, ok: true })) };
}

test("compare uses medians and vetoes regressions even when the mean speedup is large", () => {
  const base = samples();
  const run = samples(105);
  run.short[0].decode = 5;
  assert.deepEqual(compare(base, run), { speedup: 1.05, total_speedup: 1, reasons: [] });
  assert.deepEqual(compare(base, samples(102)).reasons, []);
  assert.deepEqual(compare(base, samples(101)).reasons, ["no-measurable-gain"]);
  const prefill = samples();
  for (const row of prefill.long) Object.assign(row, { ttft: 50, total: 1100 });
  assert.deepEqual(compare(base, prefill).reasons, []);
  assert(compare(base, prefill).total_speedup > 1);
  const fast = samples(150);
  fast.quality[3].ok = false;
  for (const row of fast.long) Object.assign(row, { decode: 96, ttft: 111, total: 1500 });
  const result = compare(base, fast);
  assert(result.speedup > 1.05);
  for (const reason of ["long-decode", "long-ttft", "long-total", "quality-3"]) assert(result.reasons.includes(reason));
  for (const row of base.quality) row.ok = false;
  assert(compare(base, run).reasons.includes("no-quality-baseline"));
});

test("compare refuses cached, shortened, missing or otherwise incomparable samples", () => {
  for (const change of [{ cached: 1 }, { tokens: 127 }, { prompt: 17 }, { decode: NaN }, { ttft: 0 }]) {
    const run = samples(110);
    Object.assign(run.long[0], change);
    assert.throws(() => compare(samples(), run));
  }
  const run = samples();
  run.quality.pop();
  assert.throws(() => compare(samples(), run));
});

async function scratch(t) {
  const data = await realpath(await mkdtemp(join(tmpdir(), "strata-calibration-")));
  t.after(() => rm(data, { recursive: true, force: true }));
  return data;
}

test("withProfile restores exact bytes after startup failure and keeps user edits", async t => {
  const path = join(await scratch(t), "profile.json");
  await writeFile(path, original);
  const trial = profileWith(profile, 512, 1024);
  await assert.rejects(withProfile(path, original, trial, async () => {
    assert.deepEqual(JSON.parse(await readFile(path, "utf8")), trial);
    throw new Error("load failed");
  }), /load failed/);
  assert.equal(await readFile(path, "utf8"), original);
  await assert.rejects(withProfile(path, original, trial, () => writeFile(path, "{}")), /changed/i);
  assert.equal(await readFile(path, "utf8"), "{}");
  let started = false;
  await assert.rejects(withProfile(path, original, trial, () => { started = true; }), /changed/i);
  assert(!started);
  assert.equal(await readFile(path, "utf8"), "{}");
});

async function fixture(t, scenario, diagnostic) {
  const data = await scratch(t);
  const id = join("Q3_K", "Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf");
  const model = join(data, "models", id);
  await mkdir(dirname(model), { recursive: true });
  await writeFile(model, "fixture");
  const name = "strata-qwen4-35b-a3b-gsq-rco-q3_k";
  const key = hash(toNamespacedPath(await realpath(model)));
  const path = join(data, "strata", "profiles", key + "-4096", name + ".json");
  await mkdir(dirname(path), { recursive: true });
  const savedProfile = scenario === "dflash2" ? JSON.stringify({ ...profile, drafting: "dflash2" }) : original;
  await writeFile(path, savedProfile);
  const output = join(data, "report");
  const calls = { starts: 0, chats: 0, stops: 0 };
  const cancel = new AbortController();
  const version = { "old control": "v0.2.32", "future control": "v0.2.38" }[scenario] ?? "v0.2.37";
  let state = { phase: scenario === "busy" ? "ready" : "stopped", version };
  let faster = false, prefill = false, time = 1000, log;
  // The client measures elapsed time, so use a fixed clock independent of CI scheduling.
  t.mock.method(performance, "now", () => time);

  const server = createServer(async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    const fail = () => { res.writeHead(503); res.end("test failure"); };
    if (req.url === "/runtime/strata/start") {
      const request = JSON.parse(body);
      if (request.model_id !== id || request.context_size !== 4096 || request.drafting !== "auto") return fail();
      const contents = await readFile(path, "utf8");
      if (diagnostic && contents !== savedProfile) return fail();
      const { user_args, drafting } = JSON.parse(contents);
      const gen = ++calls.starts;
      if (scenario === "interrupt" && gen === 2) cancel.abort();
      if (scenario === "start failure" && gen === 2) return fail();
      faster = user_args[1] === "512" && !(scenario === "unconfirmed" && gen > 6);
      prefill = scenario === "prefill" && user_args[1] === "4096";
      log = join(data, "strata", ".tmp" + gen, "prepare", name + ".log");
      // The daemon can return a session another client opened just after the idle check.
      if (scenario !== "existing session") {
        await mkdir(dirname(log), { recursive: true });
        const actual = scenario === "wrong flags" ? ["--prefill", "256", "--vram-reserve-mib", "1024"] : user_args;
        await writeFile(log, "[strata] engine started: strata.exe " + actual.join(" ") + "\n");
        if (diagnostic) await appendFile(log, diagnostic.trace ?? [
          "strata generate: expert arena: cudaHostRegister PORTABLE ok",
          "strata generate: loaded 11.77 GiB at 3.68 GiB/s",
          "strata serve: CpuMoeMissPool: active (pcie_frac=0.55, calib=off)",
          "strata prefill: warmed the BF16 and FP16 GEMM libraries on GPU 0 in 9274 ms",
          "strata serve: window warm-up: ms per width 1:18 2:17 3:15, total 189 ms",
          "strata serve: STRATA_ADAPT_FETCH=2: the PCIe share takes each layer's most-routed misses",
          "prefill gemm: W8A8 INT8 Tensor Core path active",
          "strata: prompt kernels: chunks of 1024 tokens or more run 40 of 40 layers on the fused kernels",
          "private details must stay local\n",
        ].join("\n"));
      }
      state = {
        phase: "ready", version, base_url: "http://127.0.0.1:" + (14000 + gen),
        context: 4096, model_id: name.slice(7),
        launch_profile: { family: "qwen4-35b-a3b", variant: "GSQ-RCO-Q3_K", parallel: 1, configured_kv: "int8" },
        drafting_decision: { source: "profile", effective: drafting, engine_generation: gen,
          comparison_fingerprint: hash("host"), fingerprint: hash(JSON.stringify(user_args)) },
      };
      if (scenario === "hardware changed" && gen === 2) state.drafting_decision.comparison_fingerprint = hash("other host");
      if (scenario === "changed repeat" && gen === 7) state.drafting_decision.fingerprint = hash("other profile");
      if (scenario === "missing identity") delete state.drafting_decision.comparison_fingerprint;
    } else if (req.url === "/chat/stream") {
      const { options, model_id, messages } = JSON.parse(body);
      if (model_id !== "strata::" + id) return fail();
      const i = diagnostic ? calls.chats++ : calls.chats++ % 20;
      if (scenario === "stream failure") return fail();
      if (i === 0 && await readFile(path, "utf8") !== savedProfile) return fail();
      time += prefill ? 70 : faster ? 80 : 100;
      res.writeHead(200, { "Content-Type": "application/x-ndjson" });
      res.write(JSON.stringify({ event: "answer_delta", delta: "90" }) + "\n");
      if (diagnostic) {
        const n = i ? 2774 : 41, rate = diagnostic.rates?.[i - 1] ?? 4535.21;
        if (i === 1) await appendFile(log, "strata: prompt experts on the fused int8 kernels\n");
        await appendFile(log, `strata serve: prompt ${n} tokens\nstrata serve: decode expert cache hit rate: 92.7%\n`);
        const event = { event: "done", prompt_tokens: n, completion_tokens: options.max_tokens, generation_tps: 150,
          cached_prompt_tokens: 0, prompt_tps: rate, prefill_duration_ms: n * 1000 / rate };
        diagnostic.change?.(i, event, options, messages);
        return res.end(JSON.stringify(event) + "\n");
      }
      return res.end(JSON.stringify({ event: "done", generation_tps: faster ? 130 : 100,
        prompt_tokens: 40, cached_prompt_tokens: i > 0 && i < 4 ? 36 : 0,
        completion_tokens: options.max_tokens === 32 ? 2 : options.max_tokens }) + "\n");
    } else if (req.url === "/runtime/strata?verify_drafting=true") {
      if (scenario === "different session") state.base_url = "http://127.0.0.1:15000";
      if (scenario === "new generation") state.drafting_decision.engine_generation++;
      if (scenario === "changed drafting") state.drafting_decision.effective = "off";
      if (scenario === "user edit") await writeFile(path, "{}");
    } else if (req.url === "/runtime/strata/stop") {
      calls.stops++;
      state = { phase: "stopped", version };
    } else if (req.url !== "/runtime/strata") return fail();
    res.end(JSON.stringify(state));
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  t.after(() => server.close());
  const args = ["--data", data, "--model", id, "--output", output, "--daemon", "http://127.0.0.1:" + server.address().port];
  return { args, calls, output, path, signal: cancel.signal };
}

for (const [policy, rates, count, stop] of [
  ["short", [973.5], 1, "fixed"],
  ["reference", [], 13, "fixed"],
  ["adaptive", [], 7, "stable"],
  ["adaptive", [973.5], 10, "stable"],
  ["adaptive", Array(18).fill(973.5), 7, "stable"],
  ["adaptive", [973.5, 4500, 4500, 4500, 973.5, 4500, 4500, 4500, 973.5], 13, "limit"],
]) {
  test(`prefill ${policy} after ${count} warmups (${stop}, initial rate ${rates[0]})`, async t => {
    const hashes = [];
    const { args, calls, output, path } = await fixture(t, "report", { rates, change(i, event, options, messages) {
      assert.deepEqual(options, { temperature: 0, max_tokens: i ? 128 : 48, thinking: false });
      hashes.push(hash(messages[0].content));
    } });
    const report = await calibrate([...args, "--warmup", policy]);
    assert.deepEqual(calls, { starts: 1, chats: count + 12, stops: 1 });
    assert.equal(report.stop, stop);
    assert.deepEqual(report.issues, stop === "limit" ? ["warmup-not-stable"] : []);
    assert.equal(report.warmup.length, count);
    assert.equal(report.samples.length, 12);
    assert(Math.abs(report.median.prefill_tps - (rates.length === 18 ? 973.5 : 4535.21)) < 1e-6);
    assert.equal(report.samples[0].reported.prompt_tps, rates[count - 1] ?? 4535.21);
    assert.deepEqual([...report.warmup, ...report.samples].map(r => r.prompt_sha256), hashes);
    assert.equal(new Set(hashes.slice(1)).size, 3);
    assert.deepEqual(hashes.slice(1, -3), hashes.slice(4));
    assert.equal(report.trace.gemm_warmup_ms, 9274);
    assert.equal(report.trace.window_warmup_ms, 189);
    assert.equal(report.trace.expert_load_gib_s, 3.68);
    assert.equal(report.trace.fused_request, 2);
    assert.equal(report.trace.adaptive_fetch, 2);
    assert.equal(report.trace.fused_layers, 40);
    assert.equal(report.trace.w8a8_observed, true);
    assert.equal(await readFile(path, "utf8"), original);
    const raw = await readFile(join(output, "prefill.json"), "utf8");
    assert.deepEqual(JSON.parse(raw), report);
    assert.doesNotMatch(raw, /private details|Frota |"90"|\.gguf/);
    await assert.rejects(readFile(join(output, "selection.json")), { code: "ENOENT" });
  });
}

test("prefill flags partial residence, changing PCIe and file traffic even with zero blob reads", async t => {
  const { args } = await fixture(t, "report", { trace: [
    "strata generate: resident RAM mode: 7.36 GiB of experts in RAM",
    "strata serve: CpuMoeMissPool: active (pcie_frac=0.40, calib=on)",
    "strata serve: CpuMoeMissPool: CPU pool takes 44 us/expert -> pcie_frac 0.35 (was 0.40)",
    "strata serve: expert tiers: GPU 100 hits this request; since the start RAM 48 blobs, files 0 blobs 455.1 MB read\n",
  ].join("\n") });
  const report = await calibrate([...args, "--warmup", "short"]);
  assert.deepEqual(report.issues, ["full-arena-unverified", "expert-file-reads", "pcie-changed"]);
  assert.equal(report.trace.resident_gib, 7.36);
  assert.deepEqual(report.trace.cumulative_file_reads, [{ blobs: 0, mb: 455.1 }]);
});

for (const [index, change, error] of [
  [1, { cached_prompt_tokens: 10 }, /warmup-2\/cache/],
  [2, { cached_prompt_tokens: undefined }, /cache-unknown/],
  [3, { prompt_tps: 0 }, /native-timing/],
  [4, { prefill_duration_ms: 20 }, /native-timing/],
  [7, { completion_tokens: 12 }, /sample-1\/tokens/],
  [8, { prompt_tokens: 2750 }, /sample-2\/tokens/],
]) {
  test("prefill keeps invalid evidence without reporting a median at request " + index, async t => {
    const { args, output, calls } = await fixture(t, "report", { change(i, event) {
      if (i === index) Object.assign(event, change);
    } });
    await assert.rejects(calibrate([...args, "--warmup", "adaptive"]), error);
    const report = JSON.parse(await readFile(join(output, "prefill.json"), "utf8"));
    assert.equal(report.stop, "invalid");
    assert.equal(report.median, null);
    assert.equal(report.warmup.length + report.samples.length, index + 1);
    assert.equal(calls.stops, 1);
  });
}

test("prefill diagnostics reject --apply, bad policies and changed sessions", async t => {
  const { args, calls, output } = await fixture(t, "different session", {});
  await assert.rejects(calibrate([...args, "--warmup", "adaptive", "--apply"]), /--warmup/);
  await assert.rejects(calibrate([...args, "--warmup", "unknown"]), /--warmup/);
  await assert.rejects(calibrate([...args, "--warmup", "short"]), /Engine changed/);
  assert.deepEqual(calls, { starts: 1, chats: 13, stops: 0 });
  await assert.rejects(readFile(join(output, "prefill.json")), { code: "ENOENT" });
});

for (const scenario of ["report", "apply", "unconfirmed", "prefill"]) {
  test("calibration " + scenario + " requires a second win before applying", async t => {
    const { args, calls, output, path } = await fixture(t, scenario);
    if (["apply", "unconfirmed"].includes(scenario)) args.push("--apply");
    const report = await calibrate(args);
    const baseline = JSON.parse(await readFile(join(output, "baseline.json"), "utf8"));
    assert.deepEqual(baseline.effective, { "--prefill": "1024", "--vram-reserve-mib": "1536" });
    assert.equal(report.original_sha256, hash(original));
    assert.deepEqual(JSON.parse(await readFile(join(output, "selection.json"), "utf8")), report);
    assert.deepEqual(calls, { starts: 8, chats: 160, stops: 8 });
    if (scenario === "unconfirmed") assert.equal(report.winner, null);
    else if (scenario === "prefill") assert.deepEqual([report.winner.prefill, report.winner.speedup], [4096, 1]);
    else assert.deepEqual([report.winner.prefill, report.winner.reserve], [512, 1024]);
    const saved = await readFile(path, "utf8");
    const backup = path + "." + hash(original).slice(0, 16) + ".bak";
    if (scenario === "apply") {
      assert.deepEqual(JSON.parse(saved), profileWith(profile, 512, 1024));
      assert.equal(await readFile(backup, "utf8"), original);
    } else {
      assert.equal(saved, original);
      await assert.rejects(readFile(backup), { code: "ENOENT" });
    }
    await assert.rejects(readFile(join(output, "original.profile")), { code: "ENOENT" });
    await assert.rejects(readFile(path + ".calibrating"), { code: "ENOENT" });
  });
}

test("calibration preserves a prepared DFlash2 drafter", async t => {
  const { args, path } = await fixture(t, "dflash2");
  const report = await calibrate([...args, "--apply"]);
  assert.equal(report.mode, "dflash2");
  const saved = JSON.parse(await readFile(path, "utf8"));
  assert.equal(saved.drafting, "dflash2");
  assert.equal(saved.user_args[1], "512");
});

test("a previous calibration lock protects its recovery copy and prevents startup", async t => {
  const { args, path, calls } = await fixture(t, "report");
  await writeFile(path + ".calibrating", "recovery");
  await assert.rejects(calibrate(args), { code: "EEXIST" });
  assert.deepEqual(calls, { starts: 0, chats: 0, stops: 0 });
  assert.equal(await readFile(path, "utf8"), original);
  assert.equal(await readFile(path + ".calibrating", "utf8"), "recovery");
});

for (const [scenario, stops, error] of [
  ["busy", 0, /idle/], ["old control", 0, /v0.2.37/], ["future control", 0, /v0.2.37/],
  ["start failure", 1, /503/], ["stream failure", 1, /503/],
  ["missing identity", 1, /Missing profile/], ["changed repeat", 7, /Execution profile/],
  ["hardware changed", 2, /Hardware/], ["interrupt", 2, /abort/i],
  ["wrong flags", 1, /Strata changed/], ["different session", 0, /Engine changed/],
  ["existing session", 0, /new local Strata run/], ["changed drafting", 1, /Engine changed/],
  ["new generation", 0, /Engine changed/], ["user edit", 1, /Profile changed/],
]) {
  test("calibration leaves the profile and other sessions safe after " + scenario, async t => {
    const { args, calls, path, output, signal } = await fixture(t, scenario);
    await assert.rejects(calibrate([...args, "--apply"], signal), error);
    assert.equal(calls.stops, stops);
    if (["busy", "old control", "future control", "wrong flags", "existing session"].includes(scenario)) assert.equal(calls.chats, 0);
    assert.equal(await readFile(path, "utf8"), scenario === "user edit" ? "{}" : original);
    await assert.rejects(readFile(join(output, "selection.json")), { code: "ENOENT" });
    if (scenario === "user edit") assert.equal(await readFile(path + ".calibrating", "utf8"), original);
    else await assert.rejects(readFile(path + ".calibrating"), { code: "ENOENT" });
  });
}
