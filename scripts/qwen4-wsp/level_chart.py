"""Self-contained comparison of reasoning levels on the same questions."""
import json


def render(rows, path):
    levels = ("off", "low", "high", "xhigh")
    by_id = {level: {r["id"]: r for r in rows[level]} for level in levels}
    ids = by_id["low"].keys()
    if not ids or any(group.keys() != ids or len(rows[level]) != len(ids) for level, group in by_id.items()):
        raise ValueError("Expected matching, unique question IDs")
    data = []
    for key in ids:
        family = by_id["low"][key]["family"]
        if family not in ("registros", "revisoes", "decisoes"):
            raise ValueError("Unknown task family")
        item = {"family": family}
        for level in levels:
            r = by_id[level][key]
            if r["family"] != family:
                raise ValueError("Mismatched task family")
            details = r["usage"].get("completion_tokens_details") or {}
            point = dict(hit=r["correct"], exact=r["strict"], stop=r["finish"] == "stop",
                         ms=r["total_ms"], visible=r["visible_ms"], speed=r["decode"],
                         tokens=r["tokens"], thinking=details.get("reasoning_tokens"))
            if any(v is not None and not isinstance(v, (int, float)) for v in point.values()):
                raise ValueError("Expected numeric measurements")
            item[level] = point
        data.append(item)
    payload = json.dumps(data, allow_nan=False, separators=(",", ":")).replace("<", r"\u003c")
    path.write_text(HTML.replace("/*ROWS*/", payload), encoding="utf8")


