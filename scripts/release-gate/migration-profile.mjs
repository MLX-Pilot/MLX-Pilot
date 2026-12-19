import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { readJson, writeJson } from "./_lib.mjs";

const localModel = path.join("team A", "demo.gguf");
const download = "offline.gguf";
const plugin = "migration_probe";
const pluginRoute = "/agent/wasm-plugins";
const configRoute = pluginRoute + "/" + plugin + "/configuration";
const memory = { enabled: true, config: { backend: "local", tags: ["azul", "revisão"] } };
const sha = bytes => createHash("sha256").update(bytes).digest("hex");

// (module (func (export "sample") (result i32) i32.const 0))
// Install through the real plugin API, without invoking a guest or a provider.
const wasm = Buffer.from("0061736d010000000105016000017f03020100070a010673616d706c6500000a0601040041000b", "hex");
const manifest = {
  api_version: 1, id: plugin, name: "Migration probe", version: "1.2.3",
  permissions: ["compute", "documents:read", "documents:write"],
  tools: [{ name: "sample", export: "sample", description: "Fixture", parameters: { type: "object" } }],
};
const grants = ["compute", "documents:read"];

function settings(h) {
  return {
    schema_version: 3, local_provider: "llamacpp",
    models_dir: path.join(h.root, "models"), remote_downloads_dir: path.join(h.root, "downloads"),
    llamacpp_context_size: 6144, llamacpp_auto_start: false, llamacpp_auto_install: false,
    ollama_auto_start: false, ollama_auto_install: false,
    agent: {
      provider: "custom", model_id: localModel, workspace_root: h.workspace,
      temperature: 0.25, max_history_messages: 17, enabled_skills: ["review"],
      runtime_variant: "hermes_inspired", provider_profile_id: "fixture",
      provider_profiles: [
        { id: "fixture", provider: "custom", model_id: localModel, runtime_variant: "hermes-inspired" },
        { id: "planner", provider: "custom", model_id: "other.gguf", runtime_variant: "ooda" },
      ],
    },
  };
}

function sentinels(h) {
  return new Map([
    [path.join("models", localModel), Buffer.from("GGUF\0synthetic-local")],
    [path.join("downloads", download), Buffer.from("GGUF\0synthetic-download")],
    [path.relative(h.root, path.join(h.workspace, "skills", "review", "SKILL.md")), "# Revisão\n"],
    [path.relative(h.root, path.join(h.workspace, "projeto A", "rascunho.txt")), "Criação nº 1\r\n"],
    [path.join("workspace-b", "projeto A", "rascunho.txt"), "Isolated workspace\n"],
  ]);
}

export async function prepareProfile(h) {
  await writeJson(h.settingsPath, settings(h));
  for (const [name, content] of sentinels(h)) {
    const file = path.join(h.root, name);
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, content, { flag: "wx" });
  }
}

export async function seedProfile(api, h) {
  // This saves a full settings.json using the 0.1.5 serializer.
  await api("POST", "/agent/plugins/config", { plugin_id: "memory", ...memory });
  const document = await api("POST", "/presentations", { title: "Plano de revisão" });
  assert.ok(document.id);
  await api("POST", pluginRoute, { manifest, wasm_base64: wasm.toString("base64"), grants });
  await api("PUT", configRoute, {
    grants, services: {}, documents: { ids: [document.id], allow_create: false },
  });
  await api("PATCH", pluginRoute + "/" + plugin, { enabled: false });
  const files = Object.fromEntries([...sentinels(h)].map(([name, bytes]) => [name, sha(bytes)]));
  const packagePath = path.join("presentation-studio", "plugins", plugin + ".json");
  files[packagePath] = sha(await fs.readFile(path.join(h.root, packagePath)));
  return { originalSettings: await readJson(h.settingsPath), files, models: [localModel, download], pluginIds: ["memory", plugin], document };
}

