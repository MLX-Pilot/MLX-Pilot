import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync } from "node:fs";
import { copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";
import { promisify } from "node:util";

const exec = promisify(execFile);
const bridge = new URL("../../crates/daemon/whatsapp-bridge/bridge.mjs", import.meta.url);

// The detached login worker must resolve the same offline transport as the CLI.
const baileys = `
import { EventEmitter } from "node:events";
import { existsSync, readFileSync, watchFile, unwatchFile, writeFileSync } from "node:fs";
import { join } from "node:path";

export const DisconnectReason = { loggedOut: 401 };
export const fetchLatestBaileysVersion = () => null;
export const makeCacheableSignalKeyStore = keys => keys;
const ev = new EventEmitter();

export function useMultiFileAuthState(dir) {
  const file = join(dir, "creds.json");
  const creds = existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : {};
  return {
    state: { creds, keys: {} },
    saveCreds() {
      writeFileSync(file, JSON.stringify(creds));
      ev.emit("connection.update", { connection: "open" });
    },
  };
}

export function makeWASocket({ auth }) {
  setImmediate(() => {
    if (auth.creds.me) return ev.emit("connection.update", { connection: "open" });
    watchFile("approved", { interval: 25 }, (stat) => {
      if (!stat.nlink) return;
      unwatchFile("approved");
      auth.creds.me = { id: "fixture@s.whatsapp.net" };
      ev.emit("creds.update");
    });
    ev.emit("connection.update", { qr: "offline-qr" });
  });
  return {
    ev,
    sendMessage(jid, content) {
      writeFileSync("sent.json", JSON.stringify({ jid, content }));
      return { key: { id: "offline-id" } };
    },
  };
}
`;

test("WhatsApp bridge pairs, reopens, sends plain text and logs out offline", { timeout: 30_000 }, async (t) => {
  const cwd = await mkdtemp(path.join(tmpdir(), "mlx-whatsapp-"));
  const session = path.join(cwd, "session");
  const worker = path.join(session, "whatsapp-login.pid");
  async function run(...args) {
    const { stdout } = await exec(process.execPath, ["bridge.mjs", ...args, "--session-root", session], {
      cwd, timeout: 10_000, windowsHide: true,
    });
    return JSON.parse(stdout);
  }
  t.after(async () => {
    try {
      if (existsSync(worker)) await run("logout");
    } finally {
      await rm(cwd, { recursive: true, force: true, maxRetries: 5 });
    }
  });
  const stub = path.join(cwd, "node_modules", "@whiskeysockets", "baileys");
  await mkdir(stub, { recursive: true });
  await writeFile(path.join(stub, "package.json"), JSON.stringify({ exports: "./index.mjs" }));
  await writeFile(path.join(stub, "index.mjs"), baileys);
  await copyFile(bridge, path.join(cwd, "bridge.mjs"));

  const login = await run("login-start");
  assert.equal(login.status, "pending_qr");
  assert.equal(login.qr_code, "offline-qr");
  assert.equal((await run("probe")).status, "pending_qr");
  await writeFile(path.join(cwd, "approved"), "");
  const signal = AbortSignal.timeout(5_000);
  while (existsSync(worker)) await delay(25, undefined, { signal });
  assert.equal(JSON.parse(await readFile(path.join(session, "session.json"), "utf8")).status, "connected");
  assert.equal((await run("login-start")).status, "connected");
  assert.equal((await run("probe")).status, "healthy");

  const text = "Olá!\nSegunda linha.";
  const send = () => run("send", "--target", "whatsapp:+1 (555) 010-0000", "--message", text);
  assert.deepEqual(await send(), { message_id: "offline-id" });
  assert.deepEqual(JSON.parse(await readFile(path.join(cwd, "sent.json"), "utf8")), {
    jid: "15550100000@s.whatsapp.net", content: { text },
  });
  assert.equal((await run("logout")).status, "logged_out");
  assert.equal((await run("probe")).status, "not_logged_in");
  await assert.rejects(send(), { code: 1, stderr: /WhatsApp account is not logged in/ });
});
