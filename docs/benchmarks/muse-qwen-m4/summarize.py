"""Validate portable JSONL against the Rust plan and summarize, excluding warmup."""
import argparse
import hashlib
import json
import math
from collections import defaultdict
from pathlib import Path
from statistics import median


def check(row, case):
    messages = [{"role": "user", "content": case["prompt"]}]
    encoded = json.dumps(messages, ensure_ascii=False, separators=(",", ":")).encode()
    for key in ("id", "group", "max_tokens", "prompt_sha256"):
        if row[key] != case[key]:
            raise ValueError(f"{key} mismatch for {case['id']}")
    if (hashlib.sha256(encoded).hexdigest() != row["messages_sha256"]
            or not 0 < row["tokens"] <= case["max_tokens"]
            or not 0 < row["ttft_s"] <= row["total_s"] < math.inf
            or not 0 < row["prompt_tokens"] <= 4096 - case["max_tokens"]
            or row["finish"] not in ("stop", "length")
            or not math.isclose(row["tokens"] / row["total_s"], row["e2e_tps"], rel_tol=1e-5)
            or row.get("cached") not in (None, 0)
            or len(bytes.fromhex(row["answer_sha256"])) != 32):
        raise ValueError(f"Invalid measurement for {case['id']}")
    if row["group"] in ("warmup", "repeat", "short", "long") and row["tokens"] != case["max_tokens"]:
        raise ValueError(f"Early stop in throughput test {case['id']}")
    graded = row["group"] in ("quality", "json", "loja", "tools")
    if (graded and type(row["ok"]) is not bool) or (not graded and row["ok"] is not None):
        raise ValueError("Expected grading only for objective questions and product lists")
    drafts, accepted = row.get("drafts"), row.get("accepted")
    if (drafts is None) != (accepted is None) or (drafts is not None and not 0 <= accepted <= drafts):
        raise ValueError("Inconsistent drafting counts")
    for key in ("decode_tps", "prefill_tps", "rss_bytes", "swap_mib"):
        if row[key] is not None and not 0 <= row[key] < math.inf:
            raise ValueError(f"Invalid {key} in {case['id']}")


def summarize(rows):
    stats = {"n": len(rows)}
    for key in ("decode_tps", "e2e_tps", "prefill_tps", "ttft_s", "total_s", "tokens"):
        values = [r[key] for r in rows if r[key] is not None]
        stats[key] = round(median(values), 5) if len(values) == len(rows) else None
    if rows[0]["ok"] is not None:
        stats["passed"] = sum(r["ok"] and r["finish"] == "stop" for r in rows)
    if all(r.get("drafts") is not None for r in rows):
        stats["drafts"] = sum(r["drafts"] for r in rows)
        stats["accepted"] = sum(r["accepted"] for r in rows)
    stats["at_limit"] = sum(r["tokens"] == r["max_tokens"] for r in rows)
    return stats


def report(path, plan):
    rows = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    if not rows or any(r["run"] != path.stem for r in rows):
        raise ValueError(f"Missing or mixed run in {path}")
    groups = defaultdict(list)
    by_id = {c["id"]: c for c in plan}
    ids = [r["id"] for r in rows]
    if len(plan) != 23 or len(by_id) != 23:
        raise ValueError("Expected the 23 historical Rust cases")
    suites = {
        "historical": plan,
        "probe": plan[:20],
        "screen": [c for c in plan[:20] if c["group"] == "quality" or c["id"].endswith("-0")],
        "lists": [plan[0], *plan[20:]],
    }
    suite = next((s for s, cases in suites.items() if [c["id"] for c in cases] == ids), None)
    if suite is None:
        raise ValueError(f"Unknown, incomplete or reordered suite in {path}")
    for row in rows:
        check(row, by_id[row["id"]])
        name = row["group"]
        if name != "warmup":
            groups["lists" if name in ("json", "loja", "tools") else name].append(row)
    return dict(suite=suite, requests=len(rows), groups={k: summarize(v) for k, v in groups.items()},
                max_sampled_rss_bytes=max(r["rss_bytes"] for r in rows),
                peak_mlx_bytes=max((r["peak_mlx_bytes"] for r in rows if "peak_mlx_bytes" in r),
                                   default=None),
                max_sampled_system_swap_mib=max(r["swap_mib"] for r in rows))


def collect(plan, paths, manifest=None):
    cases = json.loads(plan.read_text(encoding="utf-8"))
    stats = {p.stem: report(p, cases) for p in sorted(paths)}
    if len(stats) != len(paths):
        raise ValueError("Duplicate run label")
    if manifest:
        expected = json.loads(manifest.read_text(encoding="utf-8"))
        if hashlib.sha256(plan.read_bytes()).hexdigest() != expected["plan_sha256"]:
            raise ValueError("Plan differs from the recorded Rust export")
        # A historical run interrupted after case 20 also looks like a complete probe.
        suites = {k: v["suite"] for k, v in expected["runs"].items()}
        if suites != {k: v["suite"] for k, v in stats.items()}:
            raise ValueError("Missing, unexpected or incomplete run")
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("plan", type=Path)
    parser.add_argument("runs", type=Path, nargs="+")
    args = parser.parse_args()
    print(json.dumps(collect(args.plan, args.runs, args.manifest), indent=2, allow_nan=False))
