import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import fs from "node:fs/promises";
import path from "node:path";
import test from "node:test";
import { createHarness, isolatedDaemonEnv, startDaemon, stopDaemon, writeJson } from "../release-gate/_lib.mjs";
import { revisions, verifyBuild } from "../release-gate/migration-build.mjs";
import { copyVerified, fingerprint } from "../release-gate/migration-state.mjs";
import { verifySessions } from "../release-gate/migration-sessions.mjs";
import { runMigration015016 } from "../release-gate/migration-015-016.mjs";
import { runMigrationUpgradeRollback } from "../release-gate/migration-upgrade-rollback.mjs";

async function temp(t) {
  const h = await createHarness("migration-test");
  t.after(() => fs.rm(h.root, { recursive: true, force: true, maxRetries: 5 }));
  return h;
}

test("the migration child ignores the caller's provider configuration and home", async t => {
  const h = await temp(t);
  const probe = path.join(h.root, "probe.cjs");
  const snapshot = path.join(h.root, "snapshot.json");
  await fs.writeFile(probe, `require("node:fs").writeFileSync("snapshot.json",
    JSON.stringify({cwd:process.cwd(),env:process.env}));`);
  const before = process.env.APP_HF_TOKEN;
  process.env.APP_HF_TOKEN = "unrelated-test-sentinel";
  try {
    const instance = startDaemon({ ...h, isolatedBinary: process.execPath, port: 1,
      env: { NODE_OPTIONS: "--require " + JSON.stringify(probe) } });
    t.after(() => stopDaemon(instance));
    const [code] = await once(instance.proc, "exit", { signal: AbortSignal.timeout(15_000) });
    assert.equal(code, 0);
    const { cwd, env } = JSON.parse(await fs.readFile(snapshot, "utf8"));
    assert.equal(await fs.realpath(cwd), await fs.realpath(h.root));
    assert.equal(env.APP_HF_TOKEN, undefined);
    assert.equal(env.APP_SETTINGS_PATH, h.settingsPath);
    assert.equal(env.APP_AGENT_WORKSPACE, h.workspace);
    assert.equal(env.APP_MODELS_DIR, path.join(h.root, "models"));
    assert.equal(env.APP_REMOTE_DOWNLOADS_DIR, path.join(h.root, "downloads"));
    for (const key of ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "TMP", "TEMP", "TMPDIR",
      "APP_MLX_COMMAND", "APP_LLAMACPP_SERVER_BINARY", "APP_OLLAMA_RUNTIME_ROOT", "OLLAMA_MODELS"]) {
      assert.equal(env[key], isolatedDaemonEnv(h.root)[key]);
      assert(env[key].startsWith(h.root + path.sep));
    }
    for (const provider of ["OLLAMA", "LLAMACPP"]) {
      assert.equal(env["APP_" + provider + "_AUTO_INSTALL"], "false");
      assert.equal(env["APP_" + provider + "_AUTO_START"], "false");
    }
  } finally {
    if (before === undefined) delete process.env.APP_HF_TOKEN;
    else process.env.APP_HF_TOKEN = before;
  }
});

test("missing versioned binaries cannot silently fall back to the development daemon", async t => {
  const { root } = await temp(t);
  const before = process.env.RELEASE_GATE_MIGRATION_BIN_DIR;
  process.env.RELEASE_GATE_MIGRATION_BIN_DIR = root;
  try {
    await assert.rejects(runMigrationUpgradeRollback(), /manifest.json/);
  } finally {
    if (before === undefined) delete process.env.RELEASE_GATE_MIGRATION_BIN_DIR;
    else process.env.RELEASE_GATE_MIGRATION_BIN_DIR = before;
  }
});

