import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { checkAnswer, workloads } from "../inference-workloads.mjs";

// Separate protocol from inference-v1. A short transformation with an exact
// key leaves room for reasoning without the 60-product serialization exercise.
const tasks = workloads().filter(t =>
  ["code-1", "reasoning-2", "conversation-2", "documents-2"].includes(t.id));
tasks.splice(3, 0, {
  id: "json-order",
  messages: [{ role: "user", content: "Pedido 4827: 3 cadernos a 12 reais cada e 2 canetas a 4 reais cada. Devolvi uma caneta. Responda só com um objeto JSON válido, sem Markdown. Use exatamente os campos pedido, unidades e total, todos inteiros, com a quantidade e o valor finais." }],
});

export const plan = tasks.map(({ id, messages }) => ({ id, messages }));

export function grade(id, answer) {
  if (!plan.some(task => task.id === id)) throw new Error("Unknown test");
  if (id !== "json-order") return checkAnswer({ id }, answer);
  try {
    const item = JSON.parse(answer);
    return item?.pedido === 4827 && item.unidades === 4 && item.total === 40 &&
      Object.keys(item).length === 3 && answer.split(":").length === 4;
  } catch {
    return false;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const id = process.argv[2];
  console.log(JSON.stringify(id ? grade(id, readFileSync(0, "utf8")) : plan));
}
