import assert from "node:assert/strict";
import { test } from "node:test";
import { startMemory, validateMemory } from "./inference-memory.mjs";

test("sample independent peaks of the full process tree and the selected GPU", async () => {
  const options = { pid: 7, gpu: 0 };
  const gpuSamples = ["777\r\n", "1024\r\n"];
  const processSamples = ["   8 7 1024\r\n 9 8 2048\r\n 7 1 512\r\n 1 0 65536\r\n", "7 1 256\n"];
  const stop = await startMemory(options, async (command, args) => {
    if (command === "nvidia-smi") {
      assert.deepEqual(args, ["--id=0", "--query-gpu=memory.used", "--format=csv,noheader,nounits"]);
      return { stdout: gpuSamples.shift() };
    }
    return { stdout: processSamples.shift() };
  });
  const memory = await stop();
  validateMemory(memory, options);
  assert.equal(memory.peak_rss_mib, 3.5);
  assert.equal(memory.peak_vram_mib, 1024);
  assert.equal(memory.samples, 2);
  for (const bad of [{ samples: 1 }, { min_free_mib: -1 }, { peak_rss_mib: null },
    { peak_vram_mib: 0 }, { peak_rss_mib: Infinity }, { errors: ["peak_rss_mib"] }]) {
    assert.throws(() => validateMemory({ ...memory, ...bad }, options));
  }
  assert.throws(() => validateMemory(memory, { pid: 7 }), /peak_vram_mib/);
});

test("a missing PID or unavailable GPU invalidates even previously successful samples", async () => {
  for (const failed of ["missing", "unavailable"]) {
    const options = { pid: 123, gpu: 1 };
    const processes = ["123 1 1024", "456 1 4096"];
    const gpu = ["4096", "N/A"];
    const stop = await startMemory(options, async command => {
      if (command !== "nvidia-smi") return { stdout: processes.shift() };
      if (failed === "missing") throw Error("private details");
      return { stdout: gpu.shift() };
    });
    const memory = await stop();
    assert.equal(memory.peak_rss_mib, null);
    assert.equal(memory.peak_vram_mib, null);
    assert.deepEqual(memory.errors.toSorted(), ["peak_rss_mib", "peak_vram_mib"]);
    assert(!JSON.stringify(memory).includes("private"));
    assert.throws(() => validateMemory(memory, options), /Incomplete memory/);
  }
});

test("a system-only observation is diagnostic and invalid IDs are rejected up front", async () => {
  const stop = await startMemory({});
  const memory = await stop();
  assert.equal(memory.peak_rss_mib, null);
  assert.equal(memory.peak_vram_mib, null);
  assert(memory.min_free_mib >= 0);
  assert.throws(() => validateMemory(memory, {}), /requires/);
  for (const ids of [{ pid: 0 }, { pid: "1" }, { gpu: -1 }, { gpu: "0;foo" }, { gpu: 0.5 }]) {
    await assert.rejects(startMemory(ids), /Invalid/);
  }
});

test("a single collector leaves the other metric null, including on unified memory hardware", async () => {
  for (const ids of [{ pid: 7 }, { gpu: 0 }]) {
    const stop = await startMemory(ids, async command => {
      assert.equal(command === "nvidia-smi", ids.gpu != null);
      return { stdout: ids.pid ? "7 1 1024" : "2048" };
    });
    const memory = await stop();
    validateMemory(memory, ids);
    assert.equal(memory.peak_rss_mib, ids.pid ? 1 : null);
    assert.equal(memory.peak_vram_mib, ids.pid ? null : 2048);
  }
});
