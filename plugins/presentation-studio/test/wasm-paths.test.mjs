import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

for (const name of ["presentation-studio", "presentation-templates"]) {
  test(name + " ships without local build paths", async () => {
    const wasm = await readFile(new URL("../../" + name + "/plugin.wasm", import.meta.url));
    assert.ok(WebAssembly.validate(wasm));
    // Keep the offending bytes out of public CI logs.
    const local = /[a-z]:[\\/]|\/(?:Users|home)\/[^/]+\/|\/[^/\0]+\/\.cargo\//i;
    assert.ok(!local.test(wasm.toString("latin1")), "Rebuild with npm run build:wasm");
  });
}
