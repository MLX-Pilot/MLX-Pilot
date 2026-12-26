"""Aggregate complete, validated q53 trials only. Never publish model answers."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

MAC = Path(__file__).resolve().parents[1]
sys.path[1:1] = [str(MAC), str(MAC / "apple-qwen")]
from report import PUBLIC, PREVIOUS, aggregate, buffers, group, groups, memory, read, write
from replay import BIN
from evidence import parse
import strata_log

OUT = PREVIOUS / "2026-12-20-qwen4"


def diff(a, b, metric):
    start, end = (x.get(metric) for x in (a, b))
    return end - start if None not in (start, end) and end >= start else None


def attempt(path):
    meta = json.loads((path / "meta.json").read_text())
    item = {k: meta[k] for k in ("status", "error", "watch_exit", "ready_s", "watch_target",
                                 "render_sha256", "args", "profile", "plan", "mode",
                                 "memory_plan", "memory_load") if k in meta}
    item["start"] = meta["before"]["time"]
    item["end"] = meta["after"]["time"]
    samples = read(path / "mem.jsonl") if (path / "mem.jsonl").exists() else []
    item["memory"] = memory(samples, meta)
    item["block_read_bytes"] = {
        name: diff(meta.get(a, {}), meta.get(b, {}), "block_read_bytes")
        for name, a, b in (("load", "before", "ready"), ("test", "ready", "finished"),
                           ("overall", "before", "after"))}
    rows = read(path / "raw.jsonl") if (path / "raw.jsonl").exists() else []
    item["records"] = len(rows)
    for row in rows:
        if hashlib.sha256(row["answer"].encode()).hexdigest() != row["answer_hash"]:
            raise ValueError("answer digest mismatch")
    if samples:
        item["swap_peak_above_start_mib"] = round(max(0, item["memory"]["peak_swap_mib"]
                                                      - meta["before"]["swap_mib"]), 2)
        item["critical_sigterm"] = any(s["critical"] and s["sigterm_sent"] for s in samples)

    item["swap_start_mib"] = meta["before"]["swap_mib"]
    item["swap_end_mib"] = meta["after"]["swap_mib"]
    if meta["status"] != "ok":
        return item, [], None
    if meta["mode"].startswith("qwen-omlx"):
        evidence = parse((path / "server.log").read_text(errors="replace"), rows)
    elif meta["mode"].startswith("qwen-llama"):
        evidence = buffers(path / "server.log")
        log = (path / "server.log").read_text(errors="replace")
        evidence.update(
            ple_prefetch="enabling prefetch for 'per_layer_token_embd.weight'" in log,
            mtp_same_target="creating MTP draft context against the target model" in log,
            mtp_separate="loading draft model 'mtp-Qwen4-" in log,
            mtp_stats=len(re.findall(r"statistics +draft-mtp:", log)))
        if any(r["draft_n"] for r in rows) and not evidence["mtp_stats"]:
            raise ValueError("no logged MTP activity")
    else:
        evidence = strata_log.parse(path, rows)
    return item, [dict(run=path.name, plan=meta["plan"], **{k: r[k] for k in PUBLIC}) for r in rows], evidence


def review_key(r):
    return (r["id"], r["answer_hash"])


def reviewed(rows, decisions):
    by_key = {review_key(d): d for d in decisions}
    expected = {review_key(r) for r in rows if r["score"] is False}
    if set(by_key) != expected or len(by_key) != len(decisions):
        raise ValueError(f"review missing {len(expected - set(by_key))}, extra or duplicate keys")
    for d in decisions:
        if type(d["content"]) is not bool or not d["reason"]:
            raise ValueError("incomplete review")
    return by_key


def summary(rows, decisions):
    results = {}
    for name in sorted(set(r["run"] for r in rows)):
        trial = [r for r in rows if r["run"] == name]
        assert len(trial) == 53
        measured = trial[1:]
        new = measured[3:]
        assert len(new) == 49 and not any(group(r) == "repeat" for r in new)
        report = groups(trial)
        report["new"] = aggregate(new)
        for label, g in report.items():
            sub = [r for r in (new if label == "new" else measured)
                   if label in ("all", "new") or group(r) == label]
            assert g["n"] == len(sub)
            g["cache_reported"] = sum(r["cache_n"] is not None for r in sub)
            g["cache_hits"] = sum(bool(r["cache_n"]) for r in sub)
            if g["scored"]:
                g["content"] = g["correct"] + sum(decisions[review_key(r)]["content"]
                                                   for r in sub if r["score"] is False)
        assert report["all"]["scored"] == 36
        results[name] = report
    return results


def collect(lab):
    runs, probes, attempts, evidence = [], [], {}, {}
    for meta in sorted((lab / "q-runs").glob("*/meta.json")):
        path = meta.parent
        if not re.fullmatch(r"[a-z0-9-]+", path.name):
            raise ValueError("invalid name")
        item, trial, details = attempt(path)
        attempts[path.name] = item
        if details is not None:
            evidence[path.name] = details
        (runs if item["plan"] == "q53" else probes).extend(trial)
    for file, data in (("resultados", runs), ("sondas", probes)):
        if data:
            out = OUT / (file + ".jsonl")
            write(out, data)
            subprocess.run([BIN / "compare-muse", "--validate-replay", out], check=True)
    write(OUT / "execucoes.json", attempts)
    write(OUT / "motores.json", evidence)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--lab", type=Path, help="export numeric fields from private trials")
    cli.add_argument("--collect-only", action="store_true")
    args = cli.parse_args()
    if args.lab:
        collect(args.lab)
    if args.collect_only:
        return
    rows = read(OUT / "resultados.jsonl")
    decisions = reviewed(rows, json.loads((OUT / "revisao.json").read_text()))
    write(OUT / "resumo.json", summary(rows, decisions))


if __name__ == "__main__":
    main()
