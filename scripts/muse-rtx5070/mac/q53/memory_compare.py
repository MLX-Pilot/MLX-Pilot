"""Compare a complete adaptive HC3 run with a matching archived 20 December trial."""
import argparse
import json
import math
from pathlib import Path
from statistics import median

from high import OUT, audit
from results import attempt, group, read


def compare(base, candidate):
    keys = ("id", "plan", "prompt_hash", "prompt_tokens", "model", "effort", "limit", "cache_n")
    if (len(base) != 53 or len(candidate) != 53
            or any(a[k] != b[k] for a, b in zip(base, candidate) for k in keys)):
        raise ValueError("need two matching complete q53 runs")
    report = dict(changed_answers=sum(a["answer_hash"] != b["answer_hash"]
                                      for a, b in zip(base[1:], candidate[1:])),
                  lost_checks=sum(a["score"] is True and b["score"] is not True
                                  for a, b in zip(base, candidate)),
                  extra_truncations=sum(a["finish"] != "length" and b["finish"] == "length"
                                        for a, b in zip(base, candidate)))
    flags = []
    for name in ("short", "long"):
        report[name] = {}
        for key in ("decode", "ttft", "total_ms"):
            values = [[r[key] for r in rows if group(r) == name] for rows in (base, candidate)]
            if any(len(v) != 5 or not all(math.isfinite(n) and n > 0 for n in v) for v in values):
                raise ValueError("missing or invalid speed samples")
            a, b = map(median, values)
            report[name][key] = dict(before=a, after=b, ratio=round(b / a, 4))
            if (b / a < 0.97 if key == "decode" else b / a > 1.10):
                flags.append(f"{name}-{key}")
    report["regressions"] = flags
    return report


def validate(reference, path):
    item, rows, details = attempt(path)
    if (item["status"] != "ok" or item["watch_exit"] != 0 or not item["memory"]
            or max(item["memory"]["pressure_counts"]) >= 4):
        raise ValueError("missing guard or incomplete run")
    metadata = details["metadata"]
    plan = item["memory_plan"]
    if (plan["action"] != "load" or plan["kv_bits"] != 16 or plan["context"] != 4096
            or metadata.get("kv") or metadata["ple_mode"] != "mmap"
            or item["memory_load"] != metadata["staged"]
            or any(metadata[k] != dict(down_bits=3, up_bits=3, down_group=64, up_group=64)
                   for k in ("fused_forward", "prefill_forward"))):
        raise ValueError("expected HC3, mmap, original KV and a staged load")
    if plan["resident_slots"] < 256:
        cache = metadata["expert_cache"]
        if cache["layers"] != 40 or abs(cache["resident_pct"] - plan["resident_slots"] * 100 / 256) > 0.051:
            raise ValueError("unexpected expert residency")
    audit((path / "server.log").read_text(errors="replace"), rows,
          "high" if item["mode"] == "qwen-omlx-high" else "off")
    base = [r for r in read(OUT / "resultados.jsonl") if r["run"] == reference]
    report = compare(base, rows)
    report.update(slots=plan["resident_slots"], pressure=item["memory"]["pressure_counts"],
                  swapout_pages=item["memory"]["swapout_pages"], peak_bytes=metadata["staged"]["peak_bytes"],
                  cold_ttft_ms=rows[0]["ttft"], ready_s=item["ready_s"])
    return report


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("reference", help="archived run label")
    cli.add_argument("candidate", type=Path, help="private q-runs directory for one new trial")
    args = cli.parse_args()
    result = validate(args.reference, args.candidate)
    print(json.dumps(result, indent=2, allow_nan=False))
    if any(result[k] for k in ("regressions", "lost_checks", "extra_truncations", "changed_answers")):
        raise SystemExit(1)
