import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { suiteHash } from "./inference-run.mjs";
import { workloads } from "./inference-workloads.mjs";

const command = fileURLToPath(new URL("./inference-bench.mjs", import.meta.url));
const cli = (...args) => promisify(execFile)(process.execPath, [command, ...args]);
const hash = data => createHash("sha256").update(data).digest("hex");
const tasks = workloads();

const products = JSON.stringify(Array.from({ length: 60 }, (_, i) => ({
  id: i, nome: "Product " + i, estoque: 10, preco: 1.5,
})));
const answers = {
  quality: ["90", "79", "15", "10", "cidadãos", "faltam", "4971", "verde"],
  json: [products, products, products],
  code: ["return sum(x for x in xs if x % 2 == 0)", "return xs.filter(x => x > 0).map(x => x * 2);",
    "SELECT setor, COUNT(*) FROM pedidos GROUP BY setor ORDER BY setor;"],
  reasoning: ["270", "11:38", "BCD"],
  conversation: ["Lia, sua reserva é quinta às 15h.", "chá verde", "Recife | 4 | janela"],
  documents: ["A-72", "B-35", "147"],
};

async function serverFor(t, protocol) {
  const requests = [];
  const server = createServer(async (req, res) => {
    let body = "";
    for await (const chunk of req) body += chunk;
    const task = tasks[requests.length];
    requests.push({ url: req.url, body: JSON.parse(body) });
    const answer = answers[task.group]?.[Number(task.id.split("-")[1]) - 1] ?? "private generated text";
    const usage = { prompt_tokens: 100, completion_tokens: task.kind === "speed" ? task.cap : 10,
      cached_prompt_tokens: task.group === "repeat" ? 30 : 0 };
    if (protocol === "daemon") {
      res.writeHead(200, { "Content-Type": "application/x-ndjson" });
      res.write(JSON.stringify({ event: "answer_delta", delta: answer }) + "\n");
      res.end(JSON.stringify({ event: "done", ...usage }) + "\n");
    } else {
      res.writeHead(200, { "Content-Type": "text/event-stream" });
      const finish_reason = task.kind === "speed" ? "length" : "stop";
      res.write("data: " + JSON.stringify({ choices: [{ delta: { content: answer }, finish_reason }] }) + "\n\n");
      res.end("data: " + JSON.stringify({ choices: [], usage }) + "\n\ndata: [DONE]\n\n");
    }
  });
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  t.after(() => server.close());
  return { requests, origin: "http://127.0.0.1:" + server.address().port };
}

async function temporary(t) {
  const root = await mkdtemp(join(tmpdir(), "inference-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  return name => join(root, name);
}

test("offline plan has the exact public task identities", async () => {
  const plan = JSON.parse((await cli("plan")).stdout);
  assert.equal(plan.suite_sha256, suiteHash);
  assert.deepEqual(plan.tasks.map(r => r.id), tasks.map(r => r.id));
  assert(!(JSON.stringify(plan).includes("messages")));
});

for (const protocol of ["daemon", "openai"]) {
  test("CLI replays the entire corpus on " + protocol + " with no engine lifecycle access", async t => {
    const file = await temporary(t);
    const { requests, origin } = await serverFor(t, protocol);
    await writeFile(file("one"), "weights-1");
    await writeFile(file("two"), "weights-2");
    const args = ["run", "--protocol", protocol, "--origin", origin, "--model", "local-id",
      "--engine", "fixture-1", "--quant", "q4", "--machine", "local",
      "--weights", file("one"), "--weights", file("two"), "--output", file("report.json")];
    const { stdout } = await cli(...args);
    const summary = JSON.parse(stdout);
    const raw = await readFile(file("report.json"), "utf8");
    const report = JSON.parse(raw);
    assert.equal(requests.length, 37);
    for (const [i, { url, body }] of requests.entries()) {
      assert.equal(url, protocol === "daemon" ? "/chat/stream" : "/v1/chat/completions");
      assert.deepEqual(body.messages, tasks[i].messages);
      assert.equal((body.options ?? body).max_tokens, tasks[i].cap);
      assert.equal(body.model_id ?? body.model, "local-id");
    }
    assert.deepEqual(report.model.artifacts.map(a => a.sha256), ["weights-1", "weights-2"].map(hash));
    assert(report.samples.every(r => r.ok));
    assert.equal(summary.groups.json.correct, 3);
    assert.equal(summary.groups.quality.correct, 8);
    assert.equal(summary.issues.length, 1); // No PID or GPU supplied.
    assert.match(summary.issues[0], /Memory/);
    for (const secret of ["private generated text", "Product 1", "local-id", "weights-1", "Frota Alfa", file("one")]) {
      assert(!raw.includes(secret) && !stdout.includes(secret));
    }
    assert.deepEqual(JSON.parse((await cli("summary", "--input", file("report.json"))).stdout), summary);
    const view = (await cli("summary", "--input", file("report.json"), "--markdown")).stdout;
    assert.match(view, /Comparação bloqueada/);
    assert(view.includes("| JSON | Medição | 3 | 3 |"));
    await assert.rejects(cli(...args), /EEXIST/);
    assert.equal(requests.length, 37);
    assert.equal(await readFile(file("report.json"), "utf8"), raw);

    // Use controlled clocks and sensors for a deterministic CLI decision.
    const flags = ["--baseline", "--candidate", "--confirm", "--control"];
    const inputs = flags.flatMap((flag, i) => [flag, file(String(i))]);
    for (let i = 0; i < 4; i++) {
      const candidate = i === 1 || i === 2;
      report.run_id = String(i);
      report.runtime.engine = candidate ? "B" : "A";
      report.started_at = new Date(i * 200000).toISOString();
      report.finished_at = new Date(i * 200000 + 150000).toISOString();
      report.collectors.pid = 1;
      report.memory.peak_rss_mib = 100;
      for (const row of report.samples) {
        row.first_output_ms = 5;
        row.ttft_ms = 10;
        row.total_ms = candidate ? 900 : 1000;
      }
      await writeFile(file(String(i)), JSON.stringify(report));
    }
    const decision = await cli("compare", ...inputs, "--output", file("result"));
    assert.equal(JSON.parse(decision.stdout).status, "approved");
    const comparison = (await cli("compare", ...inputs, "--markdown")).stdout;
    assert(comparison.includes("Aprovado") && comparison.includes("B2 frente a A2") && comparison.includes("+11,1%"));
    assert.deepEqual(JSON.parse(await readFile(file("result"), "utf8")), JSON.parse(decision.stdout));
    await assert.rejects(cli("compare", ...inputs.slice(0, 4)), { code: 3 });
    report.memory.peak_rss_mib = 10;
    await writeFile(file("3"), JSON.stringify(report));
    await assert.rejects(cli("compare", ...inputs), { code: 2 });
    await assert.rejects(cli("compare", ...inputs.slice(0, 6)), { code: 1 });
  });
}
