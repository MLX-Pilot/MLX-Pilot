"""Read-only M4 q53 campaign planning and paired selection. Never starts a model."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re
from statistics import median
import subprocess

import high
import results
from report import digest

HERE = Path(__file__).resolve().parent
ARCHIVE = results.OUT
REFERENCE = json.loads((ARCHIVE / "manifest.json").read_text())
# Within an ABBA block only the named intervention can vary.
ARMS = {
    "hc3": ("mxq-chunks-hc3", "mxq-auto-hc3"),
    "hc3-high": ("mxq-chunks-hc3-high", "mxq-auto-hc3-high"),
    "hc3-effort": ("mxq-chunks-hc3", "mxq-chunks-hc3-high"),
    "bit4": ("mxq-bit4-experts", "mxq-auto-bit4"),
    "strata": ("strata-gsq-c64-keep10", "strata-gsq-guarded-keep10"),
}
# Independent controls, never additional observations in a two-arm comparison.
CONTROLS = ("mxq-base", "qwen-wide-d3",
            "strata-gsq-mtp-c64-keep10", "strata-xxs-c64-keep10")


def require(valid, message):
    if not valid:
        raise ValueError(message)


def protocol():
    import control
    path = HERE.parent / "PROMPT-QWEN4-MAC-M4.md"
    checksum = digest(path)
    require(checksum == REFERENCE["protocol_sha256"], "protocol digest")
    prompts, key = re.findall(r"^```json\n(.*?)^```", path.read_text(), re.S | re.M)
    for name, block in (("prompts.json", prompts), ("gabarito.json", key)):
        require((HERE / name).read_bytes() == block.encode(), "runner protocol mismatch")
    graded = json.loads(key)
    require(len(graded) == 36 and list(control.q53_plan())[14:50] ==
            [f"{s['category']}-{s['key']}" for s in graded], "answer key order")
    return checksum


def campaign(kind, tag):
    require(re.fullmatch("[a-z0-9]{1,24}", tag), "invalid campaign tag")
    runs = []
    for i, arm in enumerate("ABBA"):
        profile = ARMS[kind][arm == "B"]
        spec = f"{profile}:q53:{tag}{i + 1}"
        runs.append(dict(arm=arm, profile=profile, spec=spec, run=spec.replace(":", "-")))
    return dict(protocol_sha256=protocol(), kind=kind, runs=runs, separate_controls=list(CONTROLS),
                intervention="reasoning" if kind == "hc3-effort" else "memory",
                requests_per_process=53, measured=52, repeats=3, new=49, scored=36)


def profile_kind(kind, arm):
    if kind == "hc3-effort":
        return "hc3-high" if arm == "B" else "hc3"
    return kind


def validate(rows, kind, arm="A"):
    import control
    profile = profile_kind(kind, arm)
    # The rendered high prompt lacks one closing token. Bind its length to
    # the measured per-ID baseline, never a tolerance on arbitrary prompts.
    archive, name = {
        "hc3": (high.OUT, "mxq-chunks-hc3-q53-a2"),
        "hc3-high": (high.OUT, "mxq-chunks-hc3-high-q53-a"),
        "strata": (ARCHIVE, "strata-gsq-c64-q53-a"),
        "bit4": (ARCHIVE, "mxq-bit4-experts-q53-a"),
    }[profile]
    reference = [r for r in results.read(archive / "resultados.jsonl") if r["run"] == name]
    for row, base, (case, pair) in zip(rows, reference, control.q53_plan().items(), strict=True):
        require(set(row) == results.PUBLIC | {"run", "plan"} and row["plan"] == "q53"
                and case == row["id"] and pair == control.key(row)
                and row["model"] == base["model"] and row["effort"] == base["effort"]
                and row["prompt_tokens"] == base["prompt_tokens"], "different q53 suite or model")
        require(type(row["prompt_tokens"]) is int and 0 < row["prompt_tokens"] <= 4096 - row["limit"]
                and type(row["cache_n"]) is int and 0 <= row["cache_n"] <= row["prompt_tokens"]
                and (row["cache_n"] == 0 or kind == "strata" and case.startswith("repeat-")),
                "context or cache mismatch")


def counts(attempts):
    # A directory or a deferral is evidence of a run attempt, not of a
    # successful server start. Keep the full scheduled denominator.
    return dict(attempts=len(attempts), recorded=sum(a["status"] != "missing" for a in attempts),
                statuses=dict(Counter(a["status"] for a in attempts)),
                completed=sum(a["status"] == "ok" for a in attempts),
                planned_including_warmup=53 * len(attempts), planned_measured=52 * len(attempts),
                measured=52 * sum(a["status"] == "ok" for a in attempts))


def memory(item):
    m = item["memory"]
    pressures = {int(k): n for k, n in m["pressure_counts"].items()}
    require(set(pressures) <= {1, 2, 4} and all(type(n) is int and n > 0 for n in pressures.values())
            and sum(pressures.values()) == m["samples"] == m["system"]["gpu_used_bytes"]["n"] > 0,
            "memory samples")
    stats = dict(ready_s=item["ready_s"], rss_kib=m["peak_rss_kib"],
                 agx_bytes=m["system"]["gpu_used_bytes"]["hi"],
                 swapout_bytes=m["page_size"] * m["swapout_pages"], swap_start_mib=item["swap_start_mib"],
                 swap_end_mib=item["swap_end_mib"], swapin_bytes=m["page_size"] * m["swapin_pages"],
                 swap_peak_mib=item["swap_peak_above_start_mib"], pressure=max(pressures),
                 warning_fraction=pressures.get(2, 0) / m["samples"])
    require(all(type(v) in (float, int) and math.isfinite(v) and v >= 0 for v in stats.values())
            and min(stats[k] for k in ("ready_s", "rss_kib", "agx_bytes")) > 0
            and m["page_size"] > 0, "memory telemetry")
    return stats


def metrics(rows, visible, verdicts, valid_json=None):
    # Independent cache strata. The warmup is timed but never enters the 52.
    useful = [n if r["visible_ms"] is not None else 0 for r, n in zip(rows, visible, strict=True)]
    measured = rows[1:]
    def subset(indices):
        sample = [rows[i] for i in indices]
        def midpoint(key):
            values = [r[key] for r in sample if r[key] is not None]
            return median(values) if values else None
        duration = sum(r["total_ms"] for r in sample)
        tokens = sum(useful[i] for i in indices)
        return dict(n=len(sample), visible=sum(r["visible_ms"] is not None for r in sample),
                    final_tokens=tokens, final_tps=1000 * tokens / duration, wall_ms=duration,
                    **{k: midpoint(k) for k in ("ttft", "visible_ms", "total_ms", "decode", "prefill")})
    strict = sum(r["score"] is True for r in measured)
    return dict(cold=subset([0]), repeat=subset(range(1, 4)), new=subset(range(4, 53)),
                short=subset(range(4, 14, 2)), long=subset(range(5, 14, 2)),
                strict=strict, content=strict + sum(verdicts[results.review_key(r)]["content"]
                                                    for r in measured if r["score"] is False),
                json_valid=valid_json, empty=sum(r["visible_ms"] is None for r in measured),
                truncated=sum(r["finish"] == "length" for r in measured),
                cache_tokens=sum(r["cache_n"] for r in measured),
                total_ms=sum(r["total_ms"] for r in measured))


def history():
    """Validate the archived HC3 evidence without manufacturing an auto arm."""
    path = high.OUT
    runs = json.loads((path / "execucoes.json").read_text())
    engines = json.loads((path / "motores.json").read_text())
    rows = results.read(path / "resultados.jsonl")
    judgments = json.loads((path / "revisao.json").read_text())
    high.analyze(rows, judgments, engines)
    reviews = results.reviewed(rows, judgments)
    require(set(engines) == {k for k, v in runs.items() if v["status"] == "ok"}, "history coverage")
    report = dict(protocol_sha256=protocol(), decision="retain", verified=False,
                  missing=["auto-arm", "paired-fingerprint", "raw-json-validity"],
                  all_plans=counts(list(runs.values())), q53=counts([a for a in runs.values()
                                                                   if a["plan"] == "q53"]), runs={})
    for label, item in runs.items():
        row = dict(plan=item["plan"], status=item["status"], memory=memory(item),
                   watch_exit=item["watch_exit"], critical_sigterm=item["critical_sigterm"])
        if item["status"] == "ok" and item["plan"] == "q53":
            trial = [r for r in rows if r["run"] == label]
            validate(trial, "hc3-high" if item["profile"].endswith("high") else "hc3")
            row.update(metrics(trial, [r["answer_reencoded"] for r in engines[label]["requests"]], reviews))
        report["runs"][label] = row
    return report


def decide(trials):
    """Only compare within an independently audited AB, BA block."""
    arms = {arm: counts([t for t in trials if t["arm"] == arm]) for arm in "AB"}
    out = dict(arms=arms, decision="retain", verified=False, blockers=[])
    if [t["arm"] for t in trials] != list("ABBA") or any(t["status"] != "ok" for t in trials):
        out["blockers"].append("incomplete-ABBA")
        return out
    if any(t["signature"] != trials[0]["signature"] for t in trials):
        out["blockers"].append("different-context-or-cache")
        return out
    for i, trial in enumerate(trials):
        memory = trial["metrics"]["memory"]
        if memory.get("longest_warning") is None or memory.get("swap_peak_mib") is None:
            out["blockers"].append("incomplete-guard")
            return out
        if memory["pressure"] == 4 or memory["longest_warning"] >= 3 or memory["swap_peak_mib"] >= 512:
            out["blockers"].append(f"degraded-run-{i + 1}")
    results_by_arm = {k: [t["metrics"] for t in trials if t["arm"] == k] for k in "AB"}
    out.update(verified=True, comparisons=[])
    for base, candidate in ((trials[0], trials[1]), (trials[3], trials[2])):
        a, b = base["metrics"], candidate["metrics"]
        flags, ratios = [], {}
        for key in ("content", "strict", "json_valid", "visible", "stopped"):
            if base["passed"][key] - candidate["passed"][key]:
                flags.append(key)
        for k in ("rss_kib", "agx_bytes", "pressure", "warning_fraction", "swapout_bytes", "swap_peak_mib"):
            if b["memory"][k] > a["memory"][k]:
                flags.append(k)
        for subset in ("cold", "repeat", "short", "long", "new", "memory", ""):
            x, y = (a[subset], b[subset]) if subset else (a, b)
            keys = {"memory": ("ready_s",), "": ("total_ms",)}.get(
                subset, ("ttft", "visible_ms", "total_ms", "decode", "prefill", "wall_ms", "final_tps"))
            for key in keys:
                name = f"{subset}.{key}" if subset else key
                if any(type(v) not in (int, float) or not math.isfinite(v) or v <= 0 for v in (x[key], y[key])):
                    flags.append(name + "-missing")
                    out["verified"] = False
                    continue
                ratio = y[key] / x[key]
                ratios[name] = round(ratio, 5)
                if (ratio < 0.97 if key in ("decode", "prefill", "final_tps") else ratio > 1.10):
                    flags.append(name)
        out["comparisons"].append(dict(ratios=ratios, blockers=flags,
                                       changed_hashes=sum(x != y for x, y in
                                                          zip(base["answers"], candidate["answers"], strict=True))))
        out["blockers"].extend(flags)
    # Separate descriptive winners from promotion. Ties keep the incumbent.
    def winner(*keys):
        def rank(arm):
            return tuple(sum(fn(m) for m in results_by_arm[arm]) for fn in keys)
        return min("AB", key=rank)
    def latency(metrics):
        return metrics["new"]["wall_ms"]
    out["winners"] = dict(content=winner(lambda m: -m["content"], latency, lambda m: m["memory"]["rss_kib"]),
                          strict=winner(lambda m: -m["strict"]), speed=winner(latency))
    if not out["verified"]:
        out.pop("winners")
    if out["verified"] and not out["blockers"] and out["winners"]["content"] == "B":
        out["decision"] = "eligible-for-review"
    return out


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="action", required=True)
    sub.add_parser("history")
    sub.add_parser("strata-tokenizer").add_argument("lab", type=Path)
    for action in ("plan", "preflight", "stamp", "evaluate"):
        p = sub.add_parser(action)
        p.add_argument("kind", choices=("strata",) if action == "preflight" else ARMS)
        p.add_argument("tag")
        if action != "plan":
            p.add_argument("lab", type=Path)
        if action == "evaluate":
            p.add_argument("stamp", type=Path)
            p.add_argument("--review", type=Path)
    args = cli.parse_args()
    if args.action == "history":
        return history()
    if args.action == "plan":
        return campaign(args.kind, args.tag)
    import paired_lab
    if args.action == "strata-tokenizer":
        checksum = protocol()
        tokenizer = paired_lab.retokenizer(args.lab, "strata")
        return dict(protocol_sha256=checksum, checked_prompts=53, vocabulary=tokenizer.get_vocab_size(),
                    template_overhead_tokens=23)
    plan = campaign(args.kind, args.tag)
    if args.action == "preflight":
        return paired_lab.preflight(args.lab, plan)
    if args.action == "stamp":
        return paired_lab.stamp(args.lab, plan)
    return paired_lab.evaluate(args.lab, plan, json.loads(args.stamp.read_text()), args.review)


if __name__ == "__main__":
    try:
        data = main()
        print(json.dumps(data, indent=2, allow_nan=False))
        if data.get("action") == "defer":
            raise SystemExit(75)
        if data.get("blockers"):
            raise SystemExit(1)
    except (ValueError, TypeError, OSError, KeyError, IndexError, ImportError, subprocess.SubprocessError) as exc:
        # Never echo raw model data, command lines or private paths.
        raise SystemExit("Incomplete or inconsistent campaign evidence (" + type(exc).__name__ + ")")
