"""Derived PT-BR tables and paired policy checks for public data only."""
from collections import defaultdict
import json
from math import sqrt
from report import OUT, read, write, groups, old_plan


def fmt(x, k=2):
    return "—" if x is None else f"{x:.{k}f}".replace(".", ",")


def stat(g, field, key="median", scale=1):
    v = g["stats"].get(field)
    return None if not v else v[key] / scale


def pair(a, b):
    """Assess the same 24 prompts, conservatively counting item-level losses."""
    if len(a) != 25 or len(b) != 25:
        raise ValueError("incomplete pair")
    for x, y in zip(a, b, strict=True):
        if any(x[k] != y[k] for k in ("id", "prompt_hash", "limit")):
            raise ValueError("unmatched prompts")
    left, right = groups(a), groups(b)
    diffs, reject = {}, []
    for g in ("short", "long"):
        changes = {}
        for k, floor, ceiling in (("decode", .97, None), ("ttft", None, 1.10), ("total_ms", None, 1.10)):
            before, after = stat(left[g], k), stat(right[g], k)
            if not before or not after:
                reject.append(g + "-missing-" + k)
                continue
            ratio = after / before
            changes[k] = ratio
            if (floor and ratio < floor) or (ceiling and ratio > ceiling):
                reject.append(g + "-" + k)
        diffs[g] = changes
    geomean = sqrt(diffs["short"].get("decode", 0) * diffs["long"].get("decode", 0))
    if geomean < 1.05:
        reject.append("decode-geomean")
    lost = {"visible": [], "score": []}
    for x, y in zip(a[1:], b[1:], strict=True):
        if x["visible_ms"] is not None and y["visible_ms"] is None:
            lost["visible"].append(x["id"])
        if x["score"] is True and y["score"] is not True:
            lost["score"].append(x["id"])
    for key in lost:
        if lost[key]:
            reject.append(key)
    return dict(geomean=geomean, ratios=diffs, lost=lost, reject=reject,
                answer_hash_matches=sum(x["answer_hash"] == y["answer_hash"] for x,y in zip(a[1:],b[1:])),
                equal_visible=sum(x["visible_ms"] is not None and y["visible_ms"] is not None
                                  and x["answer_hash"] == y["answer_hash"] for x,y in zip(a[1:], b[1:])))


def policies(index):
    out = []
    for a,b in (("iq","iq-d7-p4"), ("q4","q4-d7-p4"), ("meta-19-wide","meta-19-wide-d3"),
                ("mx4-baseline","mx4-fused-ssd-dflash2"), ("qwen-wide","qwen-wide-d3"),
                ("mxq-base","mxq-mtp"), ("mxq-base","mxq-dflash"), ("mxq-heads","mxq-grouped"),
                ("mx3-native-fused-ssd","mx3-native-fused-ssd-dflash2"),
                ("mx4-native-fused-ssd","mx4-native-fused-ssd-normalized-dflash2"),
                ("mx4-native-fused-ssd","mx4-native-fused-ssd-dflash2")):
        rounds = {}
        for suffix in ("a", "b"):
            x,y = [p + "-main-" + suffix for p in (a,b)]
            if x in index and y in index:
                rounds[suffix] = pair(index[x],index[y])
        if rounds:
            out.append(dict(base=a, candidate=b, rounds=rounds,
                            passes=len(rounds) == 2 and all(not v["reject"] for v in rounds.values())))
    return out


def scored(g):
    return "—" if not g else f"{g['correct']}/{g['scored']}"


def cycle(g):
    if not g:
        return ["—"]*7
    return [fmt(stat(g, "prefill"),1),fmt(stat(g, "decode")),fmt(stat(g, "decode", "mad")),
            *[fmt(stat(g, k, scale=1000)) for k in ("ttft", "visible_ms", "total_ms")],
            f"{g['visible']}/{g['n']}"]


