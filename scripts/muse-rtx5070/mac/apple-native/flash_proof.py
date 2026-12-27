"""Verify compact DFlash2 evidence offline. No model runtime is imported."""
import argparse
import hashlib
import json
import re
import shutil
from pathlib import Path

from compare import GENERIC, NATIVE, lines, require, sha

EXTRA = {"window", "p_min", "draft_n_raw", "draft_n", "draft_n_accepted", "draft_kv_bytes",
         "n_verifications", "draft_ms", "verify_ms", "draft_sha256"}


def save(path, data):
    with path.open("x") as out:
        print(json.dumps(data, indent=2, sort_keys=True, allow_nan=False), file=out)


def pack(dest, lab):
    root = lab / "native-dflash"
    dest.mkdir()
    for name in ("dflash-fixture.json", "dflash-fixture.jsonl"):
        shutil.copyfile(root / "fixture" / name, dest / name)
    trial = root / "early-clip" / "dflash-fixture.jsonl"
    if trial.exists():
        meta = json.loads(trial.with_suffix(".json").read_text())
        require(sha(trial) == meta["fixture_sha256"], "bad early clipping evidence")
        changes = []
        for i, (early, current) in enumerate(zip(lines(trial), lines(dest / trial.name), strict=True)):
            if early != current:
                require(early["reference"] == current["reference"], "changed reference")
                changes.append(dict(row=i, draft_sha256=early["native"]["draft_sha256"]))
        save(dest / "early-clip.json", dict(meta, differences=changes))
    guard = lab / "jobs" / "native-dflash-parity"
    if not guard.exists():
        return
    status = json.loads((guard / "meta.json").read_text())
    samples = lines(guard / "mem.jsonl")
    require(samples and status["exit"] == status["watch_exit"] == 0, "guarded run incomplete")
    output = root / "parity.jsonl"
    require(all(set(r) == GENERIC | NATIVE | EXTRA for r in lines(output)), "unexpected payload")
    shutil.copyfile(output, dest / output.name)
    info = dict(binary_sha256=sha(root / "muse-dflash"),
                output_sha256=sha(output), reference_sha256=sha(dest.parent / "output.jsonl"),
                assistant_sha256=json.loads((lab / "draft4" / "pack.json").read_text())["output_sha256"],
                samples=len(samples), elapsed_s=status["elapsed_s"], exit=status["exit"],
                watch_exit=status["watch_exit"], pressure_max=max(r["pressure"] for r in samples),
                peak_global_gpu_bytes=max(r["gpu_used_bytes"] for r in samples),
                peak_rss_kib=max(r["rss_kib"] for r in samples),
                delta_swapout_pages=samples[-1]["swapouts"] - samples[0]["swapouts"],
                delta_swap_mib=round(status["after"]["swap_mib"] - status["before"]["swap_mib"], 2))
    save(dest / "parity.json", info)


def check_counters(row):
    require(0 <= row["draft_n_accepted"] <= row["draft_n"] <= row["draft_n_raw"]
            and row["tokens"] == row["n_verifications"] + row["draft_n_accepted"] + 1,
            "bad verification counters")
    require(all(re.fullmatch("[a-f0-9]{64}", row[k]) for k in
                ["input_sha256", "output_sha256", "draft_sha256"]), "bad ID digest")


def verify(dest):
    tiny = json.loads((dest / "dflash-fixture.json").read_text())
    path = dest / "dflash-fixture.jsonl"
    rows = lines(path)
    require(tiny["fixture_sha256"] == sha(path) and tiny["eos_checked"] and tiny["cases"] == len(rows)
            and tiny["exact"] == sum(r["exact"] for r in rows), "fixture summary mismatch")
    for r in rows:
        check_counters(r["native"])
        check_counters(r["reference"])
        require(r["exact"] == (r["native"] == r["reference"]), "bad fixture agreement")
    print("Synthetic assistant", tiny["exact"], "/", tiny["cases"])
    trial = dest / "early-clip.json"
    if trial.exists():
        meta = json.loads(trial.read_text())
        for change in meta["differences"]:
            row = rows[change["row"]]
            row["native"]["draft_sha256"] = change["draft_sha256"]
            row["exact"] = row["native"] == row["reference"]
        restored = "".join(json.dumps(r, sort_keys=True) + "\n" for r in rows)
        require(hashlib.sha256(restored.encode()).hexdigest() == meta["fixture_sha256"],
                "incomplete clipping diff")
        print("Early clipping", sum(r["exact"] for r in rows), "/", len(rows))
    if not (dest / "parity.json").exists():
        return
    status = json.loads((dest / "parity.json").read_text())
    reference = dest.parent / "output.jsonl"
    path = dest / "parity.jsonl"
    require(status["reference_sha256"] == sha(reference) and status["output_sha256"] == sha(path)
            and status["exit"] == status["watch_exit"] == 0 and status["pressure_max"] < 4,
            "invalid process result")
    teachers = [r for r in lines(reference) if r["variant"] == "mlx-lm"]
    actual = lines(path)
    for row, teacher in zip(actual, teachers, strict=True):
        check_counters(row)
        require(set(row) == GENERIC | NATIVE | EXTRA and row["id"] == teacher["id"]
                and row["input_sha256"] == teacher["input_sha256"]
                and row["exact"] == (row["output_sha256"] == teacher["output_sha256"])
                and row["common_prefix"] <= min(row["tokens"], teacher["tokens"]), "bad teacher comparison")
    print("Full-size teacher", sum(r["exact"] for r in actual), "/", len(actual))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("--pack", type=Path)
    args = p.parse_args()
    if args.pack:
        pack(args.dest, args.pack.resolve())
    verify(args.dest)
