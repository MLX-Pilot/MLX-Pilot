"""Replay admission only. No oMLX, GPU allocations, weights or private answers."""
import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess

from memory_samples import ARCHIVE


HERE = Path(__file__).resolve().parent
WATCH = HERE.parents[1] / "runner/target/debug/watch-mac"
M4 = dict(physical_bytes=24 * 2**30, working_set_bytes=19_069_665_280)


def inventory(bits):
    source = ARCHIVE.parents[1] / "2026-12-20-qwen4/residencia.json"
    totals = next(row["bytes"] for row in json.loads(source.read_text()) if row["bits"] == bits)
    return dict(bits=bits, context=4096, expert_bytes=totals["experts"], other_bytes=totals["other"],
                largest_tensor_bytes={3: 190_709_760, 4: 254_279_680}[bits])


def decide(request, samples=None):
    mode = "--plan" if samples is None else "--simulate"
    data = request if samples is None else dict(machine=M4, samples=samples, request=request)
    result = subprocess.run([WATCH, mode], input=json.dumps(data), text=True,
                            stdout=subprocess.PIPE, check=True, timeout=10)
    return json.loads(result.stdout)


def replay():
    history = json.loads(ARCHIVE.read_text())
    traces = json.loads((HERE / "memory_samples.json").read_text())
    if history.keys() != traces.keys() or len(traces) != 12:
        raise ValueError("expected the twelve archived HC3 starts")
    req = inventory(3)
    tally = Counter()
    print("trial historical slots chunk_MiB slots_at_5s slots_with_256MiB_less")
    for label, samples in traces.items():
        if len(samples) != 3 or not 5000 <= samples[2]["elapsed_ms"] < 6000:
            raise ValueError("incomplete trace")
        # Last two variants check timing and sensitivity, never inform the first.
        smaller = [dict(s, inactive_pages=s["inactive_pages"] - (256 << 20) // s["page_size_bytes"])
                   for s in samples[:2]]
        plans = [decide(req, s) for s in (samples[:2], samples, smaller)]
        for plan in plans:
            if plan["action"] == "load":
                if (plan["estimated_peak_bytes"] > plan["budget_bytes"] or plan["kv_bits"] != 16
                        or plan["context"] != 4096 or plan["manual_chunk"]):
                    raise AssertionError(f"invalid admission for {label}")
        slots, later, less = (p.get("resident_slots", 0) for p in plans)
        status = history[label]["status"]
        if less > slots or slots != later:
            raise AssertionError(f"unexpected sensitivity for {label}")
        tally[status, slots] += 1
        print(label, status, slots or "defer", plans[0].get("chunk_bytes", 0) >> 20,
              later or "defer", less or "defer")
    if tally != {("ok", 256): 9, ("critical", 232): 2, ("critical", 0): 1}:
        raise AssertionError(tally)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--live", type=int, choices=(3, 4), help="probe this Mac using archived sizes only")
    args = cli.parse_args()
    if args.live:
        decision = decide(inventory(args.live))
        print(json.dumps(decision, indent=2))
        if decision["action"] == "defer":
            raise SystemExit(75)
    else:
        replay()
