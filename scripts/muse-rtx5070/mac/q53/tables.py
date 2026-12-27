"""Reproduce paired Qwen4 summaries from sanitized records. No GPU or network."""
from collections import defaultdict
import json
from pathlib import Path
from statistics import mean

from results import OUT, read, reviewed, summary, write


def load(stem):
    return json.loads((OUT / (stem + ".json")).read_text())


def rate(group, field):
    return group["stats"][field]["median"]


def metrics(label, g, trial, engine):
    mem = trial["memory"]
    all_rows = g["all"]
    new = g["new"]
    d = all_rows["sums"]
    drafts, accepted, parked = d["draft_n"], d["draft_n_accepted"], None
    if "measured" in engine:
        drafts = engine["measured"]["mtp_offered"]
        accepted = engine["measured"]["mtp_accepted"]
    elif "requests" in engine and "draft" in engine["metadata"]:
        seg = [s for r in engine["requests"][1:] for s in r.get("segments", [])]
        drafts = sum(s["proposed"] for s in seg)
        accepted = sum(s["accepted"] for s in seg)
        parked = sum(s["finish"] == "parked" for s in seg)
    return dict(
        run=label, content=all_rows["content"], strict=all_rows["correct"],
        quality_content=g["quality"]["content"], routine_content=g["routine"]["content"],
        short=rate(g["short"], "decode"), long=rate(g["long"], "decode"),
        prefill_long=rate(g["long"], "prefill"), repeat=rate(g["repeat"], "decode"),
        ttft_short_ms=rate(g["short"], "ttft"), ttft_long_ms=rate(g["long"], "ttft"),
        visible_short_ms=rate(g["short"], "visible_ms"), visible_long_ms=rate(g["long"], "visible_ms"),
        new_ms=rate(new, "total_ms"), new_sum_s=new["sums"]["total_ms"]/1000,
        new_tokens=new["sums"]["tokens"], new_cache=new["sums"]["cache_n"],
        repeat_cache=g["repeat"]["sums"]["cache_n"],
        proposed=drafts, accepted=accepted, acceptance_pct=100*accepted/drafts if drafts else None,
        parked=parked, rss_gib=mem["peak_rss_kib"]/2**20, agx_gib=mem["system"]["gpu_used_bytes"]["hi"]/2**30,
        swap_peak_mib=trial["swap_peak_above_start_mib"], swap_delta_mib=mem["swap_delta_mib"],
        out_mib=mem["swapout_pages"]*mem["page_size"]/2**20,
        pressure=max(map(int, mem["pressure_counts"])), reads_gib=trial["block_read_bytes"]["test"]/2**30)


def paired(data, records, reviews):
    trials = defaultdict(list)
    for label, m in data.items():
        trials[label.rsplit("-q53-", 1)[0]].append(m)
    finalists = {}
    for profile, pair in trials.items():
        if len(pair) < 2:
            continue
        a, b = pair
        first, last = records[a["run"]], records[b["run"]]
        def matches(category):
            return sum(x["answer_hash"] == y["answer_hash"] for x, y in zip(first, last, strict=True)
                       if category(x))
        def score(r):
            return r["score"] or reviews[(r["id"], r["answer_hash"])]["content"]
        def correct(case):
            return [r["id"] for r in case if r["score"] is not None and score(r)]
        fields = ("content", "strict", "short", "long", "new_ms", "new_sum_s",
                  "visible_short_ms", "visible_long_ms", "rss_gib", "agx_gib", "reads_gib")
        finalists[profile] = dict(
            runs=pair, mean={f: round(mean(t[f] for t in pair), 5) for f in fields},
            same_hash_53=matches(lambda r: True), same_hash_36=matches(lambda r: r["score"] is not None),
            same_hash_open=matches(lambda r: r["id"].startswith("open-")),
            content_ids=[correct(first), correct(last)])
    return finalists


def fmt(x):
    if x is None:
        return "—"
    return str(x) if isinstance(x, int) else f"{x:.2f}".replace(".", ",")


