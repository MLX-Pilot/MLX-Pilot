import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "node:http";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { score } from "./strata-drafting-score.mjs";
import { calibrate, publish } from "./strata-drafting-bench.mjs";

const hash = "a".repeat(64), fp = "b".repeat(64);
function arm(mode, n, tps, dflash = false) {
  const sample = {
    answer_sha256: hash, client_first_output_ms: 100, client_completion_ms: 100 + n / tps * 1000,
    reported: { generation_tps: tps, decode_duration_ms: n / tps * 1000, completion_tokens: n,
      prompt_tokens: 3000, draft_tokens: mode === "off" ? 0 : 100, accepted_draft_tokens: mode === "off" ? 0 : 50 },
  };
  const decision = { source: "manual", mode, effective: mode, engine_generation: 1, fingerprint: fp, dflash2_candidate: dflash };
  const launch_profile = { family: "qwen4-35b-a3b", variant: "Compact", requested_context: 8192,
    configured_kv: "int8", configured_ple: "q4", parallel: 1, configured_loop: false };
  return {
    requested_drafting: mode, repeats: 3, max_tokens: n, strata_context_size: 8192, prompt_sha256: hash,
    results: [{ model_id: "strata::compact.strata", warmup: sample, verified_drafting: { ...decision },
      strata_start: { context: 8192, version: "v0.2.29", launch_profile, drafting_decision: decision },
      samples: Array.from({ length: 3 }, () => structuredClone(sample)) }],
  };
}
const matrix = (mtp = 130, df = false) => [512, 2048].flatMap(n =>
  [arm("off", n, 100, df), arm("mtp", n, mtp, df), ...(df ? [arm("dflash2", n, 140, true)] : [])]);

test("RTX 5070 Compact 8K regression from the report selects off", () => {
  const result = score([arm("off", 512, 102.9), arm("mtp", 512, 60.3),
    arm("off", 2048, 102.4), arm("mtp", 2048, 66.5)]);
  assert.equal(result.mode, "off");
});
test("measurable generation gains can win unless a workload regresses", () => {
  assert.equal(score(matrix(102)).mode, "mtp");
  assert.equal(score(matrix(101)).mode, "off");
  const rows = matrix();
  rows[3] = arm("mtp", 2048, 96);
  assert.equal(score(rows).mode, "off");
});
test("shorter total time wins even when another drafter decodes faster", () => {
  const rows = matrix(100, true);
  for (const row of rows.filter(r => r.requested_drafting === "mtp")) {
    for (const s of row.results[0].samples) s.client_completion_ms *= 0.65;
  }
  assert.equal(score(rows).mode, "mtp");
});
test("DFlash2 can win only after a complete comparison", () => {
  const rows = matrix(125, true);
  assert.equal(score(rows).mode, "dflash2");
  rows.pop();
  assert.throws(() => score(rows), /Incomplete/);
});
test("both workloads and all controls are required", () => {
  assert.throws(() => score(matrix().slice(0, 2)), /both/);
  assert.throws(() => score(matrix().slice(1)), /control/);
});
for (const key of ["client_first_output_ms", "client_completion_ms"]) {
  test(key + " regression disqualifies the faster drafter", () => {
    const rows = matrix();
    for (const s of rows[1].results[0].samples) s[key] *= 2;
    assert.equal(score(rows).mode, "off");
  });
}
for (const [name, change] of [
  ["fallback", r => r.strata_start.drafting_decision.effective = "off"],
  ["restart", r => r.verified_drafting.engine_generation++],
  ["different context", r => r.strata_start.context = 4096],
  ["different GPU", r => r.verified_drafting.fingerprint = r.strata_start.drafting_decision.fingerprint = hash],
  ["different KV", r => r.strata_start.launch_profile.configured_kv = "fp16"],
  ["no warmup", r => delete r.warmup],
  ["short output", r => r.samples[0].reported.completion_tokens = 10],
  ["unstable answer", r => r.samples[0].answer_sha256 = fp],
  ["different answer", r => { for (const s of [r.warmup, ...r.samples]) s.answer_sha256 = fp; }],
  ["missing proposals", r => delete r.samples[0].reported.draft_tokens],
  ["invalid accepted count", r => r.samples[0].reported.accepted_draft_tokens = 120],
  ["invalid duration", r => r.samples[0].reported.decode_duration_ms = NaN],
  ["inconsistent decode", r => r.samples[0].reported.generation_tps *= 2],
]) {
  test("reject " + name, () => {
    const rows = matrix();
    change(rows[1].results[0]);
    assert.throws(() => score(rows));
  });
}

