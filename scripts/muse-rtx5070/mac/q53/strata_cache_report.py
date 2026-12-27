"""Check the M4 GSQ-RCO Q3_K cache comparison and print sanitized JSON.

Run beside q53/results.py or set PYTHONPATH to that directory. The argument
is the private lab containing q-runs. No files are written. Exit 1 means an
answer changed, exit 2 means an incomplete or invalid measurement.
"""
import argparse
import json
import math
from pathlib import Path
import sys

import results
from strata_log import CACHE_MARKER, value


class InvalidTrial(Exception):
    pass


def require(condition, message):
    if not condition:
        raise InvalidTrial(message)


def reference(suite):
    # Reuse the exact prompt hashes, limits and order of the reviewed 20 December arm.
    file, label, count = (("sondas", "strata-gsq-c64-probe", 4) if suite == "probe" else
                          ("resultados", "strata-gsq-c64-q53-a", 53))
    rows = [r for r in results.read(results.OUT / (file + ".jsonl")) if r["run"] == label]
    require(len(rows) == len({r["id"] for r in rows}) == count, "invalid reference")
    return rows


def compare(rows, other):
    # IDs have already been checked against the public suite. Never export responses.
    changed = [key for key, digest in rows.items() if digest != other[key]]
    return dict(same=len(rows) - len(changed), total=len(rows),
                measured_same=sum(key != "warmup-0" and key not in changed for key in rows),
                measured=len(rows) - 1, changed_ids=changed)


def numeric(data):
    if isinstance(data, dict):
        return all(numeric(value) for value in data.values())
    return data is None or type(data) in (int, bool) or (type(data) is float and math.isfinite(data))


def public_requests(rows):
    # The IDs were matched against the original suite. attempt() recomputes SHA-256.
    data = []
    for row in rows:
        metrics = {k: row[k] for k in ("decode", "visible_ms", "total_ms", "tokens")}
        require(numeric(metrics), "invalid client metrics")
        data.append(dict(id=row["id"], answer_hash=row["answer_hash"], **metrics))
    return data


def trial(path, arm, suite, baseline, keep_gb=None):
    meta, rows, engine = results.attempt(path)
    require(meta["status"] == "ok" and meta["watch_exit"] == 0 and meta["watch_target"] == "metal-worker",
            "failed or interrupted worker")
    profile = "strata-gsq-" + arm + (f"-keep{keep_gb}" if keep_gb else "")
    require(meta["profile"] == profile and meta["mode"] == "qwen-local"
            and meta["plan"] == suite and engine["starts"] == 1 and engine["metal_m4"],
            "wrong model profile or repeated engine start")
    require(all(r["model"] == "qwen4-35b-a3b-gsq-rco-q3_k" and r["effort"] == "qwen-local" for r in rows),
            "wrong model or effort")
    for key in ("id", "prompt_hash", "limit"):
        require([r[key] for r in rows] == [r[key] for r in baseline], "case or prompt mismatch")
    mtp, ple, cache, arena = (engine[k] for k in ("mtp", "ple", "cache", "arena"))
    reserve = value((path / "engine.log").read_text(errors="replace"), r"([\d.]+) GB kept for macOS")
    require(reserve and (keep_gb is None or reserve == keep_gb), "unconfirmed Metal memory reserve")
    arena["keep_free_gb"] = reserve
    require(not mtp["requested"] and not mtp["layer_loaded"] and mtp["spec"] == 2
            and engine["thinking_off"] and engine["temperature"] == 0
            and engine["prefill_requested"] == engine["prefill_chunk"] == 1024
            and not engine["prefill_auto"] and engine["max_context"] == 4096
            and engine["conversation_cache_mib"] == 0 and engine["vram_reserve_mib"] == 512,
            "unexpected engine arguments")
    require(ple["rows"] == 160003584 and ple["direct_probe_rows_s"]
            and not ple["mmap_requested"] and not ple["switched_to_mmap"]
            and arena["streamed"] and arena["gb"] and arena["slots"], "expected direct PLE and Metal arena")
    require(not cache["auto"] and cache["slots"] and cache["gib"] is not None
            and (("guard" in cache) if arm == "guarded" else
                 ("guard" not in cache and cache["requested"] == 64)), "unexpected cache mode")
    require(cache["gib"] <= cache["requested"] * 1_785_856 / 2**30 + 0.005,
            "Q3_K startup cache exceeds requested byte budget")
    if arm == "guarded":
        # results.attempt checks command, byte budget and rounded allocation. Retain numeric inputs too.
        plan, = [json.loads(s[len(CACHE_MARKER):]) for s in (path / "server.log").read_text().splitlines()
                 if s.startswith(CACHE_MARKER)]
        if keep_gb is None:
            require(reserve == (plan["arena_keep_free_gb"] or 7),
                    "actual M4 reserve differs from automatic plan")
            cache["guard"]["arena_keep_free_gb"] = plan["arena_keep_free_gb"]
        for key in ("available_bytes", "physical_bytes", "working_set_bytes", "footprint_cap_bytes",
                    "estimated_arena_bytes", "estimated_expert_room_bytes", "ple_reserve_bytes",
                    "expert_bytes", "dense_bytes"):
            cache["guard"][key] = plan[key]
    memory = meta["memory"]
    counts = memory["pressure_counts"]
    require(set(counts) <= {1, 2} and sum(counts.values()) == memory["samples"] > 0,
            "critical pressure or incomplete telemetry")
    samples = results.read(path / "mem.jsonl")
    origin = samples[0]["unix_ms"]
    warning_s = next(((s["unix_ms"] - origin) / 1000 for s in samples if s["pressure"] == 2), None)
    swap_growth_s = next(((s["unix_ms"] - origin) / 1000 for s in samples
                          if s["swap_used_mib"] > meta["swap_start_mib"]), None)
    ready = json.loads((path / "meta.json").read_text())["ready"]["swap_mib"]
    groups = results.groups(rows)  # Excludes warm-up, includes repeat requests in the measured total.
    groups["new"] = results.aggregate([r for r in rows[1:] if results.group(r) != "repeat"])
    categories = ("short", "json") if suite == "probe" else ("short", "long", "repeat", "new")
    stats = {name: {metric: groups[name]["stats"][metric]["median"]
                    for metric in ("decode", "ttft", "visible_ms", "total_ms")} for name in categories}
    measured = groups["all"]
    report = dict(ready_s=meta["ready_s"], window_warmup_ms=engine["window_warmup_ms"],
                  cache=cache, arena=arena, direct_probe_rows_s=ple["direct_probe_rows_s"],
                  peak_rss_gib=round(memory["peak_rss_kib"] / 2**20, 4), pressure_counts=counts,
                  first_warning_after_monitor_s=warning_s, first_swap_growth_after_monitor_s=swap_growth_s,
                  swap_start_mib=meta["swap_start_mib"], swap_peak_mib=memory["peak_swap_mib"],
                  swap_ready_mib=ready, swap_ready_delta_mib=round(ready - meta["swap_start_mib"], 2),
                  swapout_pages=memory["swapout_pages"], swapin_pages=memory["swapin_pages"],
                  page_size_bytes=memory["page_size"],
                  swap_peak_above_start_mib=meta["swap_peak_above_start_mib"],
                  swap_end_mib=meta["swap_end_mib"], swap_delta_mib=memory["swap_delta_mib"],
                  system_block_read_bytes=meta["block_read_bytes"], medians=stats,
                  measured_requests=measured["n"], measured_tokens=measured["sums"]["tokens"],
                  measured_total_s=round(measured["sums"]["total_ms"] / 1000, 4),
                  measured_reused=engine["measured"]["reused"], new_reused=engine["new"]["reused"],
                  strict_correct=measured["correct"], scored=measured["scored"])
    require(numeric(report), "non-numeric telemetry")
    report["requests"] = public_requests(rows)
    return meta["start"], report, {r["id"]: r["answer_hash"] for r in rows}