def main():
    rows = read(OUT / "resultados.jsonl")
    by_run = defaultdict(list)
    for r in rows:
        by_run[r["run"]].append(r)
    reviews = reviewed(rows, load("revisao"))
    g, trials, engines = load("resumo"), load("execucoes"), load("motores")
    if g != summary(rows, reviews):
        raise ValueError("summary out of date")
    data = {k: metrics(k, g[k], trials[k], engines[k])
            for k in sorted(g, key=lambda k: trials[k]["start"])}
    finalists = paired(data, by_run, reviews)
    write(OUT / "finalistas.json", finalists)
    write(OUT / "metricas.json", data)
    lines = ["# Medições do Qwen4 no Mac mini M4", "",
             "Cada linha representa uma partida independente. A ordem é cronológica. "
             "Os nomes correspondem aos argumentos de [reprodução](reproducao.md) "
             "antes de `-q53-a` ou `-q53-b`. O [relatório](README.md) identifica cada motor e peso.", ""]

    def table(title, note, header, fields, values=data):
        lines.extend(["## " + title, "", note, "", "| Série | " + " | ".join(header.split(";")) + " |",
                      "|---|" + "---:|" * len(fields.split())])
        for k, v in values.items():
            line = " | ".join(fmt(v[f]) for f in fields.split())
            lines.append("| `" + k.replace("-q53-", " · ") + "` | " + line + " |")
        lines.append("")

    table("Finalistas com duas partidas", "Média simples das duas partidas. As velocidades são médias "
          "das medianas de cinco entradas por tamanho. O tempo é a média das medianas dos 49 pedidos "
          "novos. A última coluna conta respostas idênticas, incluindo aquecimento.",
          "Conteúdo /36;Estrito /36;Curta tok/s;Longa tok/s;Tempo ms;Iguais /53",
          "content strict short long new_ms same_hash_53",
          {k: dict(v["mean"], same_hash_53=v["same_hash_53"]) for k, v in finalists.items()})
    table("Conteúdo, formato e velocidade", "Medianas em tokens/s, com três repetições e cinco pares. "
          "Q e R são os acertos por conteúdo em qualidade e rotina. PP mede o processamento de entradas longas.",
          "Q /24;R /12;Conteúdo /36;Estrito /36;Repetição;Curta;Longa;PP",
          "quality_content routine_content content strict repeat short long prefill_long")
    table("Latência", "TTFT e primeiro texto visível em ms para curtas (C) e longas (L). "
          "Mediana do tempo total por pedido novo e soma desses tempos, sem a carga do servidor. "
          "A soma depende também do número de tokens gerados.",
          "TTFT C;Texto C;TTFT L;Texto L;Total mediano ms;Soma s;Tokens",
          "ttft_short_ms visible_short_ms ttft_long_ms visible_long_ms new_ms new_sum_s new_tokens")
    table("Cache e especulação", "Tokens de entrada reutilizados nas repetições e nos 49 pedidos novos. "
          "Propostas e aceites após aquecimento, excluindo os sufixos do Strata. No oMLX foram somados "
          "os segmentos, inclusive os suspensos. Traço indica indisponibilidade ou inaplicabilidade.",
          "Reuso rep.;Reuso novos;Propostas;Aceites;Taxa %;Suspensões",
          "repeat_cache new_cache proposed accepted acceptance_pct parked")
    table("Memória e leituras", "Picos de RSS do processo e AGX do sistema em GiB, com sobreposição. "
          "Pressão máxima amostrada. Excesso máximo de swap acima do início, saldo e volume de páginas "
          "enviadas a swap em MiB. Leituras globais em GiB entre a prontidão e o fim do teste, com aquecimento.",
          "RSS;AGX;Pressão;Pico extra;Saldo;Saída;Leituras",
          "rss_gib agx_gib pressure swap_peak_mib swap_delta_mib out_mib reads_gib")
    lines.extend(["## Tentativas sem pontuação", "",
                  "O orquestrador registrou separadamente as sondas e as falhas. "
                  "As partidas abaixo não produziram resposta completa. Nível 4 encerra a execução.", "",
                  "| Tentativa | Estado | Pico de pressão | Sinal enviado pelo monitor |",
                  "|---|---|---:|---|"])
    for name, t in sorted(trials.items(), key=lambda item: item[1]["start"]):
        if t["status"] == "ok":
            continue
        level = max(map(int, t["memory"]["pressure_counts"])) if t["memory"] else "—"
        signal = "Sim" if t.get("critical_sigterm") else "—"
        lines.append(f'| `{name}` | {t["status"]} | {level} | {signal} |')
    (OUT / "tabelas.md").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
