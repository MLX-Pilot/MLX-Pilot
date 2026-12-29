"""Replay profile C with the archived 4K native GEN harness, outside the desktop."""
import argparse
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import re
from statistics import median
import sys


ORDER = ("short", "reference", "adaptive", "adaptive", "reference", "short")
METRICS = ("prefill", "pp_ms", "decode", "ttft", "first", "total")
PINS = {
    "hot24.py": "62c5d0537f16239e93b90301e04d00a73d736ba77d2c68e6826faea1ce19e995",
    "paired.py": "25215bfaaac90b1157b1ee13c8abbd80db50b11d28db0e6e0866caee440ba9a3",
    "trial.py": "6ab010b1a2b877a7b02dbad553b16ee7b828d899cd5800c6e3cef2cf8458fc89",
}


def load_harness(root):
    for name, expected in PINS.items():
        path = root / name
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
            raise ValueError(f"Restore the original 27/12 direct lab and pass its folder via --harness ({name})")
    if not __debug__ or not sys.flags.utf8_mode or not sys.dont_write_bytecode:
        raise ValueError("Use the archived Strata 0.2.37 Control python.exe -X utf8 -B without -O")
    spec = importlib.util.spec_from_file_location("hot24", root / "hot24.py")
    h = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(h)
    return h


def stable(rows):
    # Compare successive long/records pairs separately. Their prompt lengths differ.
    if len(rows) not in (7, 10):
        return False
    for previous, current in zip(rows[-5:-3], rows[-2:], strict=True):
        a, b = previous["prefill"], current["prefill"]
        if not (math.isfinite(a) and math.isfinite(b) and previous["group"] == current["group"] == "long"
                and 0 < min(a, b) <= max(a, b) <= 1.05 * min(a, b)):
            return False
    return True


def sequence(kind, jobs, folder):
    for index, job in enumerate(jobs[:13], 1):
        yield job
        if kind == "short":
            break
        if kind == "adaptive" and index in (7, 10):
            # hot24 flushes each validated request before asking for the next job.
            rows = [json.loads(line) for line in (folder / "results.jsonl").read_bytes().splitlines()]
            if len(rows) != index:
                raise ValueError("Incomplete warmup")
            if stable(rows):
                break
    yield from jobs[13:]


def phases(rows, log):
    def extract(pattern):
        matches = re.findall(pattern, log)
        if len(matches) != 1:
            raise ValueError("Missing or ambiguous startup metric")
        return float(matches[0])

    marker = "strata: prompt experts on the fused int8 kernels"
    index = log.partition(marker)[0].count("strata serve: prompt ")
    if marker not in log or index >= len(rows):
        raise ValueError("Missing fused INT8 activation")
    return dict(expert_load_gib_s=extract(r"loaded 11\.77 GiB at ([0-9.]+) GiB/s"),
                gemm_warmup_ms=extract(r"warmed the BF16 and FP16 GEMM libraries on GPU 0 in (\d+) ms"),
                window_warmup_ms=extract(r"window warm-up: .*?, total (\d+) ms"),
                fused_request=index + 1, fused_id=rows[index]["id"],
                warmup_decode_ms=rows[0]["tg_ms"], warmup_decode=rows[0]["decode"])


def analyze(sl, rows, log, mode):
    # hot24.analyze requires exactly 31 rows. Use the same pinned log parser for variable warmup.
    traffic = re.findall(r"since the start RAM \d+ blobs, files (\d+) blobs ([\d.]+) MB read", log)
    if mode != "full" or any(int(blobs) or float(mb) for blobs, mb in traffic):
        raise ValueError("Expected full residency without file reads")
    metrics = []
    for row in rows:
        if row["cache"] or row["file_reads"] or row["pp_ms"] <= 0 or not math.isclose(
                row["prefill"], 1000 * row["input"] / row["pp_ms"]):
            raise ValueError("Invalid prefill, cached input or file reads")
        metrics.append(dict(prompt_total=row["input"], reused=0, prompt_read=row["input"],
                            engine_generated=row["n"], drafts_accepted=row["accepted"],
                            drafts_offered=row["draft"]))
    counts = sl.totals(sl.requests(log, metrics, rows), True)
    if not counts["mtp_offered"]:
        raise ValueError("Missing MTP")
    return dict(decode_file_reads=0, counters=counts, phases=phases(rows, log))


def measured(rows, plan):
    warmup = len(rows) - 18
    if warmup not in (1, 7, 10, 13):
        raise ValueError("Incomplete session")
    for row, expected in zip(rows, plan[:warmup] + plan[13:], strict=True):
        if (row["id"], row["group"], row["input_digest"], row["limit"]) != expected:
            raise ValueError("Unexpected request order or inputs")
    block = rows[warmup:]
    if any(row["n"] != 128 or any(not (row[key] and 0 < row[key] < math.inf)
                                    for key in METRICS) for row in block):
        raise ValueError("Incomplete response or invalid timing")
    long = [row for row in block if row["group"] == "long"]
    if len(long) != 12:
        raise ValueError("Expected 12 long requests")
    return long


def summary(rows):
    return dict(n=len(rows), first_long={k: rows[0][k] for k in ("id", "input", *METRICS)},
                median={k: median(r[k] for r in rows) for k in METRICS},
                min_prefill=min(r["prefill"] for r in rows))


