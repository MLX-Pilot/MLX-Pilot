import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";

const sha = bytes => createHash("sha256").update(bytes).digest("hex");
export const fault = "migration_fixture_interrupted_5";
const migrations = ["wave1_presets", "wave1_comparisons", "wave2_scheduler",
  "monitor_orchestration_runs", "wave6_notes_tasks"];

// Only used on stopped, synthetic profiles. Never create an absent database.
function offline(h, operation, writable = false) {
  const db = new DatabaseSync(path.join(h.root, "agent", "state.sqlite"), { readOnly: !writable });
  try { return operation(db); } finally { db.close(); }
}

// Interrupt the real migration between its idempotent DDL and journal entry.
// On retry we remove only our trigger. No fixture code repairs the schema.
export function interruptMigration(h) {
  offline(h, db => db.exec(`CREATE TRIGGER migration_fixture BEFORE INSERT ON schema_migrations
    WHEN NEW.id = 5 BEGIN SELECT RAISE(ABORT, '${fault}'); END`), true);
}

export function removeInterruption(h) {
  offline(h, db => db.exec("DROP TRIGGER migration_fixture"), true);
}

export function inspectDatabase(h, expected, previous = []) {
  return offline(h, db => {
    assert.equal(db.prepare("PRAGMA integrity_check").get().integrity_check, "ok");
    assert.deepEqual(db.prepare("PRAGMA foreign_key_check").all(), []);
    const history = db.prepare("SELECT id, name, applied_at FROM schema_migrations ORDER BY id").all();
    assert.deepEqual(history.map(row => [row.id, row.name]),
      migrations.slice(0, expected).map((name, index) => [index + 1, name]));
    assert.deepEqual(history.slice(0, previous.length), previous, "Applied migrations were rewritten");
    const columns = table => db.prepare("SELECT name FROM pragma_table_info(?)").all(table).map(r => r.name);
    assert.equal(columns("notes").includes("checklist_json"), expected >= 4);
    assert.equal(columns("orchestration_runs").includes("run_id"), expected >= 4);
    const tasks = columns("scheduled_tasks");
    for (const name of ["action_type", "action_config", "paused"]) {
      assert.equal(tasks.includes(name), expected === 5, name);
    }
    assert.equal(columns("task_runs").includes("output"), expected === 5);
    return history;
  });
}

// Include empty directories, the vault and any SQLite sidecars. Report only
// the aggregate checksum. There are no paths into a user's actual profile.
export async function fingerprint(root) {
  const entries = [];
  async function visit(folder) {
    const children = await fs.readdir(folder, { withFileTypes: true });
    for (const entry of children) {
      const file = path.join(folder, entry.name);
      const key = path.relative(root, file);
      assert(entry.isDirectory() || entry.isFile(), "Unexpected link or special file");
      if (entry.isDirectory()) {
        entries.push([key, null]);
        await visit(file);
      } else {
        entries.push([key, sha(await fs.readFile(file))]);
      }
    }
  }
  await visit(root);
  return sha(JSON.stringify(entries.sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)));
}

export async function copyVerified(source, destination, expected) {
  assert.equal(await fingerprint(source), expected, "Source or backup changed");
  // Reserve the root exclusively. Node 22.24 also applies errorOnExist
  // to directories, so each copy must target an absent child.
  await fs.mkdir(destination, { mode: 0o700 });
  for (const entry of await fs.readdir(source)) {
    await fs.cp(path.join(source, entry), path.join(destination, entry),
      { recursive: true, force: false, errorOnExist: true });
  }
  assert.equal(await fingerprint(destination), expected, "Snapshot copy differs from source");
}
