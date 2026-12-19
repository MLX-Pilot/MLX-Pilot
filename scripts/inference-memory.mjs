import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { freemem } from "node:os";
import { promisify } from "node:util";

const run = promisify(execFile);
const interval = 400;

function checkIds(pid, gpu) {
  assert(pid == null || (Number.isSafeInteger(pid) && pid > 0), "Invalid server PID");
  assert(gpu == null || (Number.isSafeInteger(gpu) && gpu >= 0), "Invalid GPU index");
}

// Both commands emit only PID, parent PID and RSS / working set in KiB.
// Sum the server and its live descendants. Shared pages may count twice.
const processTable = process.platform === "win32"
  ? ["powershell.exe", ["-NoProfile", "-NonInteractive", "-Command",
    "Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,WorkingSetSize -ErrorAction Stop | " +
    "ForEach-Object { '{0} {1} {2}' -f $_.ProcessId, $_.ParentProcessId, [int64]($_.WorkingSetSize / 1KB) }"]]
  : ["ps", ["-axo", "pid=,ppid=,rss="]];

function treeMiB(text, root) {
  const rss = new Map(), children = new Map();
  for (const line of text.trim().split(/\r?\n/)) {
    const fields = line.trim().split(/\s+/).map(Number);
    assert(fields.length === 3 && fields.every(x => Number.isSafeInteger(x) && x >= 0));
    const [pid, parent, kib] = fields;
    rss.set(pid, kib);
    if (!children.has(parent)) children.set(parent, []);
    children.get(parent).push(pid);
  }
  assert(rss.get(root) > 0);
  const tree = new Set([root]);
  let sum = 0;
  for (const pid of tree) {
    sum += rss.get(pid);
    for (const child of children.get(pid) ?? []) tree.add(child);
  }
  return sum / 1024;
}

// The interval is a target. Skip ticks during slow OS queries instead of
// starting overlapping collectors. Always bracket the run with two samples.
export async function startMemory({ pid, gpu }, execute = run) {
  checkIds(pid, gpu);
  const memory = { interval_ms: interval, samples: 0, min_free_mib: null,
    peak_rss_mib: null, peak_vram_mib: null, errors: [] };

  async function peak(key, [command, args], parse) {
    if (memory.errors.includes(key)) return;
    try {
      const { stdout } = await execute(command, args, { timeout: 5000, windowsHide: true });
      memory[key] = Math.max(memory[key] ?? 0, parse(stdout));
    } catch {
      // Never export command output or treat a partial trace as a usable peak.
      memory[key] = null;
      memory.errors.push(key);
    }
  }

  async function sample() {
    memory.samples++;
    memory.min_free_mib = Math.min(memory.min_free_mib ?? Infinity, freemem() / 2 ** 20);
    await Promise.all([
      pid != null && peak("peak_rss_mib", processTable, text => treeMiB(text, pid)),
      gpu != null && peak("peak_vram_mib", ["nvidia-smi",
        ["--id=" + gpu, "--query-gpu=memory.used", "--format=csv,noheader,nounits"]], text => {
        assert(/^\d+$/.test(text.trim()) && Number.isSafeInteger(Number(text)));
        return Number(text);
      }),
    ]);
  }

  await sample();
  let pending;
  const timer = setInterval(() => {
    pending ??= sample().finally(() => { pending = undefined; });
  }, interval).unref();
  return async () => {
    clearInterval(timer);
    await pending;
    await sample();
    return memory;
  };
}

export function validateMemory(memory, { pid, gpu }) {
  checkIds(pid, gpu);
  assert(pid != null || gpu != null, "Memory comparison requires --pid or --gpu");
  assert(memory?.interval_ms === interval && Number.isSafeInteger(memory.samples) && memory.samples >= 2 &&
    Number.isFinite(memory.min_free_mib) && memory.min_free_mib >= 0 &&
    Array.isArray(memory.errors) && !memory.errors.length, "Incomplete memory samples");
  for (const [key, id] of [["peak_rss_mib", pid], ["peak_vram_mib", gpu]]) {
    const value = memory[key];
    assert(id == null ? value === null : Number.isFinite(value) && value > 0, "Invalid " + key);
  }
}
