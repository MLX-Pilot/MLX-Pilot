"""Compare M4 controls on the exact intersection of the two Qwen4 batteries."""
import argparse
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from report import OLD, OUT as REPLAY, PREVIOUS, PUBLIC, read

OUT = PREVIOUS / "2026-12-20-qwen4"
PROFILES = {
    "qwen-wide-d3": ("qwen2-mtp", "qwen-llama", "qwen"),
    "mxq-base": ("omlx-base", "qwen-omlx", "Qwen4-35B-A3B-3bit-text"),
    "omlx": ("omlx-base", "qwen-omlx", "Qwen4-35B-A3B-3bit-text"),
}
METRICS = ("decode", "prefill", "visible_ms", "total_ms", "e2e")
GROUPS = ("repeat", "short", "long")


def digest(text):
    return sha256(text.encode("utf-8")).hexdigest()


def metadata():
    old = json.loads((PREVIOUS / "manifest.json").read_text())
    new = json.loads((OUT / "manifest.json").read_text())
    if (old["llama_cpp"] != new["llama_cpp"]["b13519"] or old["omlx"] != new["omlx"]
            or sha256((PREVIOUS / "plan.json").read_bytes()).hexdigest() != old["plan_sha256"]):
        raise ValueError("control runtime or historical plan changed")
    files = {}
    for name in ("ggml-org/Qwen4-35B-A3B-GGUF", "mlx-community/Qwen4-35B-A3B-3bit-text"):
        model = old["models"][name]
        for key in ("revision", "files"):
            if model[key] != new["models"][name][key]:
                raise ValueError("control checkpoint changed")
        files[name] = len(model["files"])
    return dict(baseline_commit=new["baseline_commit"], matching_manifest_files=files,
                llama_cpp=old["llama_cpp"]["tag"], omlx=old["omlx"]["omlx"])


def q53_plan():
    prompts = json.loads((OUT / "prompts.json").read_text())
    if prompts != json.loads((HERE / "prompts.json").read_text()):
        raise ValueError("different published prompts and runner inputs")
    plan = {f"{p['category']}-{p['key']}": (digest(p["prompt"]), p["max_tokens"]) for p in prompts}
    if len(prompts) != 53 or len(plan) != 53:
        raise ValueError("expected 53 distinct IDs")
    return plan


def key(r):
    return r["prompt_hash"], r["limit"]


def history(name, plan):
    rows = read(PREVIOUS / "runs" / (name + ".jsonl"))
    original = json.loads((PREVIOUS / "plan.json").read_text())
    size = {"qwen2-mtp": 20, "omlx-base": 23}[name]
    common = {}
    for r, p in zip(rows, original[:size], strict=True):
        message = json.dumps([dict(role="user", content=p["prompt"])], ensure_ascii=False, separators=(",", ":"))
        pair = digest(p["prompt"]), p["max_tokens"]
        case = p["id"]
        if (set(r) != OLD or r["id"] != case or r["run"] != name or r["group"] != p["group"]
                or r["messages_sha256"] != digest(message) or r["prompt_sha256"] != p["prompt_sha256"]
                or pair != (r["prompt_sha256"], r["max_tokens"])):
            raise ValueError("historical request mismatch")
        if pair not in plan.values() or p["group"] == "warmup":
            continue
        # The repeat cases have identical user text. Pair by ordinal, never by hash alone.
        if (plan.get(case) != pair or p["group"] not in GROUPS or r["ok"] is not None
                or r["cached"] != 0 or r["tokens"] != r["max_tokens"]):
            raise ValueError("changed historical intersection")
        common[case] = dict(decode=r["decode_tps"], prefill=r["prefill_tps"], e2e=r["e2e_tps"],
                            visible_ms=r["ttft_s"] * 1000, total_ms=r["total_s"] * 1000,
                            answer_hash=r["answer_sha256"], prompt_tokens=r["prompt_tokens"],
                            tokens=r["tokens"], cache_n=r["cached"], limit=r["max_tokens"])
    groups = {g: [i for i in common if i.startswith(g + "-")] for g in GROUPS}
    quality = [r["ok"] for r in rows if r["group"] == "quality"]
    if [len(ids) for ids in groups.values()] != [3, 5, 3] or len(quality) != 8:
        raise ValueError("unexpected historical coverage")
    return common, dict(requests=size, quality_n=len(quality), quality_correct=sum(quality),
                        groups={g: dict(ids=ids, **summary([common[i] for i in ids])) for g, ids in groups.items()})


