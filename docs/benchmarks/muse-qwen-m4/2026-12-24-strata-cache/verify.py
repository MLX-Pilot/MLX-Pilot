"""Check the published M4 comparison against the reviewed December 20 controls, offline."""
import json
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parent
PREVIOUS = ROOT.parent / "2026-12-20-qwen4"


def check(ok, label):
    if not ok:
        raise ValueError(label)


def reference(filename, name, count):
    rows = [json.loads(line) for line in (PREVIOUS / filename).read_text().splitlines()]
    ref = [(r["id"], r["answer_hash"]) for r in rows if r["run"] == name]
    check(len(ref) == len(set(key for key, _ in ref)) == count, "incomplete baseline")
    return ref


def main():
    short = reference("sondas.jsonl", "strata-gsq-c64-probe", 4)
    full = reference("resultados.jsonl", "strata-gsq-c64-q53-a", 53)
    runs = json.loads((ROOT / "comparacao.json").read_text())["runs"]
    expected = {f"strata-gsq-{arm}-keep10-{suite}-{pair}" for arm in ("c64", "guarded")
                for suite in ("probe", "q53") for pair in ("a", "b")}
    check(set(runs) == expected, "incomplete pairs")
    native = json.loads((ROOT / "automatico.json").read_text())["runs"]
    check(set(native) == {"strata-gsq-guarded-probe-native"}, "missing automatic probe")
    count = 0
    for name, run in (runs | native).items():
        rows = run["requests"]
        ref = full if "-q53-" in name else short
        check([(r["id"], r["answer_hash"]) for r in rows] == ref, name + " answers")
        check(run["measured_requests"] == len(rows) - 1, name + " requests")
        check(round(sum(r["total_ms"] for r in rows[1:]) / 1000, 4) == run["measured_total_s"],
              name + " total time")
        selected = rows[4:] if ref is full else [r for r in rows if r["id"].startswith("short-")]
        category = "new" if ref is full else "short"
        check(round(median(r["decode"] for r in selected), 5) == run["medians"][category]["decode"], name + " decode")
        check(run["swap_peak_above_start_mib"] == round(max(0, run["swap_peak_mib"] - run["swap_start_mib"]), 2),
              name + " swap")
        cache = run["cache"]
        units = cache["requested"]
        check(not cache["auto"] and 0 < units <= 1500, name + " units")
        budget = units * 1_785_856
        check(cache["gib"] <= budget / 2**30 + 0.005, name + " allocation")
        if "-guarded-" in name:
            check(cache["guard"]["budget_bytes"] == budget and cache["guard"]["requested_slots"] == units,
                  name + " guard")
        else:
            check(units == 64 and "guard" not in cache, name + " manual")
        reserve = 10 if name in runs else cache["guard"]["arena_keep_free_gb"]
        check(run["arena"]["keep_free_gb"] == reserve, name + " reserve")
        count += len(rows)
    daemon = json.loads((ROOT / "daemon.json").read_text())
    check(daemon["saved_expert_cache"] == "auto" and daemon["drafting"] == "off", "daemon profile")
    check(daemon["observed"]["over_budget"] is False and daemon["pressure_max"] == 1, "daemon guard")
    samples = [daemon["warmup"], *daemon["samples"]]
    check(len(samples) == 6 and len({r["answer_sha256"] for r in samples}) == 1, "daemon repetitions")
    print(f"OK: {len(runs) + len(native)} runs, {count} requests including warmups")


if __name__ == "__main__":
    main()
