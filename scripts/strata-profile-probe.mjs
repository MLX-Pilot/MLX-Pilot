import assert from "node:assert/strict";
import { defaultPrompt, measureChat, parseDaemon } from "./strata-hardware-smoke.mjs";

const labels = ["Alfa", "Bravo", "Cobre", "Delta", "Eco"];
const instruction = "Redija em português um plano de no mínimo 400 palavras sobre a manutenção preventiva da frota. Inclua calendário, prioridades, responsáveis e exemplos.";
const questions = [
  ["Calcule 48 + 7 × 6. Responda somente com o número inteiro.", "90"],
  ["Há 8 caixas de 12 peças. Retiram-se 17 peças. Quantas sobram? Responda só com o inteiro.", "79"],
  ["Em Python 3, o que imprime print(sum(range(2, 11, 3)))? Responda só com o inteiro.", "15"],
  ["Em JavaScript, o que imprime console.log([4, 9, 2].map(x => x + 1)[1])? Responda só com o inteiro.", "10"],
  ["Qual é o plural de cidadão? Responda somente com a palavra no plural.", "cidadãos"],
  ["Complete a frase com falta ou faltam. “___ duas semanas para a viagem.” Escreva apenas o verbo.", "faltam"],
  ["Pedido 4827, protocolo 2295, rastreio 4971, nota fiscal 4891. Escreva só o número de rastreio.", "4971"],
  ["A aula das 19h seria na sala Azul. A coordenação mudou a aula para a sala Verde. Responda só com a cor da sala final.", "verde"],
];

function longPrompt(label, i) {
  const lines = [label, "Use os dados a seguir como referência."];
  for (let n = 1; n <= 94; n++) {
    lines.push(`Frota ${label} / veículo ${String(n).padStart(3, "0")} / quilometragem ${12000 + 17 * n + 7 * i} / dias sem revisão ${n % 67}.`);
  }
  return [...lines, instruction].join("\n");
}

export function normalize(answer) {
  return answer.normalize("NFC").toLowerCase().trim()
    .replace(/<\|(?:im_end|endoftext)\|>$/, "").trim()
    .replace(/^```(?:\w+)?\s*\n([\s\S]*?)\n```$/, "$1").trim()
    .replace(/\.$/, "").trim()
    .replace(/^(\*{1,2}|__|`)(.*?)\1$/, "$2").trim()
    .replace(/\.$/, "").trim();
}

// Keep the original calibrator and the portable benchmark on the same workload.
export function profilePrompts() {
  const prompts = [{ group: "warmup", text: defaultPrompt, cap: 64 }];
  for (let i = 0; i < 3; i++) prompts.push({ group: "repeat", text: defaultPrompt, cap: 64 });
  for (const [i, label] of labels.entries()) {
    prompts.push({ group: "short", text: label + ": " + instruction, cap: 128 });
    if (i < 3) prompts.push({ group: "long", text: longPrompt(label, i), cap: 128 });
  }
  for (const [text, expected] of questions) prompts.push({ group: "quality", text, cap: 32, expected });
  return prompts;
}

export async function probe(daemon, modelId, signal) {
  const url = parseDaemon(daemon);
  assert(/^strata::.+/.test(modelId), "Expected a qualified Strata model ID");
  const results = { short: [], long: [], repeat: [], quality: [] };

  async function sample(group, text, cap, expected) {
    signal?.throwIfAborted();
    let answer = "";
    const measurement = await measureChat(url.origin, modelId, text, cap,
      expected ? delta => { answer += delta; } : undefined);
    const { generation_tps: decode, completion_tokens: tokens, cached_prompt_tokens: cached,
      prompt_tokens: prompt, prompt_tps: prefill } = measurement.reported;
    const row = { decode, ttft: measurement.client_first_answer_ms, total: measurement.client_completion_ms,
      tokens, cached, prompt, hash: measurement.answer_sha256 };
    assert(decode > 0 && Number.isSafeInteger(tokens) && tokens > 0 && tokens <= cap &&
      Number.isSafeInteger(prompt) && prompt > 0 && Number.isSafeInteger(cached) && cached >= 0 &&
      cached <= prompt, "Missing or invalid Strata token metrics");
    if (prefill !== undefined) row.prefill = prefill;
    const { draft_tokens: drafts, accepted_draft_tokens: accepted } = measurement.reported;
    if (Number.isSafeInteger(drafts) && Number.isSafeInteger(accepted) && accepted >= 0 && accepted <= drafts) {
      Object.assign(row, { drafts, accepted });
    }
    if (expected) row.ok = normalize(answer) === expected;
    else assert.equal(tokens, cap, "Short benchmark output");
    if (group !== "repeat") assert.equal(cached, 0, "Unexpected prompt cache hit");
    results[group].push(row);
  }

  const [warmup, ...prompts] = profilePrompts();
  await measureChat(url.origin, modelId, warmup.text, warmup.cap);
  for (const { group, text, cap, expected } of prompts) await sample(group, text, cap, expected);
  return results;
}
