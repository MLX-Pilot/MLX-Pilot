import assert from "node:assert/strict";
import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { stat } from "node:fs/promises";
import { arch, cpus, hostname, platform, release, totalmem } from "node:os";
import { parseDaemon } from "./strata-hardware-smoke.mjs";
import { startMemory } from "./inference-memory.mjs";
import { measure } from "./inference-transport.mjs";
import { workloads, checkAnswer } from "./inference-workloads.mjs";

const digest = value => createHash("sha256").update(JSON.stringify(value)).digest("hex");
export const sampling = { temperature: 0, thinking: false, parallel: 1, stream: true };
// Bump on changes to grading or measurement semantics, even when prompts stay identical.
export const schema = "mlx-pilot/inference-v1";
export const suiteHash = digest({ schema, sampling, tasks: workloads() });

export function describe({ id, group, kind, messages, cap }) {
  return { id, group, kind, cap, prompt_sha256: digest(messages) };
}

// Hash each shard in order, before timing. Never publish its filesystem path.
async function artifact(path, signal) {
  const info = await stat(path);
  assert(info.isFile() && info.size > 0, "Expected a nonempty weights file");
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(path, { signal })) hash.update(chunk);
  const after = await stat(path);
  assert(info.size === after.size && info.mtimeMs === after.mtimeMs, "File changed while hashing");
  return { bytes: info.size, sha256: hash.digest("hex") };
}

export async function run(config, signal, progress = () => {}) {
  const { machine, engine, model, quant, weights, protocol, origin, context, pid = null, gpu = null } = config;
  for (const [name, value] of Object.entries({ machine, engine, model, quant })) {
    assert(typeof value === "string" && value.trim(), "Missing --" + name);
  }
  assert(["daemon", "openai"].includes(protocol), "Expected --protocol daemon or openai");
  parseDaemon(origin);
  assert(Number.isSafeInteger(context) && context >= 4096, "Expected --context >= 4096");
  assert(weights?.length, "Specify --weights for each shard");
  const artifacts = [];
  for (const path of weights) artifacts.push(await artifact(path, signal));
  const report = {
    schema, suite_sha256: suiteHash, sampling, run_id: randomUUID(),
    environment: { machine, host_sha256: digest(hostname()), platform: platform(), os: release(),
      arch: arch(), cpu: cpus()[0]?.model, ram_bytes: totalmem(), node: process.version },
    model: { quant, context, artifacts },
    runtime: { engine, protocol, model_id_sha256: digest(model) },
    collectors: { pid, gpu }, samples: [],
  };
  report.started_at = new Date().toISOString();
  const stop = await startMemory(report.collectors);
  try {
    for (const task of workloads()) {
      signal?.throwIfAborted();
      const result = await measure({ protocol, origin, model }, task, signal);
      const row = {
        ...describe(task), answer_sha256: result.answer_sha256,
        first_output_ms: result.client_first_output_ms, ttft_ms: result.client_first_answer_ms,
        total_ms: result.client_completion_ms, reported: result.reported,
        finish_reason: result.finish_reason, thinking: result.thinking,
        ok: checkAnswer(task, result.answer),
      };
      report.samples.push(row);
      progress(row);
    }
  } finally {
    report.memory = await stop();
  }
  report.finished_at = new Date().toISOString();
  return report;
}