function verifyAgent(actual, expected, normalized) {
  const { runtime_variant, provider_profiles, ...preferences } = expected;
  for (const [key, value] of Object.entries(preferences)) assert.deepEqual(actual[key], value, key);
  assert.equal(actual.runtime_variant, normalized ? "internal" : runtime_variant);
  assert.equal(actual.provider_profiles.length, provider_profiles.length);
  for (const [i, profile] of provider_profiles.entries()) {
    const saved = actual.provider_profiles[i];
    for (const [key, value] of Object.entries(profile)) {
      const alias = key === "runtime_variant" && value === "hermes-inspired";
      assert.equal(saved[key], normalized && alias ? "internal" : value, profile.id + "/" + key);
    }
  }
}

export async function saveNormalizedProfile(api, h, state) {
  const normalizedSettings = structuredClone(state.originalSettings);
  normalizedSettings.agent.runtime_variant = "internal";
  normalizedSettings.agent.provider_profiles[0].runtime_variant = "internal";
  // Re-save the existing memory preferences. Unlike POST /agent/config this
  // uses the settings file without injecting the daemon's temporary env.
  await api("POST", "/agent/plugins/config", { plugin_id: "memory", ...memory });
  assert.deepEqual(await readJson(h.settingsPath), normalizedSettings);
  // Keep the original snapshot available for the independent rollback check.
  return { ...state, normalizedSettings };
}

export async function verifyOtherWorkspace(api, h, state) {
  // The workspace selected for this launch must not rewrite the saved one.
  assert.equal((await readJson(h.settingsPath)).agent.workspace_root, h.workspace);
  const name = path.join("workspace-b", "projeto A", "rascunho.txt");
  assert.equal(sha(await fs.readFile(path.join(h.root, name))), state.files[name]);
  assert.deepEqual(await api("GET", "/presentations"), []);
  const access = await api("GET", configRoute);
  assert.deepEqual(access.grants, grants);
  assert.deepEqual(access.available_documents, []);
  assert.deepEqual(access.documents, { ids: [], allow_create: false });
}

export async function verifyProfile(api, h, state, upgraded) {
  const disk = await readJson(h.settingsPath);
  assert.deepEqual(disk, state.normalizedSettings ?? state.originalSettings);
  const { agent, ...expected } = settings(h);
  for (const [key, value] of Object.entries(expected)) assert.deepEqual(disk[key], value, key);
  // 0.1.6 normalizes legacy aliases on read. It need not rewrite the file until the next save.
  verifyAgent(disk.agent, agent, upgraded && disk.agent.runtime_variant === "internal");
  verifyAgent(await api("GET", "/agent/config"), agent, upgraded);

  for (const [name, hash] of Object.entries(state.files)) {
    assert.equal(sha(await fs.readFile(path.join(h.root, name))), hash, name + " changed");
  }
  const catalog = await api("GET", "/models");
  const paths = catalog.filter(m => m.provider === "llamacpp" && m.is_available).map(m => m.path);
  const expectedPaths = [path.join(h.root, "models", localModel)];
  if (upgraded) expectedPaths.push(path.join(h.root, "downloads", download));
  assert.deepEqual(paths.sort(), expectedPaths.sort());
  assert.equal(catalog.find(m => m.path === path.join(h.root, "models", localModel))?.id, localModel);

  const builtin = (await api("GET", "/agent/plugins")).find(entry => entry.id === "memory");
  assert.equal(builtin?.enabled, memory.enabled);
  assert.deepEqual(builtin.config, memory.config);
  const entries = (await api("GET", pluginRoute)).filter(entry => entry.manifest.id === plugin);
  assert.equal(entries.length, 1);
  assert.equal(entries[0].enabled, false);
  assert.equal(entries[0].sha256, sha(wasm));
  assert.deepEqual(entries[0].grants, grants);
  const access = await api("GET", configRoute);
  assert.deepEqual(access.documents, { ids: [state.document.id], allow_create: false });
  assert.deepEqual(await api("GET", "/presentations/" + state.document.id), state.document);
}
