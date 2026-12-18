import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { test } from "node:test";
import { probe } from "./strata-profile-probe.mjs";

const model = "strata::fixture.gguf";
const sha = text => createHash("sha256").update(text).digest("hex");
const answers = [" **90**.<|im_end|>", "`79`", "```text\n15\n```", "10", "CIDADÃOS", "**Faltam.**", "4971", "Verde<|endoftext|>"];

async function fixture(t, change = () => {}) {
  const requests = [];
  const server = createServer(async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    const i = requests.length;
    const { model_id, messages, options } = JSON.parse(body);
    requests.push({ path: req.url, model_id, prompt: messages[0].content, ...options });
    const sample = {
      answer: answers[i - 12] ?? "Texto gerado somente para o teste",
      usage: {
        prompt_tokens: 41, cached_prompt_tokens: i > 0 && i < 4 ? 36 : 0,
        completion_tokens: i < 12 ? options.max_tokens : 4,
        generation_tps: 80, prompt_tps: 500,
      },
    };
    change(i, sample);
    res.writeHead(200, { "Content-Type": "application/x-ndjson" });
    for (const delta of [sample.answer.slice(0, 2), sample.answer.slice(2)]) {
      res.write(JSON.stringify({ event: "answer_delta", delta }) + "\n");
    }
    res.end(JSON.stringify({ event: "done", ...sample.usage }) + "\n");
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  t.after(() => server.close());
  return { requests, url: "http://127.0.0.1:" + server.address().port };
}

test("profile probe reproduces the reference prompts and returns only metrics, hashes and grades", async t => {
  const { url, requests } = await fixture(t);
  const result = await probe(url, model);
  assert.equal(requests.length, 20);
  assert(requests.every(r => r.path === "/chat/stream" && r.model_id === model && r.temperature === 0 && r.thinking === false));
  assert.deepEqual(requests.map(r => r.max_tokens), [...Array(4).fill(64), ...Array(8).fill(128), ...Array(8).fill(32)]);
  assert.equal(sha(requests.slice(0, 12).map(r => r.prompt).join("\0")), "d05e4148b2100a0905320a0d72e935f980c8573aea5590cb7317456768889693");
  assert.deepEqual(Object.keys(result), ["short", "long", "repeat", "quality"]);
  assert.deepEqual(Object.values(result).map(rows => rows.length), [5, 3, 3, 8]);
  assert.deepEqual(result.repeat.map(row => row.cached), [36, 36, 36]);
  assert.deepEqual(result.quality.map(row => row.hash), answers.map(sha));
  assert(result.quality.every(row => row.ok === true));
  for (const [group, rows] of Object.entries(result)) {
    for (const row of rows) {
      const { ttft, total, ...metrics } = row;
      assert(ttft >= 0 && total >= ttft);
      assert.deepEqual(metrics, {
        decode: 80, prefill: 500, prompt: 41, cached: group === "repeat" ? 36 : 0,
        tokens: { short: 128, long: 128, repeat: 64, quality: 4 }[group],
        hash: group === "quality" ? row.hash : sha("Texto gerado somente para o teste"),
        ...(group === "quality" && { ok: true }),
      });
    }
  }
});

test("quality rejects ambiguous and incorrect answers without exposing them", async t => {
  const { url } = await fixture(t, (i, sample) => {
    if (i === 12) sample.answer = "90 ou 91";
    if (i === 13) sample.answer = "78";
    delete sample.usage.prompt_tps;
  });
  const { quality } = await probe(url, model);
  assert.deepEqual(quality.map(r => r.ok), [false, false, true, true, true, true, true, true]);
  assert(!("prefill" in quality[0]));
});

test("draft counters are optional and only retained as a consistent pair", async t => {
  const { url } = await fixture(t, (i, sample) => {
    sample.usage.draft_tokens = 45;
    sample.usage.accepted_draft_tokens = i === 4 ? 33 : 50;
  });
  const { short } = await probe(url, model);
  assert.equal(short[0].drafts, 45);
  assert.equal(short[0].accepted, 33);
  assert(!("drafts" in short[1]) && !("accepted" in short[1]));
});

test("probe rejects nonlocal daemons and unqualified model IDs before measuring", async () => {
  await assert.rejects(probe("http://example.invalid", model), /loopback/);
  await assert.rejects(probe("http://127.0.0.1", "fixture.gguf"), /qualified Strata/);
});

for (const [change, error] of [
  [{ completion_tokens: 127 }, /Short benchmark output/],
  [{ cached_prompt_tokens: 10 }, /Unexpected prompt cache hit/],
  [{ cached_prompt_tokens: undefined }, /invalid Strata token metrics/],
  [{ generation_tps: 0 }, /invalid Strata token metrics/],
]) {
  test("reject invalid performance sample " + Object.keys(change)[0], async t => {
    const { url } = await fixture(t, (i, sample) => {
      if (i === 4) Object.assign(sample.usage, change);
    });
    await assert.rejects(probe(url, model), error);
  });
}