def replay_coverage(plan):
    rows = read(REPLAY / "resultados.jsonl")
    by_plan = defaultdict(set)
    for row in rows:
        if row["model"] not in {"muse", "Muse-Glimmer-1.5-30B"}:
            raise ValueError("revisit historical scope for new model")
        ids = by_plan[row["plan"]]
        if key(row) in plan.values():
            if plan.get(row["id"]) != key(row):
                raise ValueError("ambiguous replay case")
            ids.add(row["id"])
    return dict(rows=len(rows), qwen_rows=0, common_ids={k: sorted(v) for k, v in by_plan.items()})


def summary(rows):
    values = {k: [r[k] for r in rows if r[k] is not None] for k in METRICS}
    cached = [r["cache_n"] for r in rows if r["cache_n"] is not None]
    return dict(n=len(rows), at_limit=sum(r["tokens"] == r["limit"] for r in rows),
                cache_zero=cached.count(0), cache_unknown=len(rows) - len(cached),
                cache_tokens=sum(cached) if cached else None,
                median={k: round(median(v), 6) if v else None for k, v in values.items()},
                observations={k: len(v) for k, v in values.items() if len(v) != len(rows)})


def compare(old, new):
    out = summary(new)
    out["visible_hash_equal"] = sum(a["answer_hash"] == b["answer_hash"] and b["visible_ms"] is not None
                                    for a, b in zip(old, new, strict=True))
    out["prompt_tokens_equal"] = sum(a["prompt_tokens"] == b["prompt_tokens"] for a, b in zip(old, new))
    # Missing counters are unknown. Only compare complete groups with matching budgets and zero reported reuse.
    out["delta_pct"] = {}
    if out["at_limit"] == out["cache_zero"] == len(new):
        for k in METRICS:
            if any(r[k] is None for r in old + new):
                continue
            ref = median(r[k] for r in old)
            if ref > 0:
                out["delta_pct"][k] = round(100 * (median(r[k] for r in new) / ref - 1), 4)
    return out


def build(rows):
    plan = q53_plan()
    controls = {name: history(name, plan) for name in {p[0] for p in PROFILES.values()}}
    result = dict(metadata=metadata(), replay_19=replay_coverage(plan),
                  history={k: v[1] for k, v in controls.items()}, comparisons={}, excluded=[])
    runs = defaultdict(list)
    for r in rows:
        if set(r) != PUBLIC | {"run", "plan"} or not re.fullmatch(r"[a-z0-9-]{1,128}", r["run"]):
            raise ValueError("expected public rows")
        if r["plan"] != "q53":
            raise ValueError("expected only q53 runs")
        runs[r["run"]].append(r)
    for name, series in sorted(runs.items()):
        for row, (case, expected) in zip(series, plan.items(), strict=True):
            if (row["id"] != case or key(row) != expected or not 0 < row["tokens"] <= row["limit"]
                    or (row["score"] is not None) != case.startswith(("quality-", "routine-"))):
                raise ValueError("invalid q53 series")
        profile, marker, suffix = name.partition("-q53")
        if not marker or (suffix and not suffix.startswith("-")) or profile not in PROFILES:
            result["excluded"].append(name)
            continue
        control, effort, model = PROFILES[profile]
        if any(r["effort"] != effort or r["model"] != model for r in series):
            raise ValueError("control profile mismatch")
        old, info = controls[control]
        new = {r["id"]: r for r in series}
        groups = {}
        for g, data in info["groups"].items():
            ids = data["ids"]
            groups[g] = compare([old[i] for i in ids], [new[i] for i in ids])
        result["comparisons"][name] = dict(control=control, groups=groups)
    if not result["comparisons"]:
        raise ValueError("no matching q53 control")
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("results", type=Path, nargs="?", default=OUT / "resultados.jsonl")
    print(json.dumps(build(read(cli.parse_args().results)), indent=2, sort_keys=True, allow_nan=False))
