#!/usr/bin/env node

// With the MLX-Pilot daemon running and the GGUF installed:
// node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11436 --model path/model.gguf --repeats 5
// Repeat --model for more Strata models. Add --compare llama::path/model.gguf for an existing engine.
// Use --context 16384 to set Strata's context limit, --prompt-file for longer prompts, and --max-tokens for output.
// Writes JSON to stdout. Runs one warm-up per model. Stops Strata before the comparison runs, if requested.

import { readFile } from "node:fs/promises";
import { createInterface } from "node:readline";
import { Readable } from "node:stream";
import { parseArgs } from "node:util";

const defaultPrompt = "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.";
const metricsKeys = ["prompt_tokens", "completion_tokens", "total_tokens", "prompt_tps", "generation_tps", "peak_memory_gb", "latency_ms"];

function positiveInteger(value, name) {
  const number = Number(value);
  if (!Number.isSafeInteger(number) || number < 1) throw new Error(`${name} must be a positive integer`);
  return number;
}

function latencySummary(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const percentile = p => sorted[Math.ceil(p * sorted.length) - 1];
  return { p50: percentile(0.50), p95: percentile(0.95), p99: percentile(0.99) };
}

async function request(daemon, route, payload) {
  const response = await fetch(`${daemon}${route}`, {
    method: payload === undefined ? "GET" : "POST",
    headers: payload === undefined ? {} : { "Content-Type": "application/json" },
    body: payload === undefined ? undefined : JSON.stringify(payload),
    redirect: "error",
    signal: AbortSignal.timeout(900_000),
  });
  if (!response.ok) throw new Error(`${route} returned HTTP ${response.status}: ${(await response.text()).slice(0, 500)}`);
  return response;
}

async function measureChat(daemon, modelId, prompt, maxTokens) {
  const started = performance.now();
  const response = await request(daemon, "/chat/stream", {
    model_id: modelId,
    messages: [{ role: "user", content: prompt }],
    options: { temperature: 0, max_tokens: maxTokens },
  });
  if (!response.headers.get("content-type")?.startsWith("application/x-ndjson") || !response.body) {
    throw new Error("The daemon did not return a chat event stream");
  }

  const input = Readable.fromWeb(response.body);
  const lines = createInterface({ input, crlfDelay: Infinity });
  let firstOutputMs;
  let firstAnswerMs;
  const usage = {};
  try {
    for await (const line of lines) {
      if (!line.trim()) continue;
      const event = JSON.parse(line);
      const elapsed = Math.round(performance.now() - started);
      if (event.event === "error") throw new Error(event.message || "Chat stream reported an error");
      if (typeof event.delta === "string" && event.delta.length) {
        if (event.event === "answer_delta" || event.event === "thinking_delta") firstOutputMs ??= elapsed;
        if (event.event === "answer_delta" && event.delta.trim()) firstAnswerMs ??= elapsed;
      }
      for (const key of metricsKeys) {
        if (Number.isFinite(event[key])) usage[key] = event[key];
      }
      if (event.event === "done") {
        if (firstAnswerMs === undefined) throw new Error("Chat completed without answer content");
        return { client_first_output_ms: firstOutputMs, client_first_answer_ms: firstAnswerMs, client_completion_ms: elapsed, reported: usage };
      }
    }
    throw new Error("Chat stream ended before completion");
  } finally {
    lines.close();
    input.destroy();
  }
}

