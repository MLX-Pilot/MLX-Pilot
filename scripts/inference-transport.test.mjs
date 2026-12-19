import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { test } from "node:test";
import { measure } from "./inference-transport.mjs";

const messages = [
  { role: "user", content: "Cor?" },
  { role: "assistant", content: "Azul." },
  { role: "user", content: "Em francês?" },
];
const task = { messages, cap: 16 };
const digest = text => createHash("sha256").update(text).digest("hex");
const sse = data => "data: " + JSON.stringify(data) + "\n\n";
const done = "data: [DONE]\n\n";
const answer = sse({ choices: [{ delta: { content: "bleu" }, finish_reason: "stop" }] });

async function fixture(t, protocol, respond) {
  const requests = [];
  const server = createServer(async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    requests.push({ url: req.url, body: JSON.parse(body) });
    res.setHeader("Content-Type", protocol === "daemon" ? "application/x-ndjson" : "text/event-stream; charset=utf-8");
    respond(res);
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  t.after(() => {
    server.closeAllConnections();
    server.close();
  });
  const origin = "http://127.0.0.1:" + server.address().port;
  return { requests, target: { protocol, origin, model: "my-local/model:1" } };
}

test("daemon forwards history, excludes thinking and status from visible TTFT", async t => {
  const { requests, target } = await fixture(t, "daemon", res => res.end([
    { event: "status", status: "thinking" },
    { event: "thinking_delta", delta: "private" },
    { event: "answer_delta", delta: " " },
    { event: "answer_delta", delta: "bleu" },
    { event: "metrics", prompt_tokens: 20, completion_tokens: 2, peak_memory_gb: 1.5 },
    { event: "done", message: "length", cached_prompt_tokens: 0, generation_tps: 100 },
  ].map(item => JSON.stringify(item)).join("\n")));
  const result = await measure(target, task);
  assert.deepEqual(requests, [{ url: "/chat/stream", body: {
    model_id: target.model, messages, options: { temperature: 0, thinking: false, max_tokens: 16 },
  } }]);
  assert.equal(result.finish_reason, "length");
  assert.equal(result.thinking, true);
  assert.equal(result.answer, " bleu");
  assert.equal(result.answer_sha256, digest(result.answer));
  assert(!JSON.stringify(result).includes("private"));
  assert.deepEqual(result.reported, {
    prompt_tokens: 20, completion_tokens: 2, cached_prompt_tokens: 0, peak_memory_gb: 1.5, generation_tps: 100,
  });
  assert(result.client_first_output_ms > 0 && result.client_first_output_ms < result.client_first_answer_ms);
  assert(result.client_first_answer_ms <= result.client_completion_ms);
});

test("daemon MLX discards counts derived from words while preserving native counters", async t => {
  const { target } = await fixture(t, "daemon", res => res.end([
    '{"event":"answer_delta","delta":"bleu"}',
    '{"event":"metrics","completion_tokens":3}',
    '{"event":"done","prompt_tokens":1,"completion_tokens":3,"total_tokens":4}',
  ].join("\n")));
  const result = await measure({ ...target, model: "mlx::model" }, task);
  assert.equal(result.finish_reason, null);
  assert.deepEqual(result.reported, { completion_tokens: 3 });
});

test("OpenAI parses split UTF-8, multiline events, usage after finish, native timings", async t => {
  const { requests, target } = await fixture(t, "openai", res => {
    res.write(": keepalive\r\n\r\ndata: {\"choices\":[\r\ndata: {\"delta\":{\"role\":\"assistant\",\"content\":null}}]}\r\n\r\n");
    const bytes = Buffer.from(sse({ choices: [{ delta: { content: "céu" }, finish_reason: "stop" }] }));
    const split = bytes.indexOf("é") + 1;
    res.write(bytes.subarray(0, split));
    res.write(bytes.subarray(split));
    res.end(sse({
      choices: [],
      usage: { prompt_tokens: 35, completion_tokens: 2, prompt_tokens_details: { cached_tokens: 1 } },
      timings: { predicted_per_second: 100, predicted_ms: 20, prompt_ms: 10, draft_n: 3, draft_n_accepted: 2 },
    }) + done);
  });
  const result = await measure(target, task);
  assert.deepEqual(requests, [{ url: "/v1/chat/completions", body: {
    model: target.model, messages, max_tokens: 16, stream: true, temperature: 0, stream_options: { include_usage: true },
  } }]);
  assert.equal(result.finish_reason, "stop");
  assert.equal(result.thinking, false);
  assert.equal(result.answer, "céu");
  assert.equal(result.answer_sha256, digest("céu"));
  assert.deepEqual(result.reported, {
    prompt_tokens: 35, completion_tokens: 2, cached_prompt_tokens: 1, generation_tps: 100,
    decode_duration_ms: 20, prefill_duration_ms: 10, draft_tokens: 3, accepted_draft_tokens: 2,
  });
  assert(result.client_completion_ms >= result.client_first_answer_ms);
});

test("OpenAI reasoning is detected without inventing usage or leaking private deltas", async t => {
  const { target } = await fixture(t, "openai", res => {
    res.end(sse({ choices: [{ delta: { reasoning_content: "private" } }] }) + answer + done);
  });
  const result = await measure(target, task);
  assert.equal(result.thinking, true);
  assert.equal(result.answer, "bleu");
  assert.deepEqual(result.reported, {});
});

test("the SSE terminator alone does not establish the finish reason", async t => {
  const { target } = await fixture(t, "openai", res => {
    res.end(sse({ choices: [{ delta: { content: "bleu" } }] }) + done);
  });
  assert.equal((await measure(target, task)).finish_reason, null);
});

test("origin, model and protocol are validated before posting", async () => {
  const target = { protocol: "openai", model: "model", origin: "http://127.0.0.1" };
  for (const origin of ["https://example.com", "http://user@localhost", "http://localhost/v1", "http://localhost/?token"]) {
    await assert.rejects(measure({ ...target, origin }, task), /loopback/);
  }
  await assert.rejects(measure({ ...target, model: " " }, task), /model/);
  await assert.rejects(measure({ ...target, protocol: "bad" }, task), /protocol/);
});

for (const [protocol, response, error] of [
  ["daemon", '{"event":"answer_delta","delta":"partial"}\n', /before completion/],
  ["daemon", '{"event":"error","message":"failed"}\n', /stream reported/],
  ["daemon", '{"event":"done","airllm_used":true}\n', /fallback/],
  ["daemon", '{"event":"answer_delta","delta":42}\n', /delta/],
  ["daemon", '{"event":"done","prompt_tokens":2.5}\n', /prompt_tokens/],
  ["daemon", '{"event":"metrics","cached_prompt_tokens":12}\n{"event":"done","cached_prompt_tokens":0}\n', /Conflicting/],
  ["openai", answer, /before completion/],
  ["openai", answer + "data: [DONE]\n", /before completion/],
  ["openai", done, /without answer/],
  ["openai", sse({ error: {} }) + done, /reported an error/],
  ["openai", sse({ choices: [{}, {}] }) + done, /choices/],
  ["openai", sse({ choices: [{ delta: { content: [] } }] }) + done, /text-only/],
  ["openai", sse({ choices: [{ delta: { reasoning_content: 0 } }] }) + done, /text-only/],
  ["openai", sse({ choices: [], usage: { completion_tokens: "1" } }) + done, /completion_tokens/],
  ["openai", sse({ choices: [], usage: { cached_prompt_tokens: 0 }, timings: { cache_n: 2 } }) + done, /Conflicting/],
  ["openai", "data: {\n\n" + done, SyntaxError],
]) {
  test(protocol + " rejects " + JSON.stringify(response.slice(-90)), async t => {
    const { target } = await fixture(t, protocol, res => res.end(response));
    await assert.rejects(measure(target, task), error);
  });
}

for (const protocol of ["daemon", "openai"]) {
  test(protocol + " redacts HTTP and malformed JSON bodies", async t => {
    const http = await fixture(t, protocol, res => res.writeHead(503).end("private"));
    await assert.rejects(measure(http.target, task), e => /HTTP 503/.test(e.message) && !e.message.includes("private"));
    const bad = await fixture(t, protocol, res => res.end(protocol === "daemon" ? "private\n" : "data: private\n\n"));
    await assert.rejects(measure(bad.target, task), { message: "Invalid chat stream JSON" });
  });

  test(protocol + " never follows redirects", async t => {
    const { requests, target } = await fixture(t, protocol, res => res.writeHead(307, { Location: "/redirect" }).end());
    await assert.rejects(measure(target, task), /fetch failed/);
    assert.equal(requests.length, 1);
  });

  test(protocol + " aborts a stalled body", { timeout: 3_000 }, async t => {
    const controller = new AbortController();
    const { target } = await fixture(t, protocol, res => {
      res.write(protocol === "openai" ? answer : '{"event":"answer_delta","delta":"partial"}\n');
      setTimeout(() => controller.abort(), 50);
    });
    await assert.rejects(measure(target, task, controller.signal), { name: "AbortError" });
  });
}
