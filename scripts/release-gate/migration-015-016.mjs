#!/usr/bin/env node
import assert from "node:assert/strict";
import { once } from "node:events";
import fs from "node:fs/promises";
import path from "node:path";
import {
  assertOkJson, createHarness, isDirectRun, mkdtemp, pickPort, printStandaloneResult,
  requestJson, startDaemon, startJsonServer, stopDaemon, waitForHealth,
} from "./_lib.mjs";
import { verifyBuild } from "./migration-build.mjs";
import { prepareProfile, seedProfile, saveNormalizedProfile, verifyProfile, verifyOtherWorkspace } from "./migration-profile.mjs";
import { seedSessions, verifySessions, addOrganization, verifyOrganization } from "./migration-sessions.mjs";
import { fault, copyVerified, fingerprint, inspectDatabase, interruptMigration, removeInterruption } from "./migration-state.mjs";

const cleanup = { force: true, recursive: true, maxRetries: 5 };

// No caller-supplied profile, workspace, provider or running daemon.
async function exercise(build, interrupted, entry) {
  const h = await createHarness(interrupted ? "migração interrompida" : "migration-clean");
  let scratch, fixture, daemon;
  const steps = entry.steps;
  function checkProbes(expected) {
    const requests = fixture.requests.splice(0);
    for (const { method, url, raw } of requests) {
      assert.deepEqual([method, url, raw], ["GET", expected, ""], "Unexpected provider operation");
    }
    return requests.length;
  }
  async function launch(binary, workspace = h.workspace) {
    assert(!daemon, "Previous child still owned");
    daemon = startDaemon({ ...h, isolatedBinary: binary, workspace, port: await pickPort(),
      ollamaPort: fixture.port, llamaFixture: fixture, name: "migration" });
  }
  async function boot(binary, workspace) {
    await launch(binary, workspace);
    await waitForHealth(daemon.baseUrl, daemon.proc);
    await requestJson(daemon.baseUrl, "GET", "/api/notes", undefined,
      { expectedStatuses: [binary === build.legacy ? 404 : 200] });
    return (method, route, body) => assertOkJson(daemon.baseUrl, method, route, body);
  }
  async function stop(signal) {
    const child = daemon.proc;
    assert(child.exitCode === null && child.signalCode === null, "Unexpected daemon exit");
    await stopDaemon(daemon, signal);
    if (signal) {
      assert(child.killed && (child.signalCode === signal || (process.platform === "win32" && child.exitCode === 1)),
        "Forced termination was not observed");
    }
    daemon = null;
  }

  try {
    scratch = await mkdtemp("mlx-migration-snapshots-");
    const backup = path.join(scratch, "baseline");
    // 0.1.5 probes a provider on startup. Never point it at a real service.
    fixture = await startJsonServer(() => ({ status: 503, body: { error: "offline" } }));
    await prepareProfile(h);
    let api = await boot(build.legacy);
    const legacy = await seedSessions(api);
    const profile = await seedProfile(api, h);
    await verifySessions(api, legacy, false);
    await verifyProfile(api, h, profile, false);
    await stop();
    checkProbes("/api/version");
    const original = inspectDatabase(h, 2);
    const snapshot = await fingerprint(h.root);
    await copyVerified(h.root, backup, snapshot);
    entry.summary = {
      snapshot_sha256: snapshot, sessions: legacy.sessions.length,
      messages: legacy.sessions.reduce((n, s) => n + s.messages.length, 0),
      models: profile.models.length, plugins: profile.pluginIds, legacy_schema: original.map(row => row.id),
    };
    steps.push("seed-015", "backup-verified");

    let prior = original;
    if (interrupted) {
      interruptMigration(h);
      await launch(build.target);
      const [exit] = await once(daemon.proc, "exit", { signal: AbortSignal.timeout(30_000) });
      assert(Number.isInteger(exit) && exit !== 0, "Expected startup failure on migration 5");
      assert((await fs.readFile(daemon.logPath, "utf8")).includes(fault), "Unexpected cause of failure");
      daemon = null;
      prior = inspectDatabase(h, 4, original);
      entry.summary.interrupted_schema = prior.map(row => row.id);
      removeInterruption(h);
      steps.push("interrupted-before-journal-5");
    }

    api = await boot(build.target);
    await verifySessions(api, legacy, true);
    await verifyProfile(api, h, profile, true);
    const normalized = await saveNormalizedProfile(api, h, profile);
    const additions = await addOrganization(api);
    await verifyOrganization(api, additions);
    steps.push("upgrade-016", "legacy-preserved", "chat-agent-notes-reminders");
    await stop(interrupted ? "SIGKILL" : undefined);
    const upgraded = inspectDatabase(h, 5, prior);
    entry.summary.upgraded_schema = upgraded.map(row => row.id);
    api = await boot(build.target);
    await verifyProfile(api, h, normalized, true);
    await verifySessions(api, legacy, true);
    await verifyOrganization(api, additions);
    await stop();
    inspectDatabase(h, 5, upgraded);
    steps.push(interrupted ? "crash-recovered" : "restart-verified", "idempotent-schema");

    api = await boot(build.target, path.join(h.root, "workspace-b"));
    await verifyOtherWorkspace(api, h, normalized);
    await stop();
    api = await boot(build.target);
    await verifyProfile(api, h, normalized, true);
    await verifyOrganization(api, additions);
    await stop();
    inspectDatabase(h, 5, upgraded);
    // Listing GGUFs may query llama.cpp for image capabilities. The local
    // fixture refuses the probe. No model load, inference or download is valid.
    entry.summary.catalog_probes = checkProbes("/props");
    steps.push("workspace-isolation", "optional-runtimes-idle");

    // Roll back the entire offline snapshot. Keep the upgraded tree separate
    // until validation completes. Never let 0.1.5 open an upgraded database.
    const staged = path.join(scratch, "staged");
    await copyVerified(backup, staged, snapshot);
    await fs.rename(h.root, path.join(scratch, "upgraded"));
    await fs.rename(staged, h.root);
    assert.equal(await fingerprint(h.root), snapshot);
    inspectDatabase(h, 2, original);
    api = await boot(build.legacy);
    await verifySessions(api, legacy, false);
    await verifyProfile(api, h, profile, false);
    await stop();
    inspectDatabase(h, 2, original);
    steps.push("rollback-015");
    checkProbes("/api/version");

    api = await boot(build.target);
    await verifySessions(api, legacy, true);
    await verifyProfile(api, h, profile, true);
    assert.deepEqual(await api("GET", "/api/notes"), []);
    assert.equal((await api("GET", "/agent/sessions")).length, legacy.sessions.length);
    assert.equal((await api("GET", "/scheduler/tasks")).length, 1);
    await stop();
    entry.summary.catalog_probes += checkProbes("/props");
    inspectDatabase(h, 5, original);
    assert.equal(await fingerprint(backup), snapshot);
    steps.push("reupgrade-016", "backup-unchanged");
  } finally {
    await stopDaemon(daemon);
    await fixture?.close();
    await fs.rm(h.root, cleanup);
    if (scratch) await fs.rm(scratch, cleanup);
  }
}