async function main() {
  const { values } = parseArgs({ options: {
    daemon: { type: "string", default: "http://127.0.0.1:11436" },
    model: { type: "string", multiple: true },
    compare: { type: "string", multiple: true, default: [] },
    repeats: { type: "string", default: "3" },
    context: { type: "string" },
    "prompt-file": { type: "string" },
    "max-tokens": { type: "string", default: "512" },
    help: { type: "boolean", short: "h" },
  } });
  if (values.help) {
    console.log("node scripts/strata-hardware-smoke.mjs --model path/model.gguf [--daemon http://127.0.0.1:11436] [--compare llama::path/model.gguf] [--repeats 3] [--context 4096..131072] [--prompt-file file.txt] [--max-tokens 512]");
    return;
  }
  if (!values.model?.length) throw new Error("Pass at least one installed Strata model with --model");
  const daemon = new URL(values.daemon);
  if (daemon.protocol !== "http:" || !["127.0.0.1", "[::1]", "localhost"].includes(daemon.hostname)
    || daemon.username || daemon.password || daemon.pathname !== "/" || daemon.search || daemon.hash) {
    throw new Error("--daemon must be a loopback HTTP origin");
  }
  const repeats = positiveInteger(values.repeats, "--repeats");
  const maxTokens = positiveInteger(values["max-tokens"], "--max-tokens");
  const contextSize = values.context === undefined ? undefined : positiveInteger(values.context, "--context");
  if (contextSize !== undefined && (contextSize < 4096 || contextSize > 131072)) {
    throw new Error("--context must be between 4096 and 131072 tokens");
  }
  const prompt = values["prompt-file"] ? await readFile(values["prompt-file"], "utf8") : defaultPrompt;
  if (!prompt.trim()) throw new Error("The benchmark prompt is empty");

  for (const id of values.compare) {
    if (!/^(mlx|llama|ollama)::.+/.test(id)) throw new Error("--compare requires an existing mlx::, llama:: or ollama:: model ID");
    const selection = await (await request(daemon.origin, `/models/backend?${new URLSearchParams({ model_id: id })}`)).json();
    if (selection.selected === "strata") throw new Error(`Set the engine preference for ${id} to Automatic before comparing it`);
  }

  const scenarios = values.model.map(input => {
    const artifact = input.replace(/^(?:strata|llama)::/, "");
    if (!artifact.trim()) throw new Error("--model requires a nonempty installed artifact ID");
    return { id: `strata::${artifact}`, artifact };
  }).concat(values.compare.map(id => ({ id })));
  const results = [];
  let strataActive = false;
  for (const { id, artifact } of scenarios) {
    console.error(`Measuring ${id} (${repeats} runs after warm-up)`);
    const result = { model_id: id };
    if (artifact !== undefined) {
      const previous = await (await request(daemon.origin, "/runtime/strata")).json();
      const started = performance.now();
      const current = await (await request(daemon.origin, "/runtime/strata/start", {
        model_id: artifact, context_size: contextSize,
      })).json();
      if (current.phase !== "ready") throw new Error(current.message || `Strata did not become ready for ${artifact}`);
      strataActive = true;
      result.strata_start = { elapsed_ms: Math.round(performance.now() - started), previous_phase: previous.phase, version: current.version };
    } else if (strataActive) {
      const stopped = await (await request(daemon.origin, "/runtime/strata/stop", {})).json();
      if (stopped.phase !== "stopped") throw new Error(stopped.message || "Strata did not stop before the comparison");
      strataActive = false;
    }

    result.warmup = await measureChat(daemon.origin, id, prompt, maxTokens);
    result.samples = [];
    for (let index = 0; index < repeats; index++) result.samples.push(await measureChat(daemon.origin, id, prompt, maxTokens));
    result.client_first_output_ms = latencySummary(result.samples.map(sample => sample.client_first_output_ms));
    result.client_first_answer_ms = latencySummary(result.samples.map(sample => sample.client_first_answer_ms));
    result.client_completion_ms = latencySummary(result.samples.map(sample => sample.client_completion_ms));
    if (artifact !== undefined) {
      result.strata_telemetry_after_runs = await request(daemon.origin, "/runtime/strata/metrics")
        .then(response => response.json())
        .catch(error => ({ unavailable: error.message }));
    }
    results.push(result);
  }

  console.log(JSON.stringify({ repeats, max_tokens: maxTokens, strata_context_size: contextSize, prompt_bytes: Buffer.byteLength(prompt), results }, null, 2));
}

main().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
