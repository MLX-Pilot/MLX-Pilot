#!/usr/bin/env node
import assert from "node:assert/strict";
import { mkdir, open, readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { score } from "./strata-drafting-score.mjs";
import { smoke } from "./strata-hardware-smoke.mjs";

const usage = [
  "node scripts/strata-drafting-bench.mjs --model ID --context 8192 --prompt-512 FILE --prompt-2048 FILE --output NEW_DIR [--repeats 5] [--daemon URL] [--cache PATH/drafting-benchmarks.json]",
  "node scripts/strata-drafting-bench.mjs --from DIR [--cache PATH/drafting-benchmarks.json]",
].join("\n");
const json = value => JSON.stringify(value, null, 2) + "\n";

export async function publish(path, reports) {
  const result = score(reports);
  assert(basename(path) === "drafting-benchmarks.json", "Refusing to replace a non-benchmark file");
  // Serialize publishers. A failed write cannot truncate the active policy.
  const temp = path + ".tmp";
  const lock = await open(temp, "wx", 0o600);
  try {
    let cache;
    try {
      cache = JSON.parse(await readFile(path, "utf8"));
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      cache = { schema: 1, entries: {} };
    }
    assert(cache.schema === 1 && cache.entries && typeof cache.entries === "object" &&
      !Array.isArray(cache.entries) && Object.entries(cache.entries).every(([key, mode]) =>
        /^[a-f0-9]{64}$/.test(key) && ["off", "mtp", "dflash2"].includes(mode)), "Invalid existing cache");
    cache.entries[result.fingerprint] = result.mode;
    const payload = json(cache);
    assert(Buffer.byteLength(payload) <= 1024 * 1024, "Cache exceeds daemon size limit");
    await lock.writeFile(payload);
    await lock.close();
    await rename(temp, path);
    return result;
  } catch (error) {
    await lock.close();
    await rm(temp, { force: true });
    throw error;
  }
}

export async function calibrate(args) {
  const { values: v } = parseArgs({ args, options: {
    model: { type: "string" }, context: { type: "string" }, output: { type: "string" },
    "prompt-512": { type: "string" }, "prompt-2048": { type: "string" },
    daemon: { type: "string", default: "http://127.0.0.1:11435" }, repeats: { type: "string", default: "5" },
    from: { type: "string" }, cache: { type: "string" }, help: { type: "boolean", short: "h" },
  } });
  if (v.help) return console.log(usage);
  if (v.from) {
    assert(!v.model && !v.context && !v.output && !v["prompt-512"] && !v["prompt-2048"], usage);
    // Re-evaluate raw reports. A saved score alone cannot authorize a change.
    const names = (await readdir(v.from)).filter(name => /^(off|mtp|dflash2)-(512|2048)\.json$/.test(name)).sort();
    const reports = await Promise.all(names.map(async name => {
      const report = JSON.parse(await readFile(join(v.from, name), "utf8"));
      assert(name === report.requested_drafting + "-" + report.max_tokens + ".json", "Mislabeled report");
      return report;
    }));
    if (v.cache) return publish(v.cache, reports);
    return score(reports);
  }
  assert(v.model && v.context && v.output && v["prompt-512"] && v["prompt-2048"], usage);
  assert(Number.isSafeInteger(Number(v.repeats)) && Number(v.repeats) >= 3, "At least three repeats required");
  if (v.cache) assert(basename(v.cache) === "drafting-benchmarks.json", usage);
  for (const n of [512, 2048]) assert((await readFile(v["prompt-" + n], "utf8")).trim(), "Empty prompt");
  await mkdir(v.output);
  const reports = [];
  for (const mode of ["off", "mtp", "dflash2"]) {
    if (mode === "dflash2" && !reports[0].results[0].strata_start.drafting_decision.dflash2_candidate) {
      console.error("DFlash2 skipped (no compatible CUDA GPU or local Qwen4 pack)");
      break;
    }
    for (const tokens of ["512", "2048"]) {
      console.error(`Benchmarking ${mode}, ${tokens} output tokens`);
      const report = await smoke(["--daemon", v.daemon, "--model", v.model, "--context", v.context,
        "--drafting", mode, "--repeats", v.repeats, "--max-tokens", tokens, "--prompt-file", v["prompt-" + tokens]]);
      await writeFile(join(v.output, mode + "-" + tokens + ".json"), json(report), { flag: "wx" });
      assert(report.results[0].strata_start.drafting_decision.fingerprint, "Cannot identify this hardware/profile");
      reports.push(report);
    }
  }
  const result = score(reports);
  await writeFile(join(v.output, "score.json"), json(result), { flag: "wx" });
  if (v.cache) await publish(v.cache, reports);
  return result;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  calibrate(process.argv.slice(2)).then(result => {
    if (result) process.stdout.write(json(result));
  }).catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