def generate():
    runs = json.loads((OUT / "resumo.json").read_text())
    lines = ["# Medições por execução", "",
             "Cada linha representa uma carga. A ordem é a do relógio local. Médias não foram usadas para combinar rodadas. As taxas estão em tokens/s e os tempos em segundos. PP é o processamento da entrada. A dispersão da geração é o desvio absoluto mediano. A mediana de texto visível só usa pedidos que mostraram conteúdo. Um traço significa que não há valor disponível. O aquecimento ficou fora dos cálculos.", "",
             "Consulte [os números completos](resumo.json) para limites, tokens, contadores de propostas, parâmetros e dispersão das demais métricas. As tentativas interrompidas constam na tabela de memória. Os contadores do oMLX podem vir só do log.", ""]
    index = defaultdict(list)
    for row in read(OUT / "resultados.jsonl"):
        index[row["run"]].append(row)
    old = defaultdict(list)
    history = OUT / "historico.jsonl"
    for row in read(history) if history.is_file() else []:
        old[row["run"]].append(row)
    runs = dict(sorted(runs.items(),key=lambda p:p[1]["before"]["time"]))
    for key, meta in runs.items():
        if meta["status"] != "ok" or meta["plan"] == "trace":
            continue
        if meta["plan"] == "historical":
            rows = old_plan(old[key])
        else:
            rows = index[key]
        if groups(rows) != meta["groups"]:
            raise ValueError("out of sync " + key)
    checks = policies(index)
    write(OUT / "criterios.json", checks)

    def row(*cells):
        lines.append("| " + " | ".join(map(str, cells)) + " |")

    def title(name, columns):
        lines.extend(["## " + name, ""])
        row(*columns)
        row("---", *(["---:"] * (len(columns) - 1)))

    title("Totais da série principal", ["Execução","Tokens","Duração somada","Texto","Questões","Listas","Propostas aceitas","Aceitação"])
    for name,v in runs.items():
        if "groups" not in v or v["plan"] != "main":
            continue
        g = v["groups"]
        total = g["all"]
        vals = total["sums"]
        ratio = vals.get("acceptance")
        accepted = f"{vals['draft_n_accepted']}/{vals['draft_n']}" if vals.get("draft_n") else "—"
        row(name, vals["tokens"], fmt(vals["total_ms"]/1000,1), f"{total['visible']}/{total['n']}",
            scored(g["quality"]), scored(g["produtos"]), accepted,
            "—" if ratio is None else fmt(100*ratio,1)+"%")
    lines.append("")
    cols = ["Execução","PP","Geração","MAD","1º trecho","1º texto","Total","Visíveis"]
    for subset, title_label, group in [("main","Curtas de 128","short"), ("main","Longas de 128","long"),
                                      ("visible","Longas de 512","long"), ("visible-short","Curtas de 512","short"),
                                      ("quality","Questões isoladas","quality"),
                                      ("probe","Triagem de três pedidos","all")]:
        relevant = [(key, v["groups"]) for key,v in runs.items() if v["plan"] == subset and "groups" in v]
        if relevant:
            title(title_label, cols + ["Acertos" if subset == "quality" else "Aceitação"])
            for key,g in relevant:
                target = g[group]
                frac = target["sums"].get("acceptance")
                row(key,*cycle(target),scored(target) if subset=="quality" else
                    ("—" if frac is None else fmt(100*frac,1)+"%"))
            lines.append("")
    if old:
        title("Bateria histórica de 23 casos", ["Execução","Curtas","Longas","1º texto curto","1º texto longo","Questões","Listas de 60","Duração somada"])
        for name in old:
            g = runs[name]["groups"]
            row(name,fmt(stat(g["short"],"decode")),fmt(stat(g["long"],"decode")),
                fmt(stat(g["short"],"ttft",scale=1000)),fmt(stat(g["long"],"ttft",scale=1000)),
                scored(g["quality"]),scored(g["list60"]),fmt(g["all"]["sums"]["total_ms"]/1000,1))
        lines.append("")
    title("Controle pareado",["Par","Ordem","Ganho geométrico","Hashes iguais de 24","Com texto igual","Perda de texto","Perda de acerto","Critérios reprovados"])
    for pair_data in checks:
        for suffix,r in pair_data["rounds"].items():
            row(pair_data["base"]+" → "+pair_data["candidate"], suffix.upper(),
                fmt(100*(r["geomean"]-1))+"%", r["answer_hash_matches"], r["equal_visible"],
                ", ".join(r["lost"]["visible"]) or "—",", ".join(r["lost"]["score"]) or "—",
                ", ".join(r["reject"]) or "nenhum")
    lines.extend(["","Critérios por rodada do [protocolo](../../../../scripts/muse-rtx5070/mac/PROMPT-MAC-MINI.md). Exigi pelo menos 5% no ganho geométrico de geração das curtas e longas, no máximo 3% de queda em cada grupo e 10% de aumento no tempo até o primeiro trecho e na duração. Para evitar que um acerto novo esconda uma perda, comparei acertos e visibilidade pedido a pedido. A aprovação exige duas ordens completas. Nenhuma configuração foi promovida.", "",
                  "A taxa de geração dos motores usa o intervalo após o primeiro token quando o motor o fornece. No MLX-LM mede-se da emissão do primeiro ao último token. O tempo de ponta a ponta do cliente inclui a chamada local. A ausência de um texto impede comparar seu tempo até uma resposta útil.", ""])
    title("Memória e estabilidade",["Execução","Estado","Partida","RSS GiB","AGX GiB","MLX GiB","GPU %","Pressão máx.","Δ swap MiB","Páginas para swap"])
    for name,v in runs.items():
        m = v.get("memory")
        if not m:
            continue
        alloc = v.get("allocations",{}).get("peak_mlx_bytes")
        gpu = m["during"]["gpu_pct"]
        agx = m["system"]["gpu_used_bytes"]
        row(name,v["status"],fmt(v.get("ready_s")),fmt(m["peak_rss_kib"]/2**20),
            fmt(agx["hi"]/2**30 if agx else None),fmt(alloc["hi"]/2**30 if alloc else None),
            fmt(gpu["median"],1) if gpu else "—",max(m["pressure_counts"]),
            fmt(m["swap_delta_mib"],1),m["swapout_pages"])
    lines.extend(["","AGX é o máximo observado de memória em uso no acelerador do sistema. MLX é o pico do alocador relatado em uma requisição. RSS é o pico amostrado do processo monitorado. As três medições têm escopos distintos e se sobrepõem. A partida termina em HTTP 200 de saúde. O oMLX carrega os pesos no primeiro pedido. As tentativas sem servidor estão em [processos.json](processos.json).",""])
    (OUT / "tabelas.md").write_text("\n".join(lines))


if __name__ == "__main__":
    generate()
