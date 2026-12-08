import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM, VirtualConsole } from "jsdom";

const readUi = (name) => readFileSync(new URL(`../ui/${name}`, import.meta.url), "utf8");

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
