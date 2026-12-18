// Bilingual activity labels keep all free-form model content out of the feed.
const t = window.MLXPilotLocale.createTranslator("monitor", {
  "Agent monitor": "Monitor de agentes",
  "Recent runs": "Execuções recentes",
  "Activity": "Atividade",
  "Phases and agents": "Fases e agentes",
  "No runs yet": "Nenhuma execução ainda",
  "Start an Agent request to follow its progress here.": "Inicie uma solicitação no Agent para acompanhar o progresso aqui.",
  "Main agent": "Agente principal",
  "Delegations": "Delegações",
  "Cancel run": "Cancelar execução",
  "Active": "Em execução",
  "Elapsed": "Tempo ativo",
  "Estimated prompt tokens": "Tokens de entrada estimados",
  "Tools": "Ferramentas",
  "Waiting for activity": "Aguardando atividade",
  "Monitor unavailable. Retrying…": "Monitor indisponível. Tentando novamente…",
  "Could not cancel this run.": "Não foi possível cancelar esta execução.",
  "Running": "Em execução",
  "Completed": "Concluída",
  "Failed": "Falhou",
  "Cancelled": "Cancelada",
  "Agent started": "Agente iniciado",
  "Processing": "Processando",
  "Reasoning": "Raciocinando",
  "Writing response": "Escrevendo resposta",
  "Tool started": "Ferramenta iniciada",
  "Tool finished": "Ferramenta concluída",
  "Tool denied": "Ferramenta negada",
  "Delegation finished": "Delegação concluída",
});
const labels = {
  running: "Running", completed: "Completed", failed: "Failed", cancelled: "Cancelled",
  started: "Agent started", processing: "Processing", thinking: "Reasoning",
  answering: "Writing response", tool_call: "Tool started", tool_result: "Tool finished",
  tool_denied: "Tool denied", delegated: "Delegation finished",
};
const base = "/agent/orchestration";
const language = document.documentElement.lang || "en-US";
const clock = new Intl.DateTimeFormat(language, { timeStyle: "medium" });
const timestamp = new Intl.DateTimeFormat(language, { dateStyle: "short", timeStyle: "medium" });
const number = new Intl.NumberFormat(language);
const seconds = new Intl.NumberFormat(language, { style: "unit", unit: "second" });
const duration = ms => seconds.format(Math.floor(ms / 1000));
const status = key => t(labels[key] || "Activity");

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function stats(metrics) {
  return [
    duration(metrics.elapsed_ms),
    number.format(metrics.tokens_total) + " " + t("Estimated prompt tokens").toLocaleLowerCase(language),
    t("Tools") + " " + number.format(metrics.tool_calls),
  ].join(" · ");
}