def history(h, plan):
    cold, hot, startup = [], [], {}
    config = h.command("C", "full")
    for run in ("C1", "C2"):
        for campaign in ("paired-F4", "paired-H24"):
            folder = h.out / campaign / run
            rows = h.b.read(folder / "metrics.json")
            log = (folder / "engine.log").read_text(errors="replace")
            info = h.b.read(folder / "complete.json")
            if (any(info[k] != v for k, v in config.items())
                    or h.b.digest(info["actual"]) != h.b.digest(h.identity(log, "C", "full", True))):
                raise ValueError("Historical profile C mismatch")
            startup[f"{campaign}/{run}"] = analyze(h.sl, rows, log, "full")["phases"]
            if campaign == "paired-H24":
                hot.extend(measured(rows, plan))
            else:
                if (len(rows) != 9 or [r["input_digest"] for r in rows[:4]] != [plan[i][2] for i in (0, 2, 3, 8)]
                        or any(r["n"] != 128 or r["limit"] != 128 for r in rows[1:4])):
                    raise ValueError("Unexpected short screen inputs")
                cold.extend(rows[1:4])
    common = {r["input_digest"] for r in cold}
    matched = [r for r in hot if r["input_digest"] in common]
    if len(common) != 3 or len(matched) != 12:
        raise ValueError("Unexpected shared inputs")
    return dict(short_screen=summary(cold), reference=summary(hot), matched_reference=summary(matched), phases=startup)


def prepare(h, weights, check):
    if weights.is_relative_to(h.b.OLD.resolve()):
        raise ValueError("Use an isolated copy of the weights, outside the live catalog")
    h.model = weights / h.model.relative_to(h.weights)
    h.b.PACK = weights / h.b.PACK.relative_to(h.weights)
    h.weights = h.b.WEIGHTS = weights
    files = h.preflight(check)
    for name, digest in (("dense.txt", "e6be583a122872803dd3c02b476ca5a31de32e9c3a882c254b43a5d8830aad83"),
                         ("experts.txt", "3e4feb5c22de67a3f02049bec1491167d15d1ffb9e490428e4088e2c4d210ad1")):
        path = h.model / "mtp-rt-blk40" / name
        h.verify(path, digest)
        files[str(path.relative_to(weights))] = digest
    for name in files:
        path = weights / name if name.startswith(("models", "strata")) else h.b.PACK / name
        if path.resolve() != path or path.stat().st_nlink != 1:
            raise ValueError("Expected isolated regular files without links")
        if path.parent.name == "tokenizer":
            # trial imports its decoder from the original laboratory copy.
            h.verify(h.out / "weights" / path.relative_to(weights), files[name].lower())
    config = h.command("C", "full")
    for arg in config["args"][1:]:
        path = Path(arg)
        if path.is_absolute() and path != h.ranking and not path.resolve().is_relative_to(weights):
            raise ValueError("Unexpected path outside the isolated weights")
    return files


def replay(h, jobs, plan, output):
    output.mkdir()
    sys.path.insert(0, str(h.out))
    # trial initializes NVML and resets bench paths on import. Restore the verified mirror.
    pack = h.b.PACK
    import trial
    if Path(trial.__file__).resolve() != h.out / "trial.py":
        raise ValueError("Unexpected trial module")
    h.b.PACK, h.b.WEIGHTS = pack, h.weights
    h.analyze = lambda rows, log, mode: analyze(h.sl, rows, log, mode)
    samples = {kind: [] for kind in ORDER}
    runs = {}
    devices = set()
    for i, kind in enumerate(ORDER, 1):
        name = f"C{i}-{kind}"
        folder = output / name
        info, rows = h.run(folder, "full", name, sequence(kind, jobs, folder))
        devices.add((info["before"]["gpu"], info["before"]["driver"]))
        if len(devices) != 1:
            raise ValueError("GPU or driver changed during replay")
        long = measured(rows, plan)
        samples[kind].extend(long)
        warm = rows[:-18]
        runs[name] = dict(warmup=len(warm), warmup_ms=sum(r["total"] for r in warm),
                          first_long_in_process=summary([next(r for r in rows if r["group"] == "long")])["first_long"],
                          stop=("stable" if stable(warm) else "cap") if kind == "adaptive" else "fixed",
                          blocks=[summary(long[:6]), summary(long[6:])], **summary(long),
                          **{k: info[k] for k in ("before", "actual", "load_s", "min_free", "peak", "counters", "phases")})
    groups = {kind: summary(rows) for kind, rows in samples.items()}
    base = groups["reference"]["median"]["prefill"]
    for group in groups.values():
        group["prefill_vs_reference_pct"] = 100 * (group["median"]["prefill"] / base - 1)
    return dict(order=ORDER, runs=runs, groups=groups)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", type=Path, required=True, help="Archived direct lab containing hot24.py")
    parser.add_argument("--weights", type=Path, help="Isolated full copy of the historical models/ and strata/ tree")
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--check", action="store_true", help="Audit historical sessions on CPU, skip large hashes")
    action.add_argument("--output", type=Path, help="New private directory for six fresh engine processes")
    args = parser.parse_args()
    if args.output and not args.weights:
        parser.error("--output requires --weights")
    try:
        h = load_harness(args.harness.resolve())
        jobs = h.cases()
        plan = [(j["id"], j["group"], h.b.digest(j["ids"]), j["limit"]) for j in jobs]
        if args.check:
            print(json.dumps(history(h, plan), allow_nan=False))
            if args.weights:
                prepare(h, args.weights.resolve(), True)
                print("Copy inventory verified. Large file hashes are required before launch.")
            else:
                print("History only. Supply --weights to check the isolated copy.")
            return
        h.admit("full")
        files = prepare(h, args.weights.resolve(), False)
        report = replay(h, jobs, plan, args.output.resolve())
        h.b.save(args.output / "summary.json", dict(report, weights=files, plan=plan))
        print(json.dumps(report["groups"], allow_nan=False))
    except (AssertionError, ValueError, OSError) as error:
        parser.error(f"Direct replay refused. Check the archived lab, Python, isolated copies and memory limits. {error}")


if __name__ == "__main__":
    main()
