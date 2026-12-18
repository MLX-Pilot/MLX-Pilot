import assert from "node:assert/strict";
import { rm } from "node:fs/promises";
import { createInterface } from "node:readline";
import { Readable } from "node:stream";
import test from "node:test";
import {
  assertOkJson, createHarness, pickPort, startDaemon, stopDaemon, waitForHealth,
} from "../release-gate/_lib.mjs";

test("local organization works without a model or an external provider", async (t) => {
  const harness = await createHarness("organization");
  let daemon;
  t.after(async () => {
    await stopDaemon(daemon);
    await rm(harness.root, { recursive: true, force: true, maxRetries: 3 });
  });
  daemon = startDaemon({ ...harness, port: await pickPort() });
  await waitForHealth(daemon.baseUrl, daemon.proc);
  const api = (method, route, body) => assertOkJson(daemon.baseUrl, method, route, body);

  await t.test("notes persist edits, pin status and checklist items", async () => {
    const note = await api("POST", "/api/notes", { title: "Revisão" });
    const path = "/api/notes/" + note.id;
    const checklist = [{ text: "Read draft", done: true }];
    await api("PUT", path, { title: note.title, pinned: true, checklist });
    const [saved] = await api("GET", "/api/notes");
    assert.equal(saved.id, note.id);
    assert.equal(saved.pinned, true);
    assert.deepEqual(saved.checklist, checklist);
    await api("DELETE", path);
    assert.deepEqual(await api("GET", "/api/notes"), []);
  });

  await t.test("a resumed reminder emits a toast and records the same job in history", async () => {
    const message = "Review the draft";
    const task = await api("POST", "/scheduler/tasks", {
      name: "Reminder", schedule_kind: "once", run_at: new Date(Date.now() + 3_600_000).toISOString(),
      job_kind: "generic", action_type: "builtin", payload_json: JSON.stringify({ message }),
    });
    const path = "/api/tasks/" + task.id;
    for (const action of ["pause", "resume"]) {
      await api("POST", path + "/" + action);
      const [saved] = await api("GET", "/scheduler/tasks");
      assert.equal(saved.id, task.id);
      assert.equal(saved.paused, action === "pause");
    }
    // Exercise delivery to an already connected desktop.
    const events = await fetch(daemon.baseUrl + "/api/toast/stream", { signal: AbortSignal.timeout(15_000) });
    assert.equal(events.status, 200);
    assert.match(events.headers.get("content-type"), /^text\/event-stream/);
    const input = Readable.fromWeb(events.body);
    const lines = createInterface({ input, crlfDelay: Infinity });
    try {
      const messages = lines[Symbol.asyncIterator]();
      const job = await api("POST", path + "/run-now", {});
      let toast;
      for await (const line of messages) {
        if (!line.startsWith("data:")) continue;
        toast = JSON.parse(line.slice(5));
        break;
      }
      assert.equal(toast?.task_id, task.id);
      assert.equal(toast.kind, "success");
      assert.equal(toast.message, message);
      const { runs } = await api("GET", path + "/history");
      assert.equal(runs.length, 1);
      assert.equal(runs[0].status, "success");
      assert.equal(runs[0].job_id, job.job_id);
      assert.equal(JSON.parse(runs[0].output).message, message);
    } finally {
      lines.close();
      input.destroy();
    }
    await api("DELETE", "/scheduler/tasks/" + task.id);
    assert.deepEqual(await api("GET", "/scheduler/tasks"), []);
  });

  await t.test("chat and agent sessions keep separate origins through rename and deletion", async () => {
    const sessions = "/agent/sessions";
    const chat = await api("POST", sessions, { origin_kind: "chat" });
    const agent = await api("POST", sessions, { origin_kind: "agent" });
    const path = sessions + "/" + chat.id;
    await api("POST", path + "/messages", { role: "user", content: "Hello" });
    await api("PATCH", path, { name: "Draft" });
    const list = await api("GET", sessions);
    const saved = list.find(row => row.id === chat.id);
    assert.equal(saved.name, "Draft");
    assert.equal(saved.origin_kind, "chat");
    assert.equal(list.find(row => row.id === agent.id).origin_kind, "agent");
    assert.equal((await api("GET", path))[0].content, "Hello");
    await api("DELETE", path);
    assert.deepEqual((await api("GET", sessions)).map(row => row.id), [agent.id]);
  });

  await t.test("Monitor reports an idle registry without launching an agent", async () => {
    const { runs, metrics } = await api("GET", "/agent/orchestration");
    assert.deepEqual(runs, []);
    assert.equal(metrics.active_runs, 0);
    assert.deepEqual(await api("GET", "/agent/orchestration/metrics"), metrics);
  });
});
