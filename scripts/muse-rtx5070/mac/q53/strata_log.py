"""Cross-check Strata Control metrics against the Metal log and the Rust client.

Only benchmark IDs and explicit numeric/boolean fields leave the lab. No paths,
free text, model responses or hardware identifiers are copied from the inputs.
"""
import json
import math
from pathlib import Path
import re


FIELDS = ("drafts_offered", "drafts_accepted", "reused", "prompt_read", "first_engine_token_s",
          "prompt_ms", "decode_ms", "engine_generated", "file_mb", "hit_rate", "prompt_total",
          "output_tokens", "reasoning_recoveries")
PROMPT = re.compile(
    r"^strata serve: prompt (\d+) tokens = (\d+) reused \+ (\d+) read in .*?, "
    r"(\d+) generated in .*?, drafts accepted (\d+) of (\d+),", re.M)
SUFFIX = re.compile(r"^strata serve: suffix drafts: (\d+) windows, (\d+) of (\d+) drafts accepted", re.M)
CHAIN = re.compile(r"^strata serve: lookup chain: \d+ of \d+ windows, (\d+) of (\d+) chained drafts accepted", re.M)
CACHE_MARKER = "MLX Pilot Metal cache plan "


def value(text, pattern, group=1):
    found = re.search(pattern, text)
    if not found:
        return None
    word = found[group]
    return float(word) if "." in word else int(word)


def verify_request(index, row, metric, match):
    if any(v is not None and (type(v) not in (int, float) or not math.isfinite(v) or v < 0)
           for v in metric.values()):
        raise ValueError(f"non-numeric or invalid Strata metric at {index}")
    keys = ("prompt_total", "reused", "prompt_read", "engine_generated", "drafts_accepted", "drafts_offered")
    if tuple(metric[k] for k in keys) != tuple(map(int, match.groups())):
        raise ValueError(f"Strata log and Control disagree at {index}")
    if metric["prompt_read"] + metric["reused"] != metric["prompt_total"]:
        raise ValueError(f"inconsistent Strata prompt counters at {index}")
    for source, name in (("prompt_tokens", "prompt_total"), ("cache_n", "reused"),
                         ("tokens", "output_tokens"), ("draft_n", "drafts_offered"),
                         ("draft_n_accepted", "drafts_accepted")):
        if row.get(source) is not None and row[source] != metric[name]:
            raise ValueError(f"client and Control disagree on {name} at {index}")
    if metric["drafts_accepted"] > metric["drafts_offered"]:
        raise ValueError(f"invalid draft counters at {index}")


def requests(log, metrics, rows):
    prompts = json.loads(Path(__file__).with_name("prompts.json").read_text())
    ids = {f"{p['category']}-{p['key']}" for p in prompts} | {"json-0"}
    matches = list(PROMPT.finditer(log))
    if not rows or len(rows) != len(metrics) or len(matches) != len(rows):
        raise ValueError("incomplete Strata transcript")
    if rows[0]["id"] != "warmup-0":
        raise ValueError("missing initial warmup")
    records = []
    for i, (row, raw, match) in enumerate(zip(rows, metrics, matches, strict=True)):
        item = {k: raw.get(k) for k in FIELDS}
        verify_request(i, row, item, match)
        stop = matches[i + 1].start() if i + 1 < len(matches) else len(log)
        tail = log[match.end():stop]
        suffix = SUFFIX.search(tail)
        chain = CHAIN.search(tail)
        windows, accepted, offered = map(int, suffix.groups()) if suffix else (0, 0, 0)
        chained_ok, chained = map(int, chain.groups()) if chain else (0, 0)
        if accepted > offered or chained_ok > chained:
            raise ValueError(f"invalid suffix counters at {i}")
        item.update(index=i, warmup=i == 0, suffix_windows=windows, suffix_accepted=accepted,
                    suffix_offered=offered, chained_accepted=chained_ok, chained_offered=chained)
        if row["id"] in ids:
            item["id"] = row["id"]
        records.append(item)
    return records


def totals(measured, mtp):
    # The engine counts suffix/lookup in the same draft counter as MTP.
    out = {k: sum(r[k] for r in measured) for k in (
        "drafts_offered", "drafts_accepted", "suffix_offered", "suffix_accepted",
        "chained_offered", "chained_accepted", "reused", "prompt_read", "engine_generated")}
    out["requests"] = len(measured)
    out["requests_with_reuse"] = sum(r["reused"] > 0 for r in measured)
    for kind in ("offered", "accepted"):
        count = out["drafts_" + kind] - out["suffix_" + kind] - out["chained_" + kind]
        out["other_" + kind] = count
        out["mtp_" + kind] = count if mtp else None
    if not 0 <= out["other_accepted"] <= out["other_offered"]:
        raise ValueError("inconsistent draft origin totals")
    out["mtp_acceptance"] = (out["mtp_accepted"] / out["mtp_offered"] if out["mtp_offered"] else None)
    return out


def cache_plan(plan):
    fields = ("requested_slots", "budget_bytes", "largest_blob_bytes")
    if not isinstance(plan, dict) or any(type(plan.get(k)) is not int or plan[k] <= 0 for k in fields):
        raise ValueError("invalid Metal expert cache plan")
    slots = plan["requested_slots"]
    if slots >= 2**31 or plan["budget_bytes"] != slots * plan["largest_blob_bytes"]:
        raise ValueError("inconsistent Metal expert cache budget")
    return {k: plan[k] for k in fields}


