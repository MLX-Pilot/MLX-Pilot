"""Reconcile natural completions with the original low measurements from run02."""
import argparse
import csv
import hashlib
import itertools
import re
from collections import defaultdict
from pathlib import Path
from statistics import median

import numpy as np

import evaluate
import lab
import levels
import suite


ORDER = ("off", "low", "high", "xhigh")


def reference(run, task):
    if task in ("history", "speed1", "speed2"):
        path = run / ("original-repeat/speed.jsonl" if task == "speed2" else "original/main.jsonl")
        ids = {j[0] for j in levels.inputs(task)}
        rows = [row for row in lab.rows(path) if row["id"] in ids]
        for r, (name, prompt, limit) in zip(rows, levels.inputs(task), strict=True):
            if (name != r["id"] or r["limit"] != limit
                    or r["prompt_hash"] != hashlib.sha256(prompt.encode()).hexdigest()):
                raise ValueError(f"Unexpected low input: {name}")
    else:
        rows = lab.checked(run / ("base" if task in ("diagnostic", "validation", "cued") else "original"), task)
    if any(r["model"] != levels.MODEL or r["effort"] != "qwen-low" for r in rows):
        raise ValueError(f"Unexpected reference model or effort: {task}")
    return rows


def completed(root, level, task):
    paths = sorted(root.glob(f"*-*/??-{level}-{task}.jsonl"), key=lambda p: int(p.parent.name.split("-")[-1]))
    jobs = levels.inputs(task)
    by_id = {}
    for path in paths:
        attempts = lab.rows(path)
        if not jobs:
            raise ValueError(f"Unrequested repeat: {path}")
        levels.validate_jobs(attempts, jobs, level)
        for row in attempts:
            row["context"] = int(path.parent.name.split("-")[-1])
            by_id[row["id"]] = row
        jobs = [job for job, row in zip(jobs, attempts) if row["finish"] == "length"]
    if jobs:
        raise ValueError(f"{level} {task} still needs {len(jobs)} completions")
    rows = list(by_id.values())
    if task not in ("history", "speed1", "speed2"):
        for case, row in zip(lab.jobs(task, low=True)[0], rows, strict=True):
            row.update(family=case["family"], pair=case["pair"], **suite.score(case, row["answer"], row["finish"]))
    return rows


def metrics(rows):
    seconds = sum(r["total_ms"] for r in rows) / 1000
    tokens = sum(r["tokens"] for r in rows)
    thinking = sum(r["usage"]["completion_tokens_details"]["reasoning_tokens"] for r in rows)
    if not 0 <= thinking <= tokens or not seconds > 0:
        raise ValueError("Invalid usage or elapsed time")
    visible = [r["visible_ms"] for r in rows if r["visible_ms"] is not None]
    decode = [r["decode"] for r in rows if r["decode"]]
    result = dict(n=len(rows), seconds=seconds, tokens=tokens, reasoning=thinking,
                  prompt_tokens=sum(r["usage"]["prompt_tokens"] for r in rows),
                  median_ms=median(r["total_ms"] for r in rows),
                  p95_ms=float(np.percentile([r["total_ms"] for r in rows], 95)),
                  visible_n=len(visible), visible_ms=median(visible) if visible else None,
                  decode_tps=median(decode) if decode else None, e2e_tps=tokens/seconds,
                  length=sum(r["finish"] == "length" for r in rows),
                  max_tokens_used=max(r["tokens"] for r in rows))
    if "correct" in rows[0]:
        result.update(evaluate.summary(rows))
        correct = result["correct"]
        result.update(seconds_per_correct=seconds/correct if correct else None,
                      tokens_per_correct=tokens/correct if correct else None)
    return result


def paired(a, b):
    # Both limits have already been validated against their own protocols.
    # Keep the raw limits in the evidence. Match on prompt, case, pair and family.
    def scores(rows):
        return [dict(r, limit=None) for r in rows]
    return evaluate.compare(scores(a), scores(b))


def energy(path):
    readings = defaultdict(dict)
    with path.open(encoding="utf8") as stream:
        for r in csv.DictReader(stream):
            readings[r["level"]][int(r["completed"])] = int(r["millijoules"])
    # Identical suffix for all efforts. The first run began before NVML monitoring.
    wh = {level: (readings[level][240] - readings[level][60]) / 3600000 for level in levels.LEVELS}
    if any(value <= 0 for value in wh.values()):
        raise ValueError("Unexpected GPU energy counter reset")
    return wh


def markdown_only(rows):
    """Diagnostic only. Keep the unmodified answers and official scores."""
    patterns = {"fence": r"```(?:json)?\s*(.*?)\s*```", "bold": r"\*\*(.*?)\*\*", "code": r"`([^`]+)`"}
    counts = dict.fromkeys(patterns, 0)
    for case, row in zip(lab.jobs("final", low=True)[0], rows, strict=True):
        if not row["correct"] or row["strict"]:
            continue
        for name, pattern in patterns.items():
            match = re.fullmatch(pattern, row["answer"].strip(), re.S | re.I)
            if match and suite.score(case, match[1], row["finish"])["strict"]:
                counts[name] += 1
                break
    return counts


def more_thinking(before, after):
    def thinking(r):
        return r["usage"]["completion_tokens_details"]["reasoning_tokens"]

    more = [(a["correct"], b["correct"]) for a, b in zip(before, after, strict=True)
            if thinking(b) > thinking(a)]
    return {"more": len(more), "gained": more.count((False, True)), "lost": more.count((True, False))}


def report(root, run):
    lab.frozen(run)
    data = {}
    results = {}
    for batch, tasks in levels.BATCHES.items():
        for dest in root.glob(f"{batch}-*"):
            if dest.is_dir():
                levels.verify(dest, int(dest.name.split("-")[-1]))
        for task in tasks:
            data[task] = by_level = {key: reference(run, task) if key == "low" else completed(root, key, task)
                                     for key in ORDER}
            results[task] = {k: metrics(rows) for k, rows in by_level.items()}
            if task == "history":
                for k, rows in by_level.items():
                    results[task][k]["scores"] = evaluate.history(rows)
    primary = data["final"]
    results["paired"] = {f"{x}-{y}": paired(primary[x], primary[y]) for x, y in itertools.combinations(ORDER, 2)}
    results["more_thinking"] = {f"{x}-{y}": more_thinking(primary[x], primary[y])
                                for x, y in itertools.combinations(ORDER[1:], 2)}
    results["markdown_only"] = {k: markdown_only(rows) for k, rows in primary.items()}
    results["family"] = {f: {key: metrics([r for r in rows if r["family"] == f]) for key, rows in primary.items()}
                         for f in evaluate.FAMILIES}
    complete = {r["id"] for r in primary["low"] if r["finish"] == "stop"}
    results["low_finished"] = {k: metrics([r for r in rows if r["id"] in complete]) for k, rows in primary.items()}
    results["speed"] = {k: {g: metrics([r for task in levels.BATCHES["speed"] for r in data[task][k]
                                        if r["id"].startswith(g+"-")]) for g in ("short", "long", "code", "novo")}
                        for k in ORDER}
    path = root / "core-4096/energy.csv"
    if path.is_file():
        results["gpu_wh_cases_61_240_first_attempt"] = energy(path)
    return results, primary


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dest", type=Path)
    parser.add_argument("run02", type=Path)
    args = parser.parse_args()
    summary, rows = report(args.dest, args.run02)
    lab.save(args.dest / "comparison.json", summary)
    from level_chart import render
    render(rows, args.dest / "comparacao.html")
