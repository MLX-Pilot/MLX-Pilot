"""Run local ID parity checks. Never publish jobs.private.jsonl, logs or raw telemetry."""
import argparse
import fcntl
import hashlib
import json
import os
import statistics
import sys
import time
from pathlib import Path

SOURCE = Path(__file__).resolve().parent
sys.path.insert(0, str(SOURCE.parent))
from guarded import guarded
MODES = {"base": [], "fuse": ["--fuse"], "ssd": ["--ssd-embed"], "both": ["--fuse", "--ssd-embed"]}
GENERIC = {
    "id", "input_sha256", "output_sha256", "prompt_tokens", "tokens", "batch",
    "peak_bytes", "ttft_ms", "prefill", "total_ms", "decode", "e2e", "finish"
}
NATIVE = {
    "active_bytes", "affine_matrices", "cache_bytes", "common_prefix", "done",
    "exact", "fuse", "kv_bytes", "load_ms", "offloaded_bytes", "prefill_ms",
    "requested_bytes", "ssd_embed", "projections_per_decode"
}


def require(ok, msg):
    if not ok:
        raise RuntimeError(msg)


def lines(path):
    return list(map(json.loads, path.open()))


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def run_monitored(dest, name, cmd):
    print("Starting", name, time.ctime(), flush=True)
    phase = dest / name
    guarded(phase, cmd)
    info = json.loads((phase / "meta.json").read_text())
    trace = phase / "mem.jsonl"
    samples = lines(trace)
    require(samples, "no resource samples")
    meta = dict(stage=name, **info, samples=len(samples),
                peak_rss_kib=max(s["rss_kib"] for s in samples),
                median_gpu_pct=statistics.median(s["gpu_pct"] for s in samples if s["gpu_pct"] is not None)
                if any(s["gpu_pct"] is not None for s in samples) else None,
                pressure_max=max(s["pressure"] for s in samples),
                swap_delta_mib=round(info["after"]["swap_mib"]-info["before"]["swap_mib"], 2))
    with (dest / "stages.jsonl").open("a") as f:
        print(json.dumps(meta), file=f)
    print(meta, flush=True)
    return meta


def compare(model, binary, dest, plan, batch):
    dest.mkdir()
    data = dest / "private"
    run_monitored(dest, "reference", [
        sys.executable, SOURCE / "reference.py", data, "--model", model, "--batch", str(batch), "--plan", plan
    ])
    rows = lines(data / "reference.jsonl")
    require(all(set(r) == GENERIC for r in rows), "unexpected reference fields")
    with (dest / "output.jsonl").open("x") as result:
        for ref in rows:
            print(json.dumps(dict(ref, variant="mlx-lm")), file=result, flush=True)
        for mode, flags in MODES.items():
            out = dest / (mode + ".jsonl")
            run_monitored(dest, mode, [
                binary, model, data / "jobs.private.jsonl", out, "--batch", str(batch), *flags])
            native = lines(out)
            for a, b in zip(rows, native, strict=True):
                require(set(b) == GENERIC | NATIVE, "unexpected native fields")
                require(a["id"] == b["id"] and a["input_sha256"] == b["input_sha256"], "different input")
                require(b["exact"] == (a["output_sha256"] == b["output_sha256"]), "hash mismatch")
                require(sum(b["affine_matrices"].values()) == 418, "incomplete tower")
                require((b["requested_bytes"] > 0) == ("--ssd-embed" in flags), "disk lookup")
                print(json.dumps(dict(b, variant=mode)), file=result, flush=True)
            print(mode, "exact", sum(r["exact"] for r in native), "/", len(native), flush=True)
    provenance = {
        "binary_sha256": sha(binary), "config_sha256": sha(model / "config.json"), "plan": plan,
        "suite_sha256": sha(SOURCE.parent / "suite.json"), "batch": batch,
        "output_sha256": sha(dest / "output.jsonl"), "stages_sha256": sha(dest / "stages.jsonl")
    }
    (dest / "parity.json").write_text(json.dumps(provenance, indent=2) + "\n")


if __name__ == "__main__":
    os.umask(0o077)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--model", type=Path, required=True)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--dest", type=Path, required=True)
    p.add_argument("--plan", choices=["smoke", "window", "probe", "main"], default="window")
    p.add_argument("--batch", type=int, default=128)
    args = p.parse_args()
    with open(".replay.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        compare(args.model.resolve(), args.binary.resolve(), args.dest.resolve(), args.plan, args.batch)