def cache_guard(server, command, gib, *, required=False):
    plans = [json.loads(line[len(CACHE_MARKER):]) for line in server.splitlines() if line.startswith(CACHE_MARKER)]
    if not plans:
        if required:
            raise ValueError("missing Metal cache plan")
        return {}
    raw, = plans
    plan = cache_plan(raw)
    if re.findall(r"(?:^|\s)--expert-cache\s+(\S+)", command) != [str(plan["requested_slots"])]:
        raise ValueError("engine arguments disagree with the Metal cache plan")
    # The engine logs GiB rounded to hundredths. Mixed-size blobs may yield more physical slots.
    if gib is None or gib > plan["budget_bytes"] / 2**30 + 0.005:
        raise ValueError("missing or oversized initial expert cache")
    return {"guard": plan}


def parse(path, rows):
    """Read a complete run. Per-request evidence includes warmup, totals exclude it."""
    log = (path / "engine.log").read_text(errors="replace")
    server = (path / "server.log").read_text(errors="replace")
    metrics = json.loads((path / "metrics.json").read_text())
    starts = list(re.finditer(r"^\[strata\].* engine started: .* --serve (.*)$", log, re.M))
    if not starts:
        raise ValueError("missing Strata start line")
    command = starts[-1][1]
    log = log[starts[-1].end():]
    records = requests(log, metrics, rows)
    fresh = [r for r in records[1:] if not r.get("id", "").startswith("repeat-")]
    loaded = "strata metal: MTP draft layer from " in log
    active = loaded and "--mtp " in command and "--draft dflash2" not in command
    cache = r"strata generate: expert cache (\d+) slots, ([\d.]+) GiB"
    arena = r"strata metal stream: expert arena ([\d.]+) GB, (\d+) slots in (\d+) size classes, (\d+) experts"
    footprint = r"resident footprint after the fill: the process holds ([\d.]+) GB \(([\d.]+) GB resident\)"
    return {
        "starts": len(starts),
        "metal_m4": "strata metal: decode window on Apple M4:" in log,
        "thinking_off": "thinking level: none" in server,
        "temperature": value(server, r"sampling defaults from the config: temperature=([\d.]+)"),
        "max_context": value(command, r"--max-context (\d+)"),
        "prefill_requested": value(command, r"--prefill (\d+)"),
        "prefill_auto": "--prefill auto" in command,
        "prefill_chunk": value(log, r"prompts on the matrix units in chunks of (\d+)"),
        "cpu_share_default_on": "prefill: the CPU share is ON" in log,
        "cpu_workers": value(log, r"strata generate: (\d+) expert-pool workers"),
        "host_embedding_mib": value(log, r"token embedding \w+ in mapped host memory \((\d+) MiB"),
        "bf16_projections_served_q8": log.count("is BF16 in the file: served as Q8_0"),
        "vram_reserve_mib": value(command, r"--vram-reserve-mib (\d+)"),
        "startup_vram_low_warning": "VRAM free with everything loaded - LOW" in log,
        "conversation_cache_mib": value(command, r"--conversation-cache-mib (\d+)"),
        "window_warmup_ms": value(log, r"window warm-up: .*?, total (\d+) ms"),
        "draft_costs_missing_at_start": "draft costs: no table for this machine yet" in log,
        "mtp": {
            "requested": "--mtp " in command, "layer_loaded": loaded,
            "draft_head_tokens": value(log, r"draft head over (\d+) tokens"),
            "single_command_buffer": "MTP draft round in one command buffer" in log,
            "spec": value(command, r"--spec (\d+)"),
            "spec_min_p_config": value(server, r"'spec_min_p': ([\d.]+)"),
            "spec_min_p_cli": value(command, r"--spec-min-p ([\d.]+)"),
        },
        "ple": {
            "rows": value(log, r"PLE on, table (\d+) rows"),
            "direct_probe_rows_s": value(log, r"PLE direct read probe: (\d+) rows/s"),
            "mmap_requested": "--ple-io mmap" in command,
            "switched_to_mmap": "using --ple-io mmap instead" in log,
        },
        "cache": {
            **cache_guard(server, command, value(log, cache, 2), required="guarded" in path.name.split("-")),
            "auto": "--expert-cache auto" in command,
            "requested": value(command, r"--expert-cache (\d+)"),
            "auto_plan_slots": value(log, r"expert cache auto: .*? -> (\d+) slots"),
            "slots": value(log, cache), "gib": value(log, cache, 2),
            "fill_s": value(log, r"pre-filled \d+ of \d+ slots from the profile in ([\d.]+) s"),
            "released_copies_gb": value(log, r"([\d.]+) GB of the host code's device weight copies given back"),
        },
        "arena": {
            "streamed": "streamed from the SSD (experts)" in log,
            "dense_gb": value(log, r"dense tensors read into memory \(([\d.]+) GB"),
            "gpu_working_set_gb": value(log, r"GPU working set ([\d.]+) GB"),
            "planned_footprint_gb": value(log, r"planned resident footprint ([\d.]+) GB"),
            "footprint_cap_gb": value(log, r"planned resident footprint .*?cap ([\d.]+) GB"),
            "gb": value(log, arena), "slots": value(log, arena, 2),
            "size_classes": value(log, arena, 3), "prefilled": value(log, arena, 4),
            "io_threads": value(log, r"(\d+) I/O threads, read-ahead"),
            "prompt_buffer_slots": value(log, r"GB of the arena \((\d+) slots\) hold a prompt"),
            "footprint_gb": value(log, footprint), "resident_gb": value(log, footprint, 2),
            "byte_hit_rate": value(log, r"expert stream arena +byte hit rate ([\d.]+)"),
        },
        "measured": totals(records[1:], active), "new": totals(fresh, active), "requests": records,
    }