export async function runMigration015016(binDir) {
  const build = await verifyBuild(binDir);
  const cases = [];
  const blockers = [];
  for (const id of ["clean", "interrupted"]) {
    const entry = { id, steps: [], status: "fail" };
    cases.push(entry);
    try {
      await exercise(build, id === "interrupted", entry);
      entry.status = "pass";
    } catch (error) {
      // Only the failure stage goes into machine-readable evidence.
      blockers.push(id + " failed after " + (entry.steps.at(-1) ?? "startup"));
      console.error(id, error);
    }
  }
  return {
    block: "migration_015_016", title: "MLX Pilot 0.1.5 → 0.1.6",
    generated_at: new Date().toISOString(), node: process.version, build: build.manifest,
    executed: true, status: blockers.length ? "fail" : "pass", cases, blockers,
  };
}

if (isDirectRun(import.meta.url)) {
  const [binDir, report, ...extra] = process.argv.slice(2);
  try {
    assert(binDir && report && !extra.length, "Usage: node scripts/release-gate/migration-015-016.mjs BIN_DIR NEW_REPORT.json");
    const result = await runMigration015016(binDir);
    await fs.writeFile(report, JSON.stringify(result, null, 2) + "\n", { flag: "wx", mode: 0o600 });
    printStandaloneResult(result);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
