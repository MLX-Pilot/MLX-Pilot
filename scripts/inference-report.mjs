// Human-readable view only. Decisions always use the unrounded raw data.
const number = (value, digits = 1) => value == null ? "—" : value.toFixed(digits).replace(".", ",");
const change = ratio => (ratio >= 1 ? "+" : "") + number(100 * (ratio - 1)) + "%";
const text = value => String(value).replace(/[\r\n|<>\x60]/g, " ");
const labels = { warmup: "Aquecimento", repeat: "Repetição", short: "Curta", long: "Longa", quality: "Sonda",
  json: "JSON", code: "Código", reasoning: "Raciocínio", conversation: "Conversa", documents: "Documentos",
  python: "Python aberto", prose: "Prosa livre" };
const status = { approved: "Aprovado", rejected: "Reprovado", inconclusive: "Inconclusivo",
  "needs-confirmation": "Falta confirmação em ordem inversa" };

export function markdown(report) {
  const runs = report.runs ?? [report];
  const tags = report.runs ? ["A1", "B1", "B2", "A2"] : ["Medição"];
  const out = ["# Benchmark de inferência", ""];
  if (!report.runs) {
    out.push(text(report.environment.machine) + " · " + text(report.model.quant) + " · " + report.model.context + " tokens", "");
    if (report.control_issues.length) out.push("**Controle insuficiente**", "", ...report.control_issues.map(s => "- " + s), "");
    if (report.failed_cases.length) out.push("Casos sem ponto — " + report.failed_cases.join(", ") + ".", "");
  }
  if (report.status) out.push("**" + status[report.status] + "**", "");
  for (const [i, p] of (report.pairs ?? []).entries()) {
    const name = i === 0 ? "B1 frente a A1" : "B2 frente a A2";
    out.push("- " + name + " · " + change(p.speedup) + " na média geométrica das taxas de ponta a ponta.");
    if (p.reasons.length) out.push("  - Falhou em " + p.reasons.join(", ") + ".");
  }
  if (report.issues.length) out.push("", "**Comparação bloqueada**", "", ...report.issues.map(reason => "- " + text(reason)));
  out.push("", "As latências estão em ms, com mediana e p95. As taxas são medianas em tokens/s. O traço indica uma medida ausente ou sem gabarito.", "",
    "| Grupo | Rodada | N | Acertos | No limite | Geração | Ponta a ponta | TTFT | Total |",
    "|---|---|---:|---:|---:|---:|---:|---:|---:|");
  for (const [group, label] of Object.entries(labels)) {
    for (const [i, run] of runs.entries()) {
      const g = run.groups[group];
      const times = stat => number(stat.median, 0) + " / " + number(stat.p95, 0);
      out.push("| " + [label, tags[i], g.n, g.correct ?? "—", g.at_limit,
        number(g.generation_tps?.median), number(g.e2e_tps?.median), times(g.ttft_ms), times(g.total_ms)].join(" | ") + " |");
    }
  }
  out.push("", "## Memória em MiB", "", "| Rodada | Motor | Pico RSS | Pico VRAM | Mínimo livre no sistema | Amostras |",
    "|---|---|---:|---:|---:|---:|");
  for (const [i, { runtime, memory: m }] of runs.entries()) {
    out.push("| " + [tags[i], text(runtime.engine), number(m?.peak_rss_mib), number(m?.peak_vram_mib),
      number(m?.min_free_mib), m?.samples ?? "—"].join(" | ") + " |");
  }
  return out.join("\n");
}
