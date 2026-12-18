import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM, VirtualConsole } from "jsdom";

const readUi = (name) => readFileSync(new URL(`../ui/${name}`, import.meta.url), "utf8");

test("translation keys preserve every template placeholder in both languages", () => {
  const dom = loadPage({ savedLanguage: "pt-BR" });
  try {
    const { MLXPilotLocaleCatalog: catalog, MLXPilotLocale } = dom.window;
    for (const [namespace, entries] of Object.entries(catalog)) {
      for (const [key, value] of Object.entries(entries.text || entries)) {
        assert.equal(typeof value, "string", namespace + " " + key);
        if (key.trim()) assert.ok(value.trim(), namespace + " " + key);
      }
      for (const [raw, translated] of Object.entries(entries.templates || {})) {
        const original = JSON.parse(raw);
        assert.equal(translated.length, original.length, namespace + " " + raw);
        // A null segment reuses the exact English fragment between placeholders.
        assert.ok(translated.every(part => part === null || typeof part === "string"));
        const tokens = original.slice(1).map((_, i) => "⟦" + i + "⟧");
        const result = MLXPilotLocale.createTranslator(namespace)(original, ...tokens);
        assert.deepEqual(result.match(/⟦\d+⟧/gu) || [], tokens);
      }
    }
    for (const [, key] of readUi("desktop.js").matchAll(/\bt\('([^']+)'\)/g)) {
      assert.ok(Object.hasOwn(catalog.app.text, key), key);
    }
    const source = loadPage();
    try {
      for (const control of source.window.document.querySelectorAll("#appearance, #appearance *, #commands, #commands *, #settings-jump, #jump-latest, #stop-chat, #open-commands, #filter-sessions, #sidebar-resize, #web-search-toggle")) {
        const strings = ["title", "aria-label", "placeholder"].map(attr => control.getAttribute(attr));
        for (const node of control.childNodes) {
          if (node.nodeType === 3 && control.tagName !== "KBD" && /\p{L}/u.test(node.textContent)) strings.push(node.textContent.trim());
        }
        for (const key of strings.filter(Boolean)) assert.ok(Object.hasOwn(catalog.index, key), key);
      }
    } finally { source.window.close(); }
  } finally { dom.window.close(); }
});

function loadPage({ query = "", savedLanguage } = {}) {
  const dom = new JSDOM(readUi("index.html"), {
    url: `https://desktop.test/${query}`,
    runScripts: "outside-only",
    virtualConsole: new VirtualConsole(),
  });
  if (savedLanguage) dom.window.localStorage.setItem("mlxPilotLanguage", savedLanguage);
  for (const script of ["locale-catalog.js", "locale.js"]) dom.window.eval(readUi(script));
  return dom;
}

test("desktop starts in English and remembers the language picked in the top bar", () => {
  const dom = loadPage();
  const { document, localStorage, Event } = dom.window;
  const picker = document.getElementById("desktop-language");
  assert.equal(document.documentElement.lang, "en-US");
  assert.equal(picker.value, "en-US");
  assert.equal(picker.getAttribute("aria-label"), "Interface language");
  assert.equal(document.getElementById("startup-retry").textContent, "Retry");
  picker.value = "pt-BR";
  picker.dispatchEvent(new Event("change"));
  assert.equal(localStorage.getItem("mlxPilotLanguage"), "pt-BR");
  dom.window.close();
});

test("Portuguese localizes the shell, attributes, and dynamic template punctuation", () => {
  const dom = loadPage({ savedLanguage: "pt-BR" });
  const { document, MLXPilotLocale } = dom.window;
  const picker = document.getElementById("desktop-language");
  assert.equal(document.documentElement.lang, "pt-BR");
  assert.equal(picker.value, "pt-BR");
  assert.equal(picker.getAttribute("aria-label"), "Idioma da interface");
  assert.match(document.querySelector('button[data-panel="agent"]').textContent, /Agente/);
  const suggestion = document.querySelector("#agent-empty-template").content.querySelector(".agent-prompt-card");
  assert.equal(suggestion.textContent, "Revisar ambiente");
  assert.match(suggestion.dataset.agentPrompt, /^Revise a configuração/);

  const channels = MLXPilotLocale.createTranslator("agent-channels");
  const id = "account user named in English";
  assert.equal(channels`Account ${"telegram"}:${id} saved.`, `Conta telegram:${id} salva.`);
  const control = MLXPilotLocale.createTranslator("agent-control-plane");
  assert.equal(control`Overrides saved for ${"agent"}.`, "Overrides agent salvos.");
  assert.equal(control`Policy updated for ${"agent"}.`, "Politica agent atualizada.");
  dom.window.close();
});

test("the workflow catalog translates built-in labels without changing request values", () => {
  const dom = loadPage();
  dom.window.eval(readUi("workflow-labels.js"));
  const payload = {
    nodes: [
      {
        kind: "trigger.manual",
        label: "Gatilho manual",
        defaults: { sample: { value: "texto de teste" } },
        fields: [{ key: "sample", label: "Payload de teste" }],
      },
      { kind: "custom.trigger", label: "Meu gatilho" },
    ],
  };
  const english = dom.window.localizeWorkflowCatalog(payload, "en-US");
  assert.equal(english.nodes[0].label, "Manual trigger");
  assert.equal(english.nodes[0].fields[0].key, "sample");
  assert.equal(english.nodes[0].defaults.sample.value, "texto de teste");
  assert.equal(english.nodes[1].label, "Meu gatilho");
  assert.equal(payload.nodes[0].label, "Gatilho manual");
  assert.equal(dom.window.localizeWorkflowCatalog(payload, "pt-BR"), payload);
  dom.window.close();
});
