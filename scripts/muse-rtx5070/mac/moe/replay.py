#!/usr/bin/env python3
"""Run native b13514 + Rust programs serially. Keep weights and raw logs outside Git."""

import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parents[1] / "moe"
WATCH = TOOLS.parent / "runner/target/debug/watch-mac"
IQ2 = "e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339"
CORPORA = {
    "eval": "de091ec6459e8754e13925d4399df9ab6da107e5f72ff25da4486c3ad6b0db34",
    "holdout": "e9d536dd3300f8f22e9d6e614d81430907dc7b4e54102000f68f6375d65abd76",
}


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def prepare(work, model):
    for binary in ["pack", "fit", "pair", "distill", "stable", "capture"]:
        require(os.access(work / "bin" / binary, os.X_OK), f"missing {binary}")
    for path in [WATCH, work / "build/bin/llama-perplexity", work / "build/bin/llama-server"]:
        require(os.access(path, os.X_OK), f"missing {path.name}")
    require(sha(model) == IQ2, "wrong dense GGUF")
    for group, digest in CORPORA.items():
        require(sha(TOOLS / group / "corpus.txt") == digest, f"wrong {group}")
    docs = {}
    with (TOOLS / "capture/sources.csv").open() as manifest:
        for row in csv.DictReader(manifest):
            blob = row["commit"] + ":" + row["path"]
            data = subprocess.check_output(["git", "-C", TOOLS, "show", blob])
            require(hashlib.sha256(data).hexdigest() == row["sha256"].lower(), blob)
            docs[row["file"]] = data
    expected = {f"train-{i}.txt" for i in range(8)} | {"test-0.txt", "test-1.txt"}
    require(set(docs) == expected, "wrong calibration split")
    print("Verified IQ2, calibration (8+2), eval, holdout and binaries", flush=True)
    return docs


def parse_ppl(log, dense):
    require("over 8 chunks, n_ctx=512, batch_size=512, n_seq=1" in log, "incomplete PPL")
    labels = {"ppl": "Final estimate: PPL ="} if dense else {
        "ppl": "Mean PPL(Q)", "ppl_base": "Mean PPL(base)",
        "ratio": "Mean PPL(Q)/PPL(base)", "kl": "Mean    KLD", "top1_pct": "Same top p",
    }
    row = {"scored_tokens": 2040}
    for key, label in labels.items():
        prefix = re.escape(label) + ("" if dense else r"\s*:")
        match = re.search(prefix + r"\s*([-0-9.]+)\s*(?:±|\+/-)\s*([0-9.]+)", log)
        require(match, f"missing {label}")
        row[key], row[key + "_unc"] = map(float, match.groups())
    return row


def validate_routes(path):
    seen = set()
    with path.open() as f:
        for r in csv.DictReader(f):
            key = (r["split"], int(r["layer"]))
            n = {"train": 4096, "test": 1024}[key[0]]
            hits = [int(r[f"expert_{i}"]) for i in range(13)]
            require(key not in seen and 0 <= key[1] < 52, f"invalid layer {key}")
            require(int(r["k"]) == 1 and int(r["tokens"]) == n, f"wrong k or n {key}")
            require(sum(hits[:2]) == n and not any(hits[2:]), f"wrong expert IDs {key}")
            seen.add(key)
    require(len(seen) == 104, "missing route counts")


def monitored(command, cwd, log, trace):
    def stop(proc):
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()

    with log.open("xb") as stream:
        proc = subprocess.Popen(command, cwd=cwd, stdout=stream, stderr=subprocess.STDOUT)
        try:
            observer = subprocess.Popen([WATCH, str(proc.pid), trace])
            try:
                while proc.poll() is None and observer.poll() is None:
                    time.sleep(0.25)
                if observer.poll() is not None and proc.poll() is None:
                    stop(proc)
                return proc.wait(), observer.wait(timeout=10)
            finally:
                stop(observer)
        finally:
            stop(proc)


