import assert from "node:assert/strict";

const sessionsPath = "/agent/sessions";
const tasksPath = "/scheduler/tasks";
const origins = ["chat", "agent"];

async function readSession(api, id) {
  const meta = (await api("GET", sessionsPath)).find(row => row.id === id);
  assert.ok(meta, "Missing session " + id);
  const messages = await api("GET", sessionsPath + "/" + id + "/messages");
  assert.equal(meta.message_count, messages.length);
  assert.ok(messages.every(row => Number.isSafeInteger(row.event_id)));
  return { meta, messages };
}

async function verifyTranscripts(api, expected, include) {
  const rows = (await api("GET", sessionsPath)).filter(include);
  assert.deepEqual(rows.map(r => r.id).sort(), expected.map(s => s.meta.id).sort());
  for (const { meta, messages } of expected) {
    assert.deepEqual(rows.find(row => row.id === meta.id), meta);
    const route = sessionsPath + "/" + meta.id;
    assert.deepEqual(await api("GET", route + "/messages"), messages);
    assert.deepEqual(await api("GET", route), messages.map(({ event_id, ...message }) => message));
  }
}

async function createTask(api, name, enabled) {
  const body = {
    name, enabled, schedule_kind: "once", run_at: "2099-12-18T12:00:00Z",
    job_kind: "generic", payload_json: JSON.stringify({ message: name }),
  };
  const saved = await api("POST", tasksPath, body);
  assert.ok(saved.id);
  for (const key of Object.keys(body)) assert.equal(saved[key], body[key]);
  return saved;
}

export async function seedSessions(api) {
  // 0.1.5 creates local sessions and forks. Neither should be guessed to be
  // a new Chat or Agent session when 0.1.6 reads the same SQLite database.
  const { id } = await api("POST", sessionsPath, { name: "Revisão 0.1.5" });
  const route = sessionsPath + "/" + id;
  const prompt = "Revisar orçamento\nSão Paulo — 東京";
  const answer = "Parcial…";
  const metrics = { completion_tokens: 3, generation_tps: 9.5 };
  await api("POST", route + "/messages", { role: "user", content: prompt });
  await api("POST", route + "/messages", { role: "assistant", content: answer, interrupted: true, metrics });
  await api("POST", route + "/flags", { folder: "Histórico", pinned: true });
  const { new_session_id: fork } = await api("POST", route + "/fork", { name: "Alternativa" });
  await api("POST", sessionsPath + "/" + fork + "/messages", { role: "user", content: "Continuar aqui" });
  await api("POST", sessionsPath + "/" + fork + "/flags", { archived: true });

  const parent = await readSession(api, id);
  const child = await readSession(api, fork);
  assert.equal(parent.meta.origin_kind, "local");
  assert.equal(parent.meta.name, "Revisão 0.1.5");
  assert.equal(parent.meta.folder, "Histórico");
  assert.equal(parent.meta.pinned, true);
  assert.equal(child.meta.origin_kind, "fork");
  assert.equal(child.meta.parent_session_id, id);
  assert.equal(child.meta.archived, true);
  assert.deepEqual(parent.messages.map(m => m.content), [prompt, answer]);
  assert.deepEqual(parent.messages.map(m => m.role), ["user", "assistant"]);
  assert.deepEqual(parent.messages[1].metadata_json, { chat_interrupted: true, chat_metrics: metrics });
  assert.deepEqual(child.messages.map(m => m.content), [prompt, answer, "Continuar aqui"]);

  const task = await createTask(api, "Tarefa anterior", false);
  assert.ok(!("paused" in task), "Expected the pre-0.1.6 scheduler");
  return { sessions: [parent, child], task };
}

async function verifyIdle(api) {
  const startup = await api("GET", "/runtime/startup");
  assert.equal(startup.app_ready, true);
  assert.equal(startup.ready, false);
  assert.equal(startup.bytes_downloaded, 0);
  assert.deepEqual(startup.providers.map(p => p.provider).sort(), ["llamacpp", "mlx", "ollama"]);
  for (const provider of startup.providers) {
    assert.equal(provider.phase, "idle", provider.provider);
    assert.equal(provider.pid, null);
  }
}

export async function verifySessions(api, { sessions, task }, upgraded) {
  await verifyTranscripts(api, sessions, row => !upgraded || !origins.includes(row.origin_kind));
  const tasks = await api("GET", tasksPath);
  // 0.1.6 adds these columns to previously persisted, disabled jobs.
  const expected = upgraded ? { ...task, action_type: "builtin", action_config: null, paused: false } : task;
  assert.deepEqual(tasks.filter(row => row.id === task.id), [expected]);
  if (upgraded) await verifyIdle(api);
  else assert.equal(tasks.length, 1);
}

export async function addOrganization(api) {
  assert.deepEqual(await api("GET", "/api/notes"), []);
  const sessions = [];
  for (const origin_kind of origins) {
    const { id } = await api("POST", sessionsPath, { origin_kind });
    const route = sessionsPath + "/" + id;
    const content = "Mensagem de " + origin_kind;
    await api("POST", route + "/messages", { role: "user", content });
    await api("PATCH", route, { name: "Teste " + origin_kind });
    const snapshot = await readSession(api, id);
    assert.equal(snapshot.meta.origin_kind, origin_kind);
    assert.equal(snapshot.meta.name, "Teste " + origin_kind);
    assert.deepEqual(snapshot.messages.map(m => m.content), [content]);
    sessions.push(snapshot);
  }
  const draft = await api("POST", "/api/notes", { title: "Rascunho" });
  const edit = {
    title: "Revisão", content: "Validar as conversas", pinned: true,
    checklist: [{ text: "Ler", done: true }, { text: "Responder", done: false }],
  };
  const note = await api("PUT", "/api/notes/" + draft.id, edit);
  assert.equal(note.id, draft.id);
  for (const key of Object.keys(edit)) assert.deepEqual(note[key], edit[key]);
  const task = await createTask(api, "Lembrete local", true);
  await api("POST", "/api/tasks/" + task.id + "/pause");
  return { sessions, note, task: { ...task, paused: true } };
}

export async function verifyOrganization(api, { sessions, note, task }) {
  await verifyTranscripts(api, sessions, row => origins.includes(row.origin_kind));
  assert.deepEqual(await api("GET", "/api/notes"), [note]);
  const tasks = await api("GET", tasksPath);
  assert.equal(tasks.length, 2);
  assert.deepEqual(tasks.find(row => row.id === task.id), task);
  const { runs } = await api("GET", "/api/tasks/" + task.id + "/history");
  assert.deepEqual(runs, []);
  await verifyIdle(api);
}
