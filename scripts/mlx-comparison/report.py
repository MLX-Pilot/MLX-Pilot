"""Validate complete matched rounds before summarizing MLX Thinking results."""
import argparse
import json
from math import ceil, isfinite
from pathlib import Path
from statistics import median

from run import CAP, SAMPLING, SEEDS, digest, plan, schema

NAMES = {
    "code-1": "Python",
    "reasoning-2": "Raciocínio",
    "conversation-2": "Conversa",
    "json-order": "JSON",
    "documents-2": "Documento",
}


def read_run(path, tasks, direct=False):
    header, *rows = map(json.loads, path.read_text(encoding="utf-8").splitlines())
    if (header["schema"] != schema(direct) or
            header["tasks_sha256"] != digest(json.dumps(tasks, ensure_ascii=False)) or
            header["sampling"] != SAMPLING or header["seeds"] != list(SEEDS) or
            header["cap"] != CAP or header["template"]["enable_thinking"] is not (not direct) or
            header["template"].get("reasoning_effort") not in (None, "off" if direct else "xhigh")):
        raise ValueError(f"{path}: different protocol")
    expected = [(s, t["id"]) for s in SEEDS for t in tasks]
    if [(r["seed"], r["id"]) for r in rows] != expected:
        raise ValueError(f"{path}: incomplete, reordered or duplicate measurements")
    for r in rows:
        if (type(r["correct"]) is not bool or r["finish"] not in {"length", "stop"} or
                r["correct"] and (r["finish"] != "stop" or r["visible_s"] is None) or
                direct and r["before_answer_tokens"] != 0 or
                r["output_tokens"] != r["answer_tokens"] + r["before_answer_tokens"] or
                not 0 <= r["output_tokens"] <= CAP or
                not 0 < r["first_s"] <= r["total_s"] or
                r["visible_s"] is not None and not r["first_s"] <= r["visible_s"] <= r["total_s"] or
                not all(isfinite(x) and x >= 0 for x in (
                    r["total_s"], r["end_to_end_tps"], r["peak_mlx_bytes"], r["decode_tps"] or 0
                ))):
            raise ValueError(f"{path}: invalid measurement")
    return header, rows


def summary(rows):
    def p50(field):
        values = [r[field] for r in rows if r[field] is not None]
        return median(values) if values else None

    times = sorted(r["total_s"] for r in rows)
    return [
        f'{sum(r["correct"] for r in rows)}/{len(rows)}',
        p50("decode_tps"), p50("end_to_end_tps"), p50("first_s"), p50("visible_s"),
        median(times), times[ceil(0.95 * len(times)) - 1],
        p50("output_tokens"), max(r["peak_mlx_bytes"] for r in rows) / 2**30,
        sum(r["finish"] == "length" for r in rows),
    ]


def display(value):
    if value is None:
        return "—"
    return f"{value:.2f}".replace(".", ",") if isinstance(value, float) else str(value)


def report(paths, direct):
    tasks = plan(direct)
    runs = [read_run(path, tasks, direct) for path in paths]
    for key in ("device", "packages", "os", "python"):
        if any(h[key] != runs[0][0][key] for h, _ in runs):
            raise ValueError(f"Different {key}")
    if len({h["label"] for h, _ in runs}) != len(runs):
        raise ValueError("Duplicate labels")
    print("| Modelo | Teste | Acertos | Geração | Ponta a ponta | 1º token | Visível | Total | p95 total | Tokens | Pico MLX | Cortes |")
    print("|---|---|" + "---:|" * 10)
    for key in (["code-1"] if direct else [None, *NAMES]):
        for header, rows in runs:
            label = header["label"].replace("|", " ").replace("\n", " ")
            subset = rows if key is None else [r for r in rows if r["id"] == key]
            fields = [label, NAMES.get(key, "**Geral**"), *summary(subset)]
            print("| " + " | ".join(map(display, fields)) + " |")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+", type=Path)
    parser.add_argument("--direct-code", action="store_true")
    args = parser.parse_args()
    report(args.paths, args.direct_code)