HTML = r"""<!doctype html>
<html lang="pt-BR">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="icon" href="data:,">
<title>Qwen4 · Comparação dos níveis de raciocínio</title>
<style>
*{box-sizing:border-box}
body{margin:0;background:#f3f6f5;color:#17333b;font:16px/1.5 system-ui,sans-serif;font-variant-numeric:tabular-nums}
main{max-width:1100px;margin:auto;padding:clamp(13px,4vw,44px)}
header small{color:#046854;font-weight:700;letter-spacing:.08em}
h1{font-size:clamp(1.65rem,4vw,2.6rem);line-height:1.16;letter-spacing:-.035em;margin:10px 0}
h2{font-size:1.14rem;margin:0}
p{color:#425e66;margin:6px 0;font-size:.93rem}
.filters,label{display:flex;align-items:center;gap:9px}
.filters{flex-wrap:wrap;gap:14px 24px;margin:24px 0;font-size:.94rem}
select{font:inherit;background:white;color:inherit;padding:9px;border:1px solid #769392;border-radius:8px;max-width:100%}
label{flex-wrap:wrap}
input{accent-color:#016351;width:20px;height:20px;margin:0}
:focus-visible{outline:3px solid #0564b2;outline-offset:3px}
output{font-weight:700;color:#046854}
section{background:white;border:1px solid #d6e1df;border-radius:16px;margin:16px 0;padding:clamp(12px,2.4vw,26px)}
.row{display:grid;grid-template-columns:12% 1fr 1fr;align-items:center;gap:clamp(12px,4vw,48px);padding:13px 0}
.row+.row,td,th{border-top:1px solid #e0e9e7}
.heads{color:#425e66;font-size:.9rem;font-weight:650}
.bar{background:#e8eeed;height:10px;margin-top:6px;border-radius:5px}
.bar i{display:block;background:#05715e;height:100%;border-radius:inherit}
.time i{background:#9c4c1a}
.value{display:flex;justify-content:space-between;align-items:baseline;flex-wrap:wrap;gap:0 8px}
.value small{color:#425e66}
.scroll{overflow-x:auto;margin:16px 0 10px}
table{width:100%;font-size:.92rem;border-collapse:collapse;text-align:right}
th,td{padding:11px 9px;white-space:nowrap}
tr>:first-child{text-align:left;position:sticky;left:0;background:#fff;padding-left:0}
thead th{font-size:.84rem;color:#425e66;background:#f6f9f8}
.swipe{display:none}
@media(max-width:800px){.swipe{display:block}}
@media(max-width:560px){.row{font-size:.87rem;grid-template-columns:3.3rem 1fr 1fr;gap:9px}.heads{font-size:.8rem}p{font-size:.86rem}.value{align-items:center}}
@media print{main{padding:0}section{break-inside:avoid}.scroll{overflow:visible}table,thead th{font-size:8pt}td,th{padding:6px 3px}}
</style>
<main>
<header><small>MLX PILOT · RTX 5070 · MTP 3</small>
<h1>Raciocínio do Qwen4</h1>
<p>O mesmo Qwen4-35B-A3B Q3_K original em quatro níveis. Low é o padrão do Pilot.</p></header>
<div class="filters">
<label>Tarefa <select id="family">
<option value="">Todas as tarefas</option><option value="registros">Saldos e desempates</option>
<option value="revisoes">Revisões</option><option value="decisoes">Decisões de compra</option>
</select></label>
<label><input type="checkbox" id="complete">Só questões concluídas em Low</label>
<output id="count" aria-live="polite"></output>
</div>
<noscript>Ative o JavaScript para visualizar os dados locais.</noscript>
<section>
<h2>Acertos e tempo de resposta</h2>
<div class="row heads"><span>Nível</span><span>Acertos de conteúdo</span><span>Tempo mediano</span></div>
<div id="chart"></div>
<p id="scale"></p>
</section>
<section>
<h2 id="detail">Qualidade e custo por resposta</h2>
<p>Ganhos são questões que Low errou e o outro nível acertou. Perdas são questões que Low acertou e o outro nível errou.</p>
<p class="swipe">Deslize a tabela para ver as métricas de velocidade e custo.</p>
<div class="scroll" role="region" aria-labelledby="detail" tabindex="0">
<table><thead><tr><th scope="col">Nível</th><th scope="col">Exatos</th><th scope="col">Ganhos</th><th scope="col">Perdas</th>
<th scope="col">Até o texto</th><th scope="col">Tokens/s</th><th scope="col">Gerados</th><th scope="col">Raciocínio</th><th scope="col">s/acerto</th></tr></thead>
<tbody id="stats"></tbody></table>
</div>
<p>A coluna Exatos conta as respostas corretas no formato pedido. O tempo até o primeiro texto visível e a taxa de geração são medianas das medições disponíveis. A taxa inclui o raciocínio.</p>
<p>Gerados e raciocínio são médias de tokens por resposta. Os segundos por acerto dividem o tempo de todas as respostas pelo número de acertos.</p>
</section>
<p>Low vem da rodada anterior, com limite de 512 tokens. Off, High e XHigh rodaram sem limite de saída imposto pelo cliente. O filtro de conclusão remove os mesmos casos de todos os níveis.</p>
</main>
<script>
"use strict";
const rows = /*ROWS*/;
const el = id => document.getElementById(id);
function fmt(n, digits=2) {
  return Number.isFinite(n) ? n.toLocaleString("pt-BR", {minimumFractionDigits:digits, maximumFractionDigits:digits}) : "—";
}
function median(values) {
  const a = values.filter(Number.isFinite).sort((x,y)=>x-y);
  return (a[Math.floor((a.length-1)/2)] + a[Math.floor(a.length/2)])/2;
}
function update() {
  const items = rows.filter(r => (!el("family").value || r.family === el("family").value) &&
                                (!el("complete").checked || r.low.stop));
  const n = items.length;
  el("count").textContent = n === 1 ? "1 questão" : n+" questões";
  el("chart").textContent = "";
  el("stats").textContent = "";
  el("scale").textContent = "";
  if (!n) return;
  const series = ["Off","Low","High","XHigh"].map(name => {
    const data = items.map(r=>r[name.toLowerCase()]);
    const sum = field => data.reduce((acc,r)=>acc+r[field],0);
    const hits = sum("hit");
    const won = data.filter((r,i)=>r.hit && !items[i].low.hit).length;
    const lost = data.filter((r,i)=>!r.hit && items[i].low.hit).length;
    const visible = median(data.map(r=>r.visible));
    const cells = [sum("exact"), name==="Low"?"—":won, name==="Low"?"—":lost,
      Number.isFinite(visible)?fmt(visible/1000)+" s":"—", fmt(median(data.map(r=>r.speed)),1),
      fmt(sum("tokens")/n,1), data.every(r=>r.thinking!==null)?fmt(sum("thinking")/n,1):"—", fmt(sum("ms")/1000/hits)];
    return {name,hits,time:median(data.map(r=>r.ms))/1000,cells};
  });
  const max = Math.max(1,...series.map(x=>x.time));
  el("scale").textContent = `As barras de acertos vão de 0 a 100%. As de tempo vão de 0 a ${fmt(max)} s. Quanto menor o tempo, melhor.`;
  for (const {name,hits,time,cells} of series) {
    const pct = hits*100/n;
    el("chart").insertAdjacentHTML("beforeend", `<div class="row"><b>${name}</b>
      <div><div class="value"><b>${fmt(pct,1)}%</b><small>${hits}/${n}</small></div>
      <div class="bar" aria-hidden="true"><i style="width:${pct}%"></i></div></div>
      <div><b>${fmt(time)} s</b><div class="bar time" aria-hidden="true"><i style="width:${time*100/max}%"></i></div></div></div>`);
    el("stats").insertAdjacentHTML("beforeend", `<tr><th scope="row">${name}</th>${cells.map(x=>`<td>${x}</td>`).join("")}</tr>`);
  }
}
el("family").addEventListener("change",update);
el("complete").addEventListener("change",update);
update();
</script>
</html>"""
