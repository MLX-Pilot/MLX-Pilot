import { execFileSync } from "node:child_process";
import { copyFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

// Both guests are embedded verbatim in every desktop executable.
const repo = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const cargo = resolve(process.env.CARGO_HOME || join(homedir(), ".cargo"));
const target = "wasm32-unknown-unknown";
for (const name of ["presentation-studio", "presentation-templates"]) {
  const cwd = join(repo, "plugins", name, "guest");
  const env = {
    ...process.env,
    CARGO_ENCODED_RUSTFLAGS: [
      "--remap-path-prefix=" + repo + "=/mlx-pilot",
      "--remap-path-prefix=" + cargo + "=/cargo",
    ].join("\x1f"),
  };
  execFileSync("cargo", [
    "build", "--locked", "--release", "--target", target, "--target-dir", "target",
  ], { cwd, env, stdio: "inherit" });
  const file = name.replaceAll("-", "_") + "_plugin.wasm";
  await copyFile(join(cwd, "target", target, "release", file), join(cwd, "..", "plugin.wasm"));
}
