import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { test } from "node:test";
import { workloads, checkAnswer } from "./inference-workloads.mjs";

const tasks = workloads();
const check = (id, answer) => checkAnswer(tasks.find(t => t.id === id), answer);
const sha = text => createHash("sha256").update(text).digest("hex");

test("reproducible corpus preserves the original probe order, text and caps", () => {
  assert.equal(new Set(tasks.map(t => t.id)).size, 37);
  assert.equal(sha(JSON.stringify(tasks)), "fa96d8445c242f6634304c977a32aa95a1c2122be521acd2c60cb56d4a7869c8");
  assert.equal(sha(tasks.slice(0, 12).map(t => t.messages[0].content).join("\0")),
    "d05e4148b2100a0905320a0d72e935f980c8573aea5590cb7317456768889693");
  assert.deepEqual(tasks.slice(0, 20).map(t => t.cap), [...Array(4).fill(64), ...Array(8).fill(128), ...Array(8).fill(32)]);
  assert.deepEqual(tasks.slice(20, 23).map(t => t.cap), [3072, 3072, 3072]);
  const other = workloads();
  other[0].messages[0].content = "changed";
  assert.deepEqual(tasks, workloads());
  for (const task of tasks) {
    assert.equal(checkAnswer(task, " \n"), false);
    assert.equal(checkAnswer(task, null), false);
    assert(!("check" in task) && !("expected" in task));
    if (task.group === "conversation") {
      assert(task.messages.length >= 3);
      assert.equal(task.messages.at(-1).role, "user");
      task.messages.forEach((m, i) => assert.equal(m.role, i % 2 ? "assistant" : "user"));
    }
    if (task.group === "documents") assert.equal(task.messages[0].content.match(/^Remessa /gm).length, 80);
  }
});

test("probe answers keep the calibrator's normalization and reject additional claims", () => {
  const answers = [" **90**.<|im_end|>", "`79`", "```text\n15\n```", "10", "CIDADÃOS", "**Faltam.**", "4971", "Verde<|endoftext|>"];
  for (const [i, answer] of answers.entries()) {
    assert(check("quality-" + (i + 1), answer));
    assert(!check("quality-" + (i + 1), answer + " ou 42"));
  }
});

test("product lists require 60 complete, distinct and correctly typed records", () => {
  const list = Array.from({ length: 60 }, (_, i) => ({ id: i + 1, nome: "Caixa " + i, estoque: i, preco: 1.25 }));
  const json = JSON.stringify(list);
  for (const id of ["json-1", "json-2", "json-3"]) {
    assert(check(id, json));
    assert(check(id, json.replace("Caixa 0", 'Etiqueta: \\"Caixa 0\\"')));
    assert(!check(id, json.replace('"id":1', '"id":2,"id":1')));
    assert(check(id, "```json\n" + json + "\n```"));
    for (const bad of [json.slice(0, -1), "Lista: " + json, "{}", "[null]", JSON.stringify(list.slice(1)), json.replace("1.25", "1e400")]) {
      assert(!check(id, bad));
    }
    for (const change of [{ id: 2 }, { id: "1" }, { nome: " CAIXA   1 " }, { nome: " " }, { estoque: -1 },
      { estoque: 0.5 }, { estoque: undefined }, { preco: "1.25" }, { extra: 0 }]) {
      assert(!check(id, JSON.stringify([{ ...list[0], ...change }, ...list.slice(1)])));
    }
  }
});

test("constrained Python, JS and SQL completions need the requested operations and no extra code", () => {
  for (const [id, answer, wrong] of [
    ["code-1", "return sum(x for x in xs if x%2==0)", "return sum(x for x in xs if x%2==1)"],
    ["code-2", "return xs.filter((x) => x > 0).map(x=>x*2);", "return xs.filter(x=>x>=0).map(x=>x*2);"],
    ["code-3", "select setor, count(*) from pedidos group by setor order by setor ASC;", "select setor, count(*) from pedidos group by setor order by setor DESC;"],
  ]) {
    assert(check(id, answer));
    assert(check(id, "```\n" + answer + "\n```"));
    assert(!check(id, answer + "\nextra()"));
    assert(!check(id, wrong));
  }
});

test("reasoning, dialogue and retrieval use exact answers, including revision and formatting", () => {
  for (const [group, answers] of Object.entries({
    reasoning: ["270", "11:38", "BCD"],
    conversation: ["Lia, sua reserva é quinta às 15h.", "chá verde", "Recife | 4 | janela"],
    documents: ["A-72", "B-35", "147"],
  })) {
    answers.forEach((answer, i) => {
      const id = group + "-" + (i + 1);
      assert(check(id, answer.normalize("NFD")));
      assert(!check(id, answers[(i + 1) % answers.length]));
      assert(!check(id, "Resposta: " + answer));
    });
  }
  assert(!check("conversation-3", "Recife | 4 | varanda"));
  assert(!check("documents-2", "B-53"));
});