def report(lab, probe_only=False, keep_gb=None):
    runs, matches, starts = {}, {}, {}
    for suite in (("probe",) if probe_only else ("probe", "q53")):
        baseline = reference(suite)
        hashes = {"dec20": {r["id"]: r["answer_hash"] for r in baseline}}
        for rep in ("a", "b"):
            suffix = f"-keep{keep_gb}" if keep_gb else ""
            names = [f"strata-gsq-{arm}{suffix}-{suite}-{rep}" for arm in ("c64", "guarded")]
            paths = [lab / "q-runs" / name for name in names]
            if suite == "q53" and rep == "b" and not any(path.exists() for path in paths):
                continue
            for arm, name, path in zip(("c64", "guarded"), names, paths, strict=True):
                try:
                    starts[name], runs[name], hashes[name] = trial(path, arm, suite, baseline, keep_gb)
                except InvalidTrial as exc:
                    raise InvalidTrial(f"{name}: {exc}") from None
                except (OSError, ValueError, TypeError, IndexError, KeyError) as exc:
                    raise InvalidTrial(f"{name}: missing or invalid recording ({type(exc).__name__})") from None
            matches[f"{suite}-{rep}"] = compare(hashes[names[0]], hashes[names[1]])
        matches[suite + "-vs-dec20"] = {name: compare(hashes["dec20"], h)
                                       for name, h in hashes.items() if name != "dec20"}
    return dict(order=sorted(starts, key=starts.get), answer_hashes=matches, runs=runs)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("lab", type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument("--probe-only", action="store_true")
    mode.add_argument("--native-probe", action="store_true",
                      help="check a standalone guarded probe with no benchmark reserve")
    cli.add_argument("--keep-free-gb", type=int, choices=range(1, 513), metavar="GB")
    args = cli.parse_args()
    try:
        if args.native_probe:
            require(args.keep_free_gb is None, "native probe must use the automatic reserve")
            baseline = reference("probe")
            name = "strata-gsq-guarded-probe-native"
            _, run, hashes = trial(args.lab / "q-runs" / name, "guarded", "probe", baseline)
            reference_hashes = {r["id"]: r["answer_hash"] for r in baseline}
            data = dict(runs={name: run}, answer_hashes={"probe-vs-dec20": compare(reference_hashes, hashes)})
        else:
            data = report(args.lab, args.probe_only, args.keep_free_gb)
        print(json.dumps(data, indent=2, allow_nan=False))
    except InvalidTrial as exc:
        print(exc, file=sys.stderr)
        return 2
    except (ValueError, OSError, KeyError, TypeError):
        print("Invalid reference or measurements", file=sys.stderr)
        return 2
    if any(d["changed_ids"] for row in data["answer_hashes"].values()
           for d in ([row] if "changed_ids" in row else row.values())):
        print("Answer hashes diverged. Check changed_ids in the summary.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