window.closeMonitor = () => {};
window.openMonitor = (api, daemonUrl) => {
  window.closeMonitor();
  const root = document.getElementById("panel-monitor");
  const controller = new AbortController();
  const { signal } = controller;
  const heading = element("h2", t("Agent monitor"));
  const notice = element("span", "", "monitor-notice");
  notice.setAttribute("role", "status");
  const header = element("header");
  header.append(heading, notice);
  const runs = element("div", undefined, "monitor-runs");
  const rail = element("aside");
  rail.append(element("h3", t("Recent runs")), runs);
  const title = element("h3", t("Activity"));
  const cancel = element("button", t("Cancel run"), "monitor-cancel");
  cancel.hidden = true;
  const info = element("div", "", "monitor-info");
  const feed = element("ol", undefined, "monitor-feed");
  feed.setAttribute("role", "log");
  feed.setAttribute("aria-label", t("Activity"));
  const center = element("section", undefined, "monitor-center");
  const line = element("div", undefined, "monitor-line");
  line.append(title, cancel);
  center.append(line, info, feed);
  const sides = element("div");
  const aside = element("aside");
  aside.append(element("h3", t("Phases and agents")), sides);
  const footer = element("footer");
  root.replaceChildren(header, rail, center, aside, footer);

  let selected = "";
  let latest = null;
  let stream = null;
  let cursor = 0;
  let timer;
  let request = 0;
  let polling = false;
  const path = () => base + "/" + encodeURIComponent(selected);
  function disconnect() {
    stream?.close();
    stream = null;
  }
  window.closeMonitor = () => {
    clearTimeout(timer);
    controller.abort();
    disconnect();
  };

  function append(event) {
    if (!Number.isSafeInteger(event.seq) || event.seq <= cursor) return;
    cursor = event.seq;
    const stick = feed.scrollHeight - feed.clientHeight - feed.scrollTop < 40;
    const row = element("li");
    row.dataset.kind = event.kind;
    row.append(element("time", clock.format(new Date(event.ts))), element("span", status(event.kind)));
    if (event.tool) row.append(element("code", event.tool));
    feed.append(row);
    while (feed.childElementCount > 1000) feed.firstElementChild.remove();
    if (stick) feed.scrollTop = feed.scrollHeight;
  }

  function connect() {
    if (stream || polling || !window.EventSource) return;
    const source = new EventSource(daemonUrl + path() + "/stream?after=" + cursor);
    stream = source;
    source.addEventListener("activity", e => {
      if (stream !== source) return;
      const event = JSON.parse(e.data);
      append(event);
      if (["completed", "failed", "cancelled"].includes(event.kind)) {
        disconnect();
        void refresh();
      }
    });
    source.addEventListener("resync", () => {
      if (stream !== source) return;
      disconnect();
      cursor = 0;
      feed.replaceChildren();
      void refresh();
    });
    source.onerror = () => {
      if (stream !== source) return;
      disconnect();
      polling = true;
      void refresh();
    };
  }

  function show(run) {
    title.textContent = run.label;
    info.textContent = status(run.status) + " · " + stats(run.metrics);
    cancel.hidden = !run.can_cancel;
    cancel.disabled = false;
    for (const event of run.events) append(event);
    sides.replaceChildren(...run.phases.map(phase => {
      const group = element("section", undefined, "monitor-phase");
      const name = t(phase.name === "main" ? "Main agent" : "Delegations");
      const progress = element("progress");
      progress.setAttribute("aria-label", name);
      progress.value = phase.progress;
      group.append(element("strong", name), progress);
      for (const agent of phase.agents) {
        group.append(element("p", agent.label), element("small", status(agent.status) + " · " + stats(agent.metrics)));
      }
      return group;
    }));
    if (run.status === "running") connect();
    else disconnect();
  }

  function select(id) {
    selected = id;
    cursor = 0;
    latest = null;
    polling = false;
    disconnect();
    cancel.hidden = true;
    feed.replaceChildren();
    sides.replaceChildren();
    title.textContent = t("Activity");
    info.textContent = t("Waiting for activity");
  }

  function renderList(list) {
    const { metrics, runs: items } = list;
    const metricsRows = [
      ["Active", number.format(metrics.active_runs)],
      ["Elapsed", duration(metrics.active_elapsed_ms)],
      ["Estimated prompt tokens", number.format(metrics.total_tokens)],
      ["Tools", number.format(metrics.total_tool_calls)],
    ];
    footer.replaceChildren(...metricsRows.map(([label, value]) => {
      const cell = element("span", t(label));
      cell.append(element("strong", value));
      return cell;
    }));
    if (!items.length) {
      select("");
      runs.textContent = t("No runs yet");
      info.textContent = t("Start an Agent request to follow its progress here.");
      return;
    }
    if (!items.some(run => run.run_id === selected)) select(items[0].run_id);
    const existing = new Map(Array.from(runs.children, button => [button.dataset.id, button]));
    if (!existing.size) runs.replaceChildren();
    items.forEach((run, index) => {
      let button = existing.get(run.run_id);
      if (!button) {
        button = element("button");
        button.dataset.id = run.run_id;
        button.append(element("strong", run.label), element("time", timestamp.format(new Date(run.started_at))), element("small"));
        button.addEventListener("click", () => {
          if (selected === run.run_id) return;
          select(run.run_id);
          void refresh();
        });
      }
      button.firstElementChild.textContent = run.label;
      button.lastElementChild.textContent = status(run.status) + " · " + duration(run.metrics.elapsed_ms);
      button.dataset.status = run.status;
      button.setAttribute("aria-pressed", String(selected === run.run_id));
      if (runs.children[index] !== button) runs.insertBefore(button, runs.children[index] || null);
      existing.delete(run.run_id);
    });
    for (const button of existing.values()) button.remove();
  }

  async function refresh() {
    const generation = ++request;
    clearTimeout(timer);
    try {
      const list = await api(base, { signal });
      if (signal.aborted || generation !== request) return;
      renderList(list);
      notice.textContent = "";
      if (selected) {
        const summary = list.runs.find(run => run.run_id === selected);
        if (latest !== JSON.stringify(summary) || polling || summary.status === "running") {
          const run = await api(path(), { signal });
          if (signal.aborted || generation !== request) return;
          show(run);
          latest = JSON.stringify(summary);
        }
      }
    } catch {
      if (!signal.aborted && generation === request) notice.textContent = t("Monitor unavailable. Retrying…");
    } finally {
      if (!signal.aborted && generation === request) timer = setTimeout(refresh, 3000);
    }
  }

  cancel.addEventListener("click", async () => {
    const id = selected;
    cancel.disabled = true;
    try {
      await api(path() + "/cancel", { method: "POST", signal });
      if (!signal.aborted && selected === id) void refresh();
    } catch {
      if (!signal.aborted && selected === id) {
        notice.textContent = t("Could not cancel this run.");
        cancel.disabled = false;
      }
    }
  });
  return refresh();
};