def replay(work, model, docs, pair_only, extended):
    trial = work / "trial"
    runtime = work / "build/bin"
    native = work / "bin"
    teacher = trial / "teacher"
    evidence = trial / "evidence"
    require(shutil.disk_usage(work).free >= 35 * 2**30, "need 35 GiB free")
    trial.mkdir()
    teacher.mkdir()
    evidence.mkdir()
    (teacher / "corpus").mkdir()
    for name, data in docs.items():
        (teacher / "corpus" / name).write_bytes(data)
    hashes = {"dense": {"bytes": model.stat().st_size, "sha256": IQ2}}
    results = []

    def run(name, command, cwd=trial):
        pressure = subprocess.check_output(
            ["/usr/sbin/sysctl", "-n", "kern.memorystatus_vm_pressure_level"]
        )
        require(int(pressure) < 4, "critical memory pressure before " + name)
        print("Starting", name, flush=True)
        start = time.monotonic()
        log, trace = trial / (name + ".log"), trial / (name + ".jsonl")
        rc, watcher = monitored(command, cwd, log, trace)
        duration = round(time.monotonic() - start, 3)
        samples = list(map(json.loads, trace.read_text().splitlines()))
        row = dict(stage=name, elapsed_s=duration, rc=rc, watcher=watcher, samples=len(samples))
        if samples:
            row["pressure_max"] = max(s["pressure"] for s in samples)
            row["rss_peak_kib"] = max(s["rss_kib"] for s in samples)
            row["swap_mib"] = [s["swap_used_mib"] for s in (samples[0], samples[-1])]
        with (evidence / "stages.jsonl").open("a") as events:
            print(json.dumps(row), file=events)
        print(row, flush=True)
        if watcher == 42:
            raise SystemExit(42)
        require(rc == watcher == 0, f"failed {name}, see {log.name}")
        return log.read_text(errors="replace")

    def score(group, variant, weights):
        logits = trial / (group + ".logits")
        dense = variant == "dense"
        require(logits.exists() != dense, "bad baseline state")
        args = [runtime / "llama-perplexity", "-m", weights, "-ngl", "53", "--fit", "off",
                "--load-mode", "none", "-c", "512", "-b", "512", "-ub", "128",
                "-np", "1", "-fa", "on", "-t", "6", "-tb", "6", "--chunks", "8",
                "--no-escape", "--kl-divergence-base", logits]
        args += ["-f", TOOLS / group / "corpus.txt"] if dense else ["--kl-divergence"]
        log = run(f"{group}-{variant}", args)
        row = dict(group=group, variant=variant, **parse_ppl(log, dense))
        results.append(row)
        print(row, flush=True)
        (evidence / "ppl.json").write_text(json.dumps(results, indent=2) + "\n")

    def pack(variant, routers, k, sparse, gains=None):
        target = trial / (variant + ".gguf")
        args = [native / "pack", model, routers, target, str(k), str(sparse)]
        run("pack-" + variant, args + ([gains] if gains else []))
        hashes[variant] = {"bytes": target.stat().st_size, "sha256": sha(target)}
        (evidence / "hashes.json").write_text(json.dumps(hashes, indent=2) + "\n")
        return target

    def capture(folder, weights):
        args = [native / "capture", runtime, weights]
        if folder != teacher:
            folder.mkdir()
            args.append(teacher / "corpus")
        log = run("capture-" + folder.name, args, folder)
        require("OK train=4096 test=1024 FFN=52" in log, "incomplete capture")
        if folder != teacher:
            validate_routes(folder / "routes.csv")
        copy_csv(folder)

    def copy_csv(folder):
        for path in folder.glob("*.csv"):
            shutil.copyfile(path, evidence / (folder.name + "-" + path.name))

    def discard_vectors(folder, kinds):
        for split in ["train", "test"]:
            for kind in kinds:
                for layer in range(52):
                    (folder / split / f"{kind}-{layer}.bin").unlink()

    # Keep the same build for dense, all-experts controls and student.
    for group in CORPORA:
        score(group, "dense", model)
    capture(teacher, model)
    pair = trial / "pair-model"
    run("train-pair", [native / "pair", teacher, pair])
    copy_csv(pair)
    if not pair_only:
        full = trial / "model"
        run("train-fit", [native / "fit", teacher, full, "4", "52"])
        copy_csv(full)
    discard_vectors(teacher, "xy")
    if not pair_only:
        all13 = pack("all13", full, 13, 0)
        score("eval", "all13", all13)
        all13.unlink()
        if extended:
            sparse = pack("top12", full, 12, 52)
            score("eval", "top12", sparse)
            sparse.unlink()
    control = pack("all2", pair, "pair", 0)
    score("eval", "all2", control)
    control.unlink()

    raw = pack("pair", pair, "pair", 52)
    if extended:
        score("eval", "pair", raw)
    original = trial / "pair-z"
    capture(original, raw)
    raw.unlink()
    gains, stable = trial / "gains-pair", trial / "stable-pair"
    run("distill", [native / "distill", teacher, original, gains])
    copy_csv(gains)
    run("stable", [native / "stable", teacher, original, gains, stable])
    copy_csv(stable)
    discard_vectors(original, "z")
    final = pack("pair-stable", pair, "pair", 52, stable)
    for group in CORPORA:
        score(group, "pair-stable", final)
        (trial / (group + ".logits")).unlink()
    propagated = trial / "final-z"
    capture(propagated, final)
    check = trial / "check-propagated"
    run("check", [native / "distill", teacher, propagated, check])
    copy_csv(check)
    discard_vectors(propagated, "z")
    discard_vectors(teacher, "z")
    print("Completed trial. See trial/evidence and trial/pair-stable.gguf", flush=True)


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--prepare-only", action="store_true")
    variants = parser.add_mutually_exclusive_group()
    variants.add_argument("--pair-only", action="store_true", help="skip layout 13")
    variants.add_argument("--extended", action="store_true", help="also score top12 and unadjusted pair")
    args = parser.parse_args()
    work, model = args.work.resolve(), args.model.resolve()
    require(not work.is_relative_to(HERE.parents[3]), "work must be outside the repository")
    docs = prepare(work, model)
    if not args.prepare_only:
        replay(work, model, docs, args.pair_only, args.extended)


if __name__ == "__main__":
    main()
