"""Join Windows/M4 measurements on exact suite IDs, prompt bytes and output budgets.

Run with Python 3.11+ from any directory. Only public, local artifacts are read.
"""
import json
from statistics import median

from protocol import prompt
from report import HERE, OUT, PREVIOUS, read, write

WIN = PREVIOUS.parent / "muse-rtx5070-2026-12-19"
RTX = ("qwen-main", "qwen-low", "xxs-main")
M4 = ("iq", "iq-d7-p4", "mx3-native-fused-ssd-dflash2", "mx4-native-fused-ssd-dflash2")
HISTORY = ("qwen2-base", "qwen2-mtp", "qwen2-draft", "mlx-a1", "mlx-b1",
           "mlx-b2", "mlx-a2", "omlx-base", "omlx-draft")
# Content notes transcribed from docs/muse-glimmer-vs-qwen4-rtx5070.md.
# Keep these separate from the strict Rust scores. No content is inferred from hashes.
MANUAL = {
    "qwen-main": dict(rust="extra", consulta="extra", reserva="extra", caixas="extra",
                      ordem="contradiction", registros="wrong", recuperacao="wrong"),
    "qwen-low": dict(python="invisible", consulta="extra", reserva="extra",
                     ordem="extra", registros="extra"),
}


def series(path, name):
    data = read(path / "runs" / (name + ".jsonl"))
    if any(r["run"] != name for r in data):
        raise ValueError(name)
    return data


def case_key(row):
    return row["id"], row["prompt_sha256"], row["max_tokens"]


def from_mac(row):
    def seconds(k):
        return row[k] / 1000 if row[k] is not None else None

    return dict(id=row["id"], max_tokens=row["limit"], prompt_sha256=row["prompt_hash"],
                finish=row["finish"], answer_sha256=row["answer_hash"], ok=row["score"],
                tokens=row["tokens"], decode_tps=row["decode"], prefill_tps=row["prefill"],
                ttft_s=seconds("ttft"), visible_s=seconds("visible_ms"), total_s=seconds("total_ms"))


def summarize(rows, history=False):
    def mid(key):
        values = [r[key] for r in rows if r[key] is not None]
        return round(median(values), 6) if values else None

    first = "ttft_s" if history else "visible_s"
    result = dict(n=len(rows), shown=sum(r[first] is not None for r in rows),
                  stop=sum(r["finish"] == "stop" for r in rows),
                  tokens=sum(r["tokens"] for r in rows), visible_s=mid(first),
                  median_total_s=mid("total_s"), sum_total_s=round(sum(r["total_s"] for r in rows), 6),
                  decode_tps=mid("decode_tps"), prefill_tps=mid("prefill_tps"))
    if not history:
        result.update(ttft_s=mid("ttft_s"), scores={r["id"]: r["ok"] for r in rows if r["ok"] is not None})
    return result


def compare(name, rows, plan, control):
    groups, missing, same = {}, [], []
    for r, case, ref in zip(rows, plan, control, strict=True):
        key, group = case_key(case), case["group"]
        if case_key(r) != key or case_key(ref) != key or r.get("group", group) != group:
            raise ValueError((name, key[0]))
        if group == "warmup":
            continue
        if (r["ok"] is not None) != (group in ("quality", "produtos")):
            raise ValueError((name, r["id"], "score"))
        if r["ok"] is True and (r["finish"] != "stop" or r["visible_s"] is None):
            raise ValueError("correctness requires a complete visible answer")
        if r["visible_s"] is None:
            missing.append(r["id"])
        elif ref["visible_s"] is not None and r["answer_sha256"] == ref["answer_sha256"]:
            same.append(r["id"])
        groups.setdefault(group, []).append(r)
    scored = {r["id"]: r["ok"] for r in groups["quality"]}
    if name in MANUAL and {k for k, ok in scored.items() if not ok} != set(MANUAL[name]):
        raise ValueError("Windows review no longer matches the failed items")
    return dict(groups={k: summarize(v) for k, v in groups.items()},
                correct=sum(scored.values()), valid_lists=sum(r["ok"] for r in groups["produtos"]),
                missing=missing, visible_hash_matches_xxs_main=same,
                total_s=round(sum(r["total_s"] for r in rows[1:]), 6))


def build():
    suite = json.loads((HERE / "suite.json").read_text())["main"]
    plan = json.loads((WIN / "plan.json").read_text())
    if len(plan) != 25 or len({p["id"] for p in plan}) != 25 or plan[0]["group"] != "warmup":
        raise ValueError("expected 25 distinct cases including one warmup")
    for c, p in zip(suite, plan, strict=True):
        if (c["id"], *prompt(c)) != case_key(p):
            raise ValueError("suite differs from Windows")
    weights = json.loads((WIN / "weights.json").read_text())
    manifest = json.loads((OUT / "manifest.json").read_text())["models"][weights["repo"]]
    iq = next(x for x in weights["files"] if x["name"].endswith("UD-IQ2_XXS.gguf"))
    if (weights["rev"] != manifest["revision"] or
            manifest["files"][iq["name"]] != {k: iq[k] for k in ("bytes", "sha256")}):
        raise ValueError("IQ2_XXS mismatch")
    measurements = {k: series(WIN, k) for k in RTX}
    mac = {f"{base}-main-{suffix}": [] for base in M4 for suffix in ("a", "b")}
    for r in read(OUT / "resultados.jsonl"):
        if r["run"] in mac:
            if r["plan"] != "main" or r["effort"] != "low" or r["model"] != "muse":
                raise ValueError(r["run"])
            mac[r["run"]].append(from_mac(r))
    measurements.update(mac)
    aligned = {name: compare(name, rows, plan, measurements["xxs-main"])
               for name, rows in measurements.items()}

    old = json.loads((PREVIOUS / "plan.json").read_text())
    previous_keys = {(p["id"], *prompt(p)) for p in old}
    common = [c for c in plan if case_key(c) in previous_keys]
    common_ids = {c["id"] for c in common}
    if len(common) != 8 or any(c["group"] not in ("short", "long") for c in common):
        raise ValueError("historical intersection changed")
    shared = {}
    history = {k: series(PREVIOUS, k) for k in HISTORY}
    for name, rows in (measurements | history).items():
        selected = [r for r in rows if r["id"] in common_ids]
        if list(map(case_key, selected)) != list(map(case_key, common)):
            raise ValueError((name, "historical overlap"))
        shared[name] = {g: summarize([r for r in selected if r["id"].startswith(g + "-")],
                                     history=name in history) for g in ("short", "long")}
    content = {k: aligned[k]["correct"] + sum(v == "extra" for v in exceptions.values())
               for k, exceptions in MANUAL.items()}
    return dict(iq2=iq, n=24, windows_manual_exceptions=MANUAL, windows_content_correct=content, runs=aligned,
                common_ids=[c["id"] for c in common], shared=shared)


if __name__ == "__main__":
    write(OUT / "respostas.json", build())
