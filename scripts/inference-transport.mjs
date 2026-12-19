import { measureChat, measureStream, metricsKeys, parseDaemon, request } from "./strata-hardware-smoke.mjs";

const fields = [...metricsKeys, "reasoning_tokens"];
const object = value => value && typeof value === "object" && !Array.isArray(value);

// Match the daemon’s openai_stream.rs and InferenceTiming::record_native.
// Do not substitute the number of chunks, words or bytes for token counts.
function metrics({ usage, timings }) {
  const cached = [timings?.cache_n, usage?.prompt_tokens_details?.cached_tokens, usage?.cached_prompt_tokens]
    .filter(n => n != null);
  if (new Set(cached).size > 1) throw new Error("Conflicting cache counts");
  return {
    event: "metrics",
    prompt_tokens: usage?.prompt_tokens,
    completion_tokens: usage?.completion_tokens,
    total_tokens: usage?.total_tokens,
    cached_prompt_tokens: cached[0],
    reasoning_tokens: usage?.completion_tokens_details?.reasoning_tokens,
    generation_tps: timings?.predicted_per_second ?? usage?.generation_tps,
    decode_duration_ms: timings?.predicted_ms ?? usage?.decode_duration_ms,
    prompt_tps: timings?.prompt_per_second ?? usage?.prompt_tps,
    prefill_duration_ms: timings?.prompt_ms ?? usage?.prefill_duration_ms,
    draft_tokens: timings?.draft_n,
    accepted_draft_tokens: timings?.draft_n_accepted,
    peak_memory_gb: usage?.peak_memory_gb,
  };
}

async function* openaiEvents(lines) {
  let data = "";
  let finish = null;
  for await (const line of lines) {
    if (line.startsWith("data:")) {
      data += line.slice(5).replace(/^ /, "") + "\n";
      if (data.length > 1_048_576) throw new Error("Oversized SSE event");
      continue;
    }
    if (/^event:\s*error\s*$/.test(line)) throw new Error("OpenAI stream reported an error");
    if (line || !data) continue;
    if (data.trim() === "[DONE]") {
      yield { event: "done", finish_reason: finish };
      return;
    }
    const chunk = JSON.parse(data);
    data = "";
    if (chunk?.error != null) throw new Error("OpenAI stream reported an error");
    const choices = chunk?.choices;
    if (!Array.isArray(choices) || choices.length > 1) throw new Error("Invalid OpenAI choices");
    if ([chunk.usage, chunk.timings].some(value => value != null && !object(value))) {
      throw new Error("Invalid OpenAI metrics");
    }
    if (choices.length) {
      const choice = choices[0];
      if (!object(choice) || (choice.index ?? 0) !== 0 || finish !== null) throw new Error("Unexpected OpenAI choice");
      const delta = choice.delta ?? {};
      if (!object(delta) || delta.tool_calls || delta.function_call ||
        [delta.content, delta.reasoning_content, delta.reasoning].some(v => v != null && typeof v !== "string")) {
        throw new Error("Expected a text-only OpenAI response");
      }
      const reasoning = delta.reasoning_content || delta.reasoning;
      if (reasoning) yield { event: "thinking_delta", delta: reasoning };
      if (delta.content) yield { event: "answer_delta", delta: delta.content };
      finish = choice.finish_reason ?? null;
    }
    if (chunk.usage || chunk.timings) yield metrics(chunk);
  }
}

// Never return private reasoning text. The caller grades 'answer' in memory
// and persists only the digest, checks, timings and reported counters.
export async function measure({ protocol, origin, model }, { messages, cap }, signal) {
  const url = parseDaemon(origin).origin;
  if (typeof model !== "string" || !model.trim()) throw new Error("Missing model ID");
  if (!messages?.length || !Array.isArray(messages) || !Number.isSafeInteger(cap) || cap < 1) {
    throw new Error("Invalid chat workload");
  }
  signal?.throwIfAborted();
  let answer = "";
  let thinking = false;
  let finish = null;
  let nativeCounts;
  let cachedTokens;
  const onAnswer = delta => { answer += delta; };
  function onEvent(event) {
    if (typeof event?.event !== "string" || event.event === "error" || event.status === "error") {
      throw new Error("Chat stream reported an error");
    }
    if (event.delta != null && typeof event.delta !== "string") throw new Error("Invalid chat delta");
    for (const key of fields) {
      const value = event[key];
      if (value == null) continue;
      if (!Number.isFinite(value) || value < 0 || (key.endsWith("_tokens") && !Number.isSafeInteger(value))) {
        throw new Error("Invalid " + key);
      }
    }
    if (event.cached_prompt_tokens != null) {
      cachedTokens ??= event.cached_prompt_tokens;
      if (cachedTokens !== event.cached_prompt_tokens) throw new Error("Conflicting cache counts");
    }
    if (event.airllm_used || event.status === "fallback_airllm") throw new Error("Unexpected AirLLM fallback");
    if (event.reasoning_tokens > 0 || (event.event === "thinking_delta" && event.delta)) thinking = true;
    if (event.event === "metrics") nativeCounts = event;
    if (event.event === "done") {
      finish = event.finish_reason ?? event.message ?? null;
      if (finish !== null && (typeof finish !== "string" || !/^[a-z0-9_-]{1,40}$/i.test(finish))) {
        throw new Error("Invalid finish reason");
      }
    }
  }
  const options = { signal, precise: true, onEvent, redactErrors: true };
  let result;
  if (protocol === "daemon") {
    result = await measureChat(url, model, messages, cap, onAnswer, { ...options, direct: true });
    // MLX substitutes word counts in 'done' if mlx_lm omits its token metrics.
    if (model.startsWith("mlx::")) {
      for (const key of ["prompt_tokens", "completion_tokens"]) {
        if (nativeCounts?.[key] !== result.reported[key]) {
          delete result.reported[key];
          delete result.reported.total_tokens;
        }
      }
    }
  } else if (protocol === "openai") {
    // Disable thinking on the server. There is no portable template override.
    const started = performance.now();
    const response = await request(url, "/v1/chat/completions", {
      model, messages, temperature: 0, max_tokens: cap, stream: true, stream_options: { include_usage: true },
    }, options);
    if (response.headers.get("content-type")?.split(";")[0].trim() !== "text/event-stream" || !response.body) {
      await response.body?.cancel();
      throw new Error("Expected an OpenAI SSE stream");
    }
    result = await measureStream(response, started, onAnswer, { ...options, events: openaiEvents });
  } else {
    throw new Error("Expected daemon or openai protocol");
  }
  return { ...result, answer, finish_reason: finish, thinking: thinking || /<\/?think>/i.test(answer) };
}
