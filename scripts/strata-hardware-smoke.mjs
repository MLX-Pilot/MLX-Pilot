#!/usr/bin/env node

// With the MLX-Pilot daemon running and the GGUF installed:
// node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11436 --model path/model.gguf --repeats 5
// Repeat --model for more Strata models. Add --compare llama::path/model.gguf for an existing engine.
// Use --context 16384 to set Strata's context limit, --prompt-file for longer prompts, and --max-tokens for output.
// Writes JSON to stdout. Runs one warm-up per model. Stops Strata before the comparison runs, if requested.

import { readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { createInterface } from "node:readline";
import { Readable } from "node:stream";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

export const defaultPrompt = "In one short paragraph, explain why local inference tools measure prompt processing and answer generation separately.";
export const metricsKeys = ["prompt_tokens", "cached_prompt_tokens", "completion_tokens", "total_tokens", "prompt_tps", "generation_tps", "peak_memory_gb", "latency_ms", "decode_duration_ms", "prefill_duration_ms", "draft_tokens", "accepted_draft_tokens"];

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

export function parseDaemon(value) {
  const daemon = new URL(value);
  if (daemon.protocol !== "http:" || !["127.0.0.1", "[::1]", "localhost"].includes(daemon.hostname)
    || daemon.username || daemon.password || daemon.pathname !== "/" || daemon.search || daemon.hash) {
    throw new Error("--daemon must be a loopback HTTP origin");
  }
  return daemon;
}

export async function request(daemon, route, payload, { signal, redactErrors } = {}) {
  const timeout = AbortSignal.timeout(900_000);
  const response = await fetch(`${daemon}${route}`, {
    method: payload === undefined ? "GET" : "POST",
    headers: payload === undefined ? {} : { "Content-Type": "application/json" },
    body: payload === undefined ? undefined : JSON.stringify(payload),
    redirect: "error",
    signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
  });
  if (!response.ok) {
    const message = `${route} returned HTTP ${response.status}`;
    if (!redactErrors) throw new Error(message + ": " + (await response.text()).slice(0, 500));
    await response.body?.cancel();
    throw new Error(message);
  }
  return response;
}

export async function measureChat(daemon, modelId, prompt, maxTokens, onAnswerDelta, options = {}) {
  const started = performance.now();
  const response = await request(daemon, "/chat/stream", {
    model_id: modelId,
    messages: Array.isArray(prompt) ? prompt : [{ role: "user", content: prompt }],
    // Keep Strata benchmarks in direct-answer mode regardless of the chat default.
    options: { temperature: 0, max_tokens: maxTokens, ...((options.direct || modelId.startsWith("strata::")) && { thinking: false }) },
  }, options);
  if (!response.headers.get("content-type")?.startsWith("application/x-ndjson") || !response.body) {
    await response.body?.cancel();
    throw new Error("The daemon did not return a chat event stream");
  }
  return measureStream(response, started, onAnswerDelta, options);
}

async function* ndjson(lines) {
  for await (const line of lines) {
    if (line.trim()) yield JSON.parse(line);
  }
}

// Use one client clock and the same answer hashing for all streaming protocols.
export async function measureStream(response, started, onAnswerDelta, { events = ndjson, onEvent, precise, redactErrors } = {}) {
  const input = Readable.fromWeb(response.body);
  const lines = createInterface({ input, crlfDelay: Infinity });
  let firstOutputMs;
  let firstAnswerMs;
  const usage = {};
  const hash = createHash("sha256");
  try {
    for await (const event of events(lines)) {
      const ms = performance.now() - started;
      const elapsed = precise ? ms : Math.round(ms);
      onEvent?.(event);
      if (event.event === "error") throw new Error(event.message || "Chat stream reported an error");
      if (typeof event.delta === "string" && event.delta.length) {
        if (event.event === "answer_delta" || event.event === "thinking_delta") firstOutputMs ??= elapsed;
        if (event.event === "answer_delta") {
          hash.update(event.delta);
          onAnswerDelta?.(event.delta);
          if (event.delta.trim()) firstAnswerMs ??= elapsed;
        }
      }
      for (const key of metricsKeys) {
        if (Number.isFinite(event[key])) usage[key] = event[key];
      }
      if (event.event === "done") {
        if (firstAnswerMs === undefined) throw new Error("Chat completed without answer content");
        return { client_first_output_ms: firstOutputMs, client_first_answer_ms: firstAnswerMs, client_completion_ms: elapsed, answer_sha256: hash.digest("hex"), reported: usage };
      }
    }
    throw new Error("Chat stream ended before completion");
  } catch (error) {
    if (redactErrors && error instanceof SyntaxError) throw new SyntaxError("Invalid chat stream JSON");
    throw error;
  } finally {
    lines.close();
    input.destroy();
  }
}

export async function smoke(args) {
  const { values } = parseArgs({ args, options: {
    daemon: { type: "string", default: "http://127.0.0.1:11436" },
    model: { type: "string", multiple: true },
    compare: { type: "string", multiple: true, default: [] },
    repeats: { type: "string", default: "3" },
    context: { type: "string" },
    drafting: { type: "string" },
    "keep-running": { type: "boolean" },
    "prompt-file": { type: "string" },
    "max-tokens": { type: "string", default: "512" },
    help: { type: "boolean", short: "h" },
  } });
  if (values.help) {
    console.log("node scripts/strata-hardware-smoke.mjs --model path/model.gguf [--daemon http://127.0.0.1:11436] [--compare llama::path/model.gguf] [--repeats 3] [--context 4096..131072] [--prompt-file file.txt] [--max-tokens 512] [--drafting auto|off|mtp|dflash2] [--keep-running]");
    return;
  }
  if (!values.model?.length) throw new Error("Pass at least one installed Strata model with --model");
  const daemon = parseDaemon(values.daemon);
  if (values.drafting !== undefined && !["auto", "off", "mtp", "dflash2"].includes(values.drafting)) throw new Error("Invalid --drafting");
  if (values.drafting && (values.model.length !== 1 || values.compare.length)) throw new Error("Drafting benchmark requires one model and no --compare");
  if (values["keep-running"] && !values.drafting) throw new Error("--keep-running requires --drafting");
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
    let ownedUrl;
    if (artifact !== undefined) {
      const previous = await (await request(daemon.origin, "/runtime/strata")).json();
      if (values.drafting && !["not_installed", "stopped", "failed"].includes(previous.phase)) throw new Error("Stop Strata before each drafting run");
      const started = performance.now();
      const current = await (await request(daemon.origin, "/runtime/strata/start", {
        model_id: artifact, context_size: contextSize, drafting: values.drafting,
      })).json();
      if (current.phase !== "ready") throw new Error(current.message || `Strata did not become ready for ${artifact}`);
      strataActive = true;
      if (values.drafting) ownedUrl = current.base_url;
      result.strata_start = {
        elapsed_ms: Math.round(performance.now() - started),
        profile_prepare_duration_ms: current.profile_prepare_duration_ms,
        model_load_duration_ms: current.model_load_duration_ms,
        previous_phase: previous.phase, version: current.version, context: current.context,
        launch_profile: current.launch_profile, drafting_decision: current.drafting_decision,
      };
    } else if (strataActive) {
      const stopped = await (await request(daemon.origin, "/runtime/strata/stop", {})).json();
      if (stopped.phase !== "stopped") throw new Error(stopped.message || "Strata did not stop before the comparison");
      strataActive = false;
    }

    try {
      const decision = result.strata_start?.drafting_decision;
      if (values.drafting && values.drafting !== "auto" &&
          (decision?.effective !== values.drafting || decision.source !== "manual")) {
        throw new Error("Strata did not confirm the requested drafting mode");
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
      if (values.drafting) {
        const after = await (await request(daemon.origin, "/runtime/strata?verify_drafting=true")).json();
        const verified = after.drafting_decision;
        if (!ownedUrl || after.phase !== "ready" || after.base_url !== ownedUrl ||
            after.context !== result.strata_start.context || !decision || !verified ||
            verified.fingerprint !== decision.fingerprint || verified.effective !== decision.effective ||
            verified.engine_generation !== decision.engine_generation) {
          throw new Error("Strata changed during the benchmark");
        }
        result.verified_drafting = verified;
      }
    } finally {
      if (ownedUrl && !values["keep-running"]) {
        const active = await (await request(daemon.origin, "/runtime/strata")).json();
        if (active.base_url === ownedUrl) {
          const stopped = await (await request(daemon.origin, "/runtime/strata/stop", {})).json();
          if (stopped.phase !== "stopped") throw new Error("Strata did not stop after benchmark");
        }
      }
    }
    results.push(result);
  }

  return { repeats, max_tokens: maxTokens, strata_context_size: contextSize, prompt_bytes: Buffer.byteLength(prompt), prompt_sha256: createHash("sha256").update(prompt).digest("hex"), requested_drafting: values.drafting, results };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  smoke(process.argv.slice(2)).then(report => {
    if (report) console.log(JSON.stringify(report, null, 2));
  }).catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
