import { normalize, profilePrompts } from "./strata-profile-probe.mjs";

// Only the messages go to the model. Neither the answer key nor grading code
// is part of the request, and generated programs are never executed.
const cases = [];
function add(group, kind, turns, cap, check = () => true) {
  const id = group + "-" + (1 + cases.filter(c => c.group === group).length);
  const messages = [turns].flat().map((content, i) => ({ role: i % 2 ? "assistant" : "user", content }));
  cases.push({ id, group, kind, messages, cap, check });
}

export function workloads() {
  return structuredClone(cases.map(({ check, ...task }) => task));
}

export function checkAnswer({ id }, answer) {
  const task = cases.find(c => c.id === id);
  if (!task || typeof answer !== "string" || !answer.trim()) return false;
  return task.check(answer.trim().normalize("NFC"));
}

for (const { group, text, cap, expected } of profilePrompts()) {
  const kind = group === "short" || group === "long" ? "speed" : group;
  add(group, kind, text, cap, expected && (answer => normalize(answer) === expected));
}

function unfence(answer) {
  return /^```\w*[ \t]*\r?\n([\s\S]*?)\r?\n```$/.exec(answer)?.[1].trim() ?? answer;
}

function products(answer) {
  const source = unfence(answer);
  let list;
  try {
    list = JSON.parse(source);
  } catch {
    return false;
  }
  if (!Array.isArray(list) || list.length !== 60) return false;
  // JSON.parse keeps only the last duplicate key. Count field separators
  // outside quoted strings to reject extra fields hidden that way.
  if (source.replace(/"(?:[^"\\]|\\.)*"/g, "").match(/:/g)?.length !== list.length * 4) return false;
  const ids = new Set(), names = new Set();
  for (const item of list) {
    if (!item || typeof item !== "object" || Object.keys(item).length !== 4 ||
        !Number.isSafeInteger(item.id) || typeof item.nome !== "string" || !item.nome.trim() ||
        !Number.isSafeInteger(item.estoque) || item.estoque < 0 ||
        !Number.isFinite(item.preco) || item.preco < 0) return false;
    ids.add(item.id);
    names.add(item.nome.normalize("NFC").toLowerCase().trim().replace(/\s+/g, " "));
  }
  return ids.size === 60 && names.size === 60;
}

// Same three prompts, order and cap as the saved Q3_K profile validation.
for (const prefix of ["", "Papelaria. ", "Ferramentas. "]) {
  add("json", "task", prefix + "Liste em JSON 60 produtos diferentes com campos id, nome, estoque e preco. Não use abreviações nem reticências.", 3072, products);
}

// Constrained completions, not a test of arbitrary semantic equivalence.
const code = pattern => answer => pattern.test(unfence(answer).replace(/[ \t]+/g, " "));
add("code", "task",
  "Complete def soma_pares(xs) em Python 3 com uma única linha return. Some os números pares de xs usando sum, um gerador com a variável x e a condição x % 2 == 0. Escreva só a linha.",
  128, code(/^return sum *\( *x for x in xs if x *% *2 *== *0 *\) *;?$/));
add("code", "task",
  "Complete o corpo de function dobrarPositivos(xs) em JavaScript. Retorne os dobros dos números positivos. Encadeie filter e map, usando setas com parâmetro x, teste x > 0 e expressão x * 2. Escreva só a linha return.",
  128, code(/^return xs *\. *filter *\( *(?:x|\( *x *\)) *=> *x *> *0 *\) *\. *map *\( *(?:x|\( *x *\)) *=> *x *\* *2 *\) *;?$/));
add("code", "task",
  "Escreva uma consulta SQL em uma linha para a tabela pedidos. Selecione setor e COUNT(*) nessa ordem, agrupando por setor e ordenando por setor crescente. Sem aliases, aspas ou explicação.",
  128, code(/^select setor *, *count *\( *\* *\) from pedidos group by setor order by setor( asc)? *;?$/i));

const exact = expected => answer => answer === expected;
add("reasoning", "task",
  "Um tanque com 9000 litros recebe 24 litros por minuto enquanto uma bomba retira 54 litros por minuto. Após quantos minutos restarão 900 litros? Escreva só o inteiro.",
  128, exact("270"));
add("reasoning", "task",
  "Duas linhas saem do mesmo ponto. A primeira sai às 09:02 e a cada 12 minutos. A segunda sai às 09:08 e a cada 15 minutos. Qual a primeira saída simultânea depois das 11:00? Escreva só HH:MM.",
  128, exact("11:38"));
add("reasoning", "task",
  "Escolha itens distintos de custo total no máximo 10 para maximizar pontos. Pares (custo, pontos): A (5,8), B (3,6), C (4,8), D (3,6), E (1,1). Responda só com as letras em ordem alfabética, sem espaços.",
  128, exact("BCD"));

add("conversation", "task", [
  "Sou Lia. Quero reservar uma mesa para terça às 15h.",
  "Lia, sua reserva é terça às 15h.",
  "Vamos mudar para quinta, mantendo o horário. Repita sua frase com essa única alteração.",
], 64, exact("Lia, sua reserva é quinta às 15h."));
add("conversation", "task", [
  "Quero chá verde e suco de uva.",
  "Anotei as duas bebidas.",
  "Cancele a segunda e acrescente limonada.",
  "Pedido atualizado.",
  "Qual bebida do pedido original foi mantida? Escreva só o nome em minúsculas.",
], 64, exact("chá verde"));
add("conversation", "task", [
  "Use sempre o formato cidade | pessoas | mesa, sem nenhum outro texto. Recife, duas pessoas, varanda.",
  "Recife | 2 | varanda",
  "Agora seremos quatro.",
  "Recife | 4 | varanda",
  "Troque a mesa para janela.",
], 64, exact("Recife | 4 | janela"));

// Place answers near the start, middle and end, with distracting records in
// the same format. These are separate from the capped long prefill samples.
function manifest(location, edits, question) {
  const rows = Array.from({ length: 80 }, (_, i) => {
    const n = i + 1;
    const room = edits[n]?.room ?? "ABC"[n % 3] + "-" + (10 + (n * 19) % 90);
    const boxes = edits[n]?.boxes ?? 10 + (n * 47) % 90;
    return `Remessa ${n} | sala ${room} | caixas ${boxes} | lote ${1000 + n * 7}`;
  });
  return [`Manifesto de ${location}`, ...rows, question].join("\n");
}

add("documents", "task", manifest("Manaus", { 7: { room: "A-72" } },
  "Qual é a sala da remessa 7? Responda somente com o código da sala."), 64, exact("A-72"));
add("documents", "task", manifest("Vitória", { 41: { room: "B-35" }, 42: { room: "B-53" } },
  "Retificação: a remessa 42 foi movida para a sala da remessa 41. Qual é a sala final da remessa 42? Escreva só o código da sala."), 64, exact("B-35"));
add("documents", "task", manifest("Belém", { 2: { boxes: 68 }, 79: { boxes: 79 } },
  "Quantas caixas há nas remessas 2 e 79, somadas? Responda só com o inteiro."), 64, exact("147"));

// Historical open-ended prompts can reach the cap. Do not grade them as tasks.
add("python", "diagnostic",
  "Write a Python module with detailed comments that implements a transaction ledger, a CSV importer, and unit tests. Write at least 500 words of code.", 1024);
add("prose", "diagnostic",
  "Explique em português como se formam auroras polares. Use pelo menos 500 palavras e um exemplo de observação no hemisfério sul.", 1024);
