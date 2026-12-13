import assert from "node:assert/strict";
import { rm, writeFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import {
  assertOkJson, createHarness, pickPort, requestJson, startDaemon, stopDaemon, waitForHealth,
} from "../release-gate/_lib.mjs";

test("Strata is optional, stores model preferences, and rejects untrusted model paths", async (t) => {
  const harness = await createHarness("strata");
  let daemon;
  t.after(async () => {
    await stopDaemon(daemon);
    await rm(harness.root, { recursive: true, force: true });
  });
  async function boot() {
    daemon = startDaemon({ ...harness, port: await pickPort() });
    await waitForHealth(daemon.baseUrl, daemon.proc, "Strata test daemon", 30);
    return daemon.baseUrl;
  }
  let base = await boot();
  await writeFile(path.join(harness.root, "models", "model.gguf"), "GGUF");
  await writeFile(path.join(harness.root, "outside.gguf"), "GGUF");

  const status = await assertOkJson(base, "GET", "/runtime/strata");
  assert.equal(status.phase, "not_installed");
  assert.equal(status.version, null);
  const verified = await assertOkJson(base, "GET", "/runtime/strata?verify_drafting=true");
  assert.equal(verified.drafting_decision, null);
  const badMode = await requestJson(base, "POST", "/runtime/strata/start", {
    model_id: "model.gguf", context_size: 8192, drafting: "invalid",
  });
  assert.equal(badMode.status, 422);
  const badContext = await requestJson(base, "POST", "/runtime/strata/start", {
    model_id: "model.gguf", context_size: 2048, drafting: "mtp",
  });
  assert.equal(badContext.status, 400);
  const model = "llama::model.gguf";
  const modelRoute = `/models/backend?model_id=${encodeURIComponent(model)}`;
  const options = await assertOkJson(base, "GET", modelRoute);
  assert.equal(options.selected, "auto");
  assert.equal(options.choices.find(({ backend }) => backend === "strata").state, "BackendUnavailable");
  assert.equal(options.choices.find(({ backend }) => backend === "llamacpp").state, "Compatible");
  const rejected = await requestJson(base, "POST", "/models/backend", { model_id: model, backend: "strata" });
  assert.equal(rejected.status, 400);
  const traversal = await requestJson(base, "POST", "/runtime/strata/start", { model_id: "strata::../outside.gguf" });
  assert.equal(traversal.status, 400);
  const missing = await requestJson(base, "POST", "/chat", {
    model_id: "strata::missing.gguf",
    messages: [{ role: "user", content: "hello" }],
  });
  assert.equal(missing.status, 404);
  const stoppedChat = await requestJson(base, "POST", "/chat", {
    model_id: "strata::model.gguf",
    messages: [{ role: "user", content: "hello" }],
  });
  assert.equal(stoppedChat.status, 503);
  assert.equal((await assertOkJson(base, "GET", "/runtime/strata")).phase, "not_installed");
  const offlineMetrics = await requestJson(base, "GET", "/runtime/strata/metrics");
  assert.equal(offlineMetrics.status, 503);

  const saved = await assertOkJson(base, "POST", "/models/backend", { model_id: model, backend: "llamacpp" });
  assert.equal(saved.selected, "llamacpp");
  await stopDaemon(daemon);
  base = await boot();
  assert.equal((await assertOkJson(base, "GET", modelRoute)).selected, "llamacpp");
  assert.equal((await assertOkJson(base, "POST", "/models/backend", { model_id: model, backend: "auto" })).selected, "auto");
});
