#!/usr/bin/env node
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { constants, createReadStream } from "node:fs";
import fs from "node:fs/promises";
import path from "node:path";
import { isDirectRun, mkdtemp, repoRoot } from "./_lib.mjs";

// Pin the actual release commits. Neither daemon implements --version.
export const revisions = Object.freeze({
  legacy: "5ef94d7ed8e6744725fdaf46a30ad40299526ff3",
  target: "38ba14052c7232429b3c5b9bed982c8631344c64",
});
const versions = { legacy: "0.1.5", target: "0.1.6" };
const suffix = process.platform === "win32" ? ".exe" : "";

function binaries(dir) {
  return {
    legacy: path.join(dir, "daemon-015" + suffix),
    target: path.join(dir, "daemon-016" + suffix),
  };
}

async function digest(file) {
  const stat = await fs.lstat(file);
  assert(stat.isFile() && stat.size > 0, "Expected a nonempty daemon binary");
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

async function describe(files) {
  const sha256 = { legacy: await digest(files.legacy), target: await digest(files.target) };
  assert.notEqual(sha256.legacy, sha256.target, "Expected two distinct daemon builds");
  return { schema: 1, platform: process.platform, arch: process.arch, revisions, sha256 };
}

export async function verifyBuild(dir) {
  const root = path.resolve(dir);
  const manifestPath = path.join(root, "manifest.json");
  assert((await fs.lstat(root)).isDirectory() && (await fs.lstat(manifestPath)).isFile(),
    "Expected a migration build directory and manifest.json");
  const manifest = JSON.parse(await fs.readFile(manifestPath, "utf8"));
  const files = binaries(root);
  assert.deepEqual(manifest, await describe(files), "Migration build manifest or binary digest mismatch");
  return { ...files, manifest };
}

async function build(dir) {
  const root = path.resolve(dir);
  await fs.mkdir(root, { mode: 0o700 }); // Exclusive. Never replace or clean caller-supplied paths.
  const temp = await mkdtemp("mlx-migrate-");
  try {
    const env = {
      ...process.env, CARGO_TARGET_DIR: path.join(temp, "build"),
      CARGO_PROFILE_DEV_DEBUG: "0", CARGO_INCREMENTAL: "0",
      GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1",
    };
    const exec = (cwd, command, args) => execFileSync(command, args, { cwd, env, windowsHide: true, stdio: "inherit" });
    const files = binaries(root);
    for (const [role, revision] of Object.entries(revisions)) {
      const source = path.join(temp, role);
      const archive = role + ".tar";
      await fs.mkdir(source);
      exec(repoRoot, "git", ["archive", "--format=tar", "--output=" + path.join(temp, archive), revision]);
      exec(temp, "tar", ["-xf", archive, "-C", role]);
      const toml = await fs.readFile(path.join(source, "Cargo.toml"), "utf8");
      const version = /^\[workspace\.package\]\s+version\s*=\s*"([^"]+)"/m.exec(toml)?.[1];
      assert.equal(version, versions[role], "Unexpected workspace version for " + revision);
      exec(source, "cargo", ["build", "--locked", "-p", "mlx-ollama-daemon"]);
      await fs.copyFile(path.join(env.CARGO_TARGET_DIR, "debug", "mlx-ollama-daemon" + suffix),
        files[role], constants.COPYFILE_EXCL);
    }
    const manifest = await describe(files);
    await fs.writeFile(path.join(root, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n", { flag: "wx" });
    console.log(JSON.stringify(manifest, null, 2));
  } finally {
    await fs.rm(temp, { recursive: true, force: true, maxRetries: 5 });
  }
}

if (isDirectRun(import.meta.url)) {
  const [dir, ...extra] = process.argv.slice(2);
  if (!dir || dir.startsWith("-") || extra.length) {
    console.error("Usage: node scripts/release-gate/migration-build.mjs NEW_DIRECTORY");
    process.exitCode = 1;
  } else {
    build(dir).catch(error => {
      console.error(error.message);
      process.exitCode = 1;
    });
  }
}