test("build provenance rejects altered commits, replaced binaries and identical executables", async t => {
  const { root } = await temp(t);
  const binary = n => path.join(root, "daemon-01" + n + (process.platform === "win32" ? ".exe" : ""));
  const sha = text => createHash("sha256").update(text).digest("hex");
  await fs.writeFile(binary(5), "old");
  await fs.writeFile(binary(6), "new");
  const file = path.join(root, "manifest.json");
  const manifest = { schema: 1, platform: process.platform, arch: process.arch, revisions,
    sha256: { legacy: sha("old"), target: sha("new") } };
  await writeJson(file, { ...manifest, revisions: { ...revisions, target: "wrong" } });
  await assert.rejects(verifyBuild(root), /mismatch/);
  await writeJson(file, manifest);
  assert.deepEqual((await verifyBuild(root)).manifest, manifest);
  await fs.writeFile(binary(6), "changed");
  await assert.rejects(verifyBuild(root), /mismatch/);
  await fs.writeFile(binary(6), "old");
  await assert.rejects(verifyBuild(root), /distinct/);
});

test("rollback refuses a damaged backup, missing files, extra files and a pre-existing destination", async t => {
  const { root, workspace } = await temp(t);
  const backup = path.join(root, "snapshot");
  const restore = path.join(root, "restore");
  const file = path.join(backup, "nested", "data");
  const sentinel = Buffer.from([0, 255, 42]);
  await fs.mkdir(path.join(workspace, "nested"));
  await fs.writeFile(path.join(workspace, "nested", "data"), sentinel);
  const expected = await fingerprint(workspace);
  await copyVerified(workspace, backup, expected);
  await assert.rejects(copyVerified(workspace, backup, expected), /EEXIST/);
  await fs.writeFile(file, Buffer.from([0, 254, 42]));
  await assert.rejects(copyVerified(backup, restore, expected), /changed/);
  await fs.rm(file);
  await assert.rejects(copyVerified(backup, restore, expected), /changed/);
  await fs.writeFile(file, sentinel);
  await fs.writeFile(path.join(backup, "extra"), "stray file");
  await assert.rejects(copyVerified(backup, restore, expected), /changed/);
  await assert.rejects(fs.stat(restore), /ENOENT/);
  assert.equal(await fingerprint(workspace), expected);
});

test("the session oracle detects lost metadata, changed event order and altered origin", async () => {
  const meta = { id: "original", origin_kind: "local", pinned: true, name: "A" };
  const messages = [{ event_id: 1, role: "user", content: "Olá" }, { event_id: 2, role: "assistant", content: "Oi" }];
  const saved = { sessions: [{ meta, messages }], task: { id: "legacy" } };
  const routes = {
    "/agent/sessions": [meta], "/agent/sessions/original/messages": messages,
    "/agent/sessions/original": messages.map(({event_id, ...msg}) => msg),
    "/scheduler/tasks": [saved.task],
  };
  const check = data => verifySessions(async (_, route) => data[route], saved, false);
  await check(routes);
  for (const mutate of [
    r => { r["/agent/sessions"][0].pinned = false; },
    r => { r["/agent/sessions"][0].origin_kind = "chat"; },
    r => { r["/agent/sessions/original/messages"].reverse(); },
    r => { r["/agent/sessions/original"][1].content = ""; },
  ]) {
    const changed = structuredClone(routes);
    mutate(changed);
    await assert.rejects(check(changed), assert.AssertionError);
  }
});

// The standalone command always requires both builds. This additional test
// lets the same scenarios run under node --test when a pair has been built.
if (process.env.RELEASE_GATE_MIGRATION_BIN_DIR) {
  test("both historical profiles survive upgrade, restart, rollback and re-upgrade", async () => {
    const report = await runMigration015016(process.env.RELEASE_GATE_MIGRATION_BIN_DIR);
    assert.equal(report.status, "pass", report.blockers.join(", "));
    assert.deepEqual(report.cases.map(c => c.id), ["clean", "interrupted"]);
    for (const entry of report.cases) {
      assert.equal(entry.status, "pass");
      assert.deepEqual(entry.summary.legacy_schema, [1, 2]);
      assert.deepEqual(entry.summary.upgraded_schema, [1, 2, 3, 4, 5]);
      assert(entry.steps.includes("rollback-015") && entry.steps.includes("reupgrade-016"));
    }
    assert.deepEqual(report.cases[1].summary.interrupted_schema, [1, 2, 3, 4]);
    assert(report.cases[1].steps.includes("crash-recovered"));
  });
}