async function scratch(t) {
  const dir = await mkdtemp(join(tmpdir(), "strata-test-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
  return dir;
}
test("offline review rechecks raw evidence before publishing", async t => {
  const dir = await scratch(t);
  const path = join(dir, "drafting-benchmarks.json");
  for (const report of matrix()) {
    await writeFile(join(dir, report.requested_drafting + "-" + report.max_tokens + ".json"), JSON.stringify(report));
  }
  await writeFile(join(dir, "score.json"), JSON.stringify({mode: "off"}));
  assert.equal((await calibrate(["--from", dir, "--cache", path])).mode, "mtp");
  await rm(join(dir, "mtp-512.json"));
  await assert.rejects(calibrate(["--from", dir, "--cache", path]), /control/);
  assert.equal(JSON.parse(await readFile(path)).entries[fp], "mtp");
});

test("publish preserves other keys and refuses to overwrite manual preferences or damaged cache", async t => {
  const dir = await scratch(t);
  const path = join(dir, "drafting-benchmarks.json");
  await writeFile(path, JSON.stringify({ schema: 1, entries: { [hash]: "off" } }));
  await publish(path, matrix());
  assert.deepEqual(JSON.parse(await readFile(path)).entries, { [hash]: "off", [fp]: "mtp" });
  await assert.rejects(publish(join(dir, "drafting-overrides.json"), matrix()));
  await writeFile(path, "broken");
  await assert.rejects(publish(path, matrix()));
  assert.equal(await readFile(path, "utf8"), "broken");
});

for (const scenario of ["cuda", "metal", "failed", "restart", "busy"]) {
  test("hardware smoke through the calibration CLI: " + scenario, async t => {
    const dir = await scratch(t);
    const path = join(dir, "drafting-benchmarks.json");
    const prompt = join(dir, "prompt.txt");
    await writeFile(prompt, "Test");
    const dflash = scenario === "cuda";
    let state = { phase: scenario === "busy" ? "ready" : "stopped" };
    let chats = 0, stops = 0;
    const server = createServer(async (req, res) => {
      let body = "";
      for await (const chunk of req) body += chunk;
      if (req.url.endsWith("/start")) {
        const mode = JSON.parse(body).drafting;
        state = { ...arm(mode, 512, 100, dflash).results[0].strata_start, phase: "ready", base_url: "http://127.0.0.1:1234" };
      } else if (req.url.endsWith("/stop")) {
        state = { phase: "stopped" };
        stops++;
      } else if (req.url === "/chat/stream") {
        chats++;
        if (scenario === "failed") {
          res.writeHead(503);
          return res.end("inference failed");
        }
        const { options } = JSON.parse(body);
        assert.equal(options.temperature, 0);
        assert.equal(options.thinking, false);
        const mode = state.drafting_decision.mode;
        const { reported } = arm(mode, options.max_tokens, mode === "off" ? 100 : 60).results[0].warmup;
        await delay(3);
        res.writeHead(200, { "Content-Type": "application/x-ndjson" });
        return res.end(JSON.stringify({ event: "answer_delta", delta: "answer" }) + "\n" +
          JSON.stringify({ event: "done", ...reported }) + "\n");
      } else if (req.url.includes("verify_drafting") && scenario === "restart") {
        state.drafting_decision.engine_generation++;
      }
      res.end(JSON.stringify(state));
    });
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    t.after(() => server.close());
    const run = calibrate(["--daemon", "http://127.0.0.1:" + server.address().port, "--context", "8192",
      "--model", "compact.strata", "--prompt-512", prompt, "--prompt-2048", prompt,
      "--repeats", "3", "--output", join(dir, "reports"), "--cache", path]);
    if (["cuda", "metal"].includes(scenario)) {
      assert.equal((await run).mode, "off");
      assert.equal(chats, dflash ? 24 : 16);
      assert.equal(stops, dflash ? 6 : 4);
      assert.equal(JSON.parse(await readFile(path)).entries[fp], "off");
    } else {
      await assert.rejects(run, /503|changed during|Stop Strata/);
      assert.equal(chats, { failed: 1, restart: 4, busy: 0 }[scenario]);
      assert.equal(stops, scenario === "busy" ? 0 : 1);
      await assert.rejects(readFile(path), { code: "ENOENT" });
    }
  });
}
