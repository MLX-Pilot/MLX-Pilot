"""Pack fixture hashes or verify the public, real-model comparison. No MLX required."""
import argparse
import hashlib
import itertools
import json
import re
from pathlib import Path

from compare import GENERIC, MODES, NATIVE, lines, require, sha

BATCHES = [1, 6, 16, 128]
BITS = ["2", "3", "4", "mixed"]
LENGTHS = [1, 7, 8, 9, 10, 14, 24, 42]


def fingerprint(data, key):
    return hashlib.sha256(b"".join(bytes.fromhex(row[key]) for row in data)).hexdigest()


def pack(lab, dest):
    records = []
    for batch, bits in itertools.product(BATCHES, BITS):
        src = lab / f"fixture-b{batch}" / bits
        ref = lines(src / "reference.jsonl")
        require([r["prompt_tokens"] for r in ref] == LENGTHS, "wrong fixture jobs")
        for mode in MODES:
            rows = lines(src / f"{mode}.jsonl")
            require(len(rows) == len(ref), "truncated results")
            for a, b in zip(ref, rows, strict=True):
                require(a["input_sha256"] == b["input_sha256"] and
                        a["output_sha256"] == b["output_sha256"] and
                        b["batch"] == batch and b["common_prefix"] == 12 and
                        b["exact"] and b["tokens"] == 12, "parity failure")
            records.append(dict(batch=batch, bits=bits, variant=mode,
                                affine_matrices=rows[0]["affine_matrices"],
                                projections_per_decode=rows[0]["projections_per_decode"],
                                n=len(rows), tokens=sum(r["tokens"] for r in rows),
                                exact=sum(r["exact"] for r in rows),
                                inputs=fingerprint(ref, "input_sha256"),
                                reference=fingerprint(ref, "output_sha256"),
                                native=fingerprint(rows, "output_sha256")))
    standalone = lines(lab / "sanitized-standalone.jsonl")
    require(len(standalone) == 8 and all(r["exact"] for r in standalone)
            and fingerprint(standalone, "output_sha256") == records[-1]["reference"], "env-isolated run")
    path = dest / "fixture.jsonl"
    path.write_text("".join(json.dumps(r, sort_keys=True) + "\n" for r in records))
    artifacts = ["muse-fixture", "muse-native", "lib/libmlx.dylib", "lib/libjaccl.dylib", "lib/mlx.metallib"]
    proof = dict(sha256={name: sha(lab / name) for name in artifacts}, fixture_sha256=sha(path),
                 prompt_lengths=LENGTHS, standalone_sequences=len(standalone),
                 standalone_outputs=fingerprint(standalone, "output_sha256"))
    (dest / "build.json").write_text(json.dumps(proof, indent=2) + "\n")


def telemetry(lab, dest):
    report = {}
    for stage in lines(lab / "stages.jsonl"):
        name = stage["stage"]
        require(name in ["reference", *MODES], "unknown stage")
        data = lines(lab / name / "mem.jsonl")
        require(len(data) == stage["samples"], "missing memory samples")
        report[name] = dict(
            peak_global_gpu_bytes=max(s["gpu_used_bytes"] for s in data),
            peak_wired_bytes=max(s["wired_pages"] * s["page_size_bytes"] for s in data),
            peak_compressor_pages=max(s["compressor_pages"] for s in data),
            delta_swapout_pages=data[-1]["swapouts"] - data[0]["swapouts"],
            initial_samples=[{k: r[k] for k in ["gpu_used_bytes", "rss_kib", "pressure", "wired_pages",
                                                 "page_size_bytes", "compressor_pages"]} for r in data[:8]],
        )
    (dest / "telemetry.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")


def verify(dest, real):
    proof = json.loads((dest / "build.json").read_text())
    path = dest / "fixture.jsonl"
    require(sha(path) == proof["fixture_sha256"], "fixture file changed")
    rows = lines(path)
    for (n, bits, mode), r in zip(itertools.product(BATCHES, BITS, MODES), rows, strict=True):
        require((n, bits, mode) == (r["batch"], r["bits"], r["variant"]), "missing fixture variant")
        require(r["reference"] == r["native"] and r["n"] == r["exact"] == 8
                and r["tokens"] == 96, "fixture parity")
    print("Fixture checks", len(rows), "sequences", sum(r["n"] for r in rows))
    if not real:
        return
    parity = json.loads((dest / "parity.json").read_text())
    require(parity["binary_sha256"] == proof["sha256"]["muse-native"], "different binary")
    for key in ["output", "stages"]:
        require(sha(dest / (key + ".jsonl")) == parity[key + "_sha256"], "wrong artifact hash")
    stages = lines(dest / "stages.jsonl")
    require([s["stage"] for s in stages] == ["reference", *MODES] and
            all(s["exit"] == s["watch_exit"] == 0 and s["pressure_max"] < 4 for s in stages),
            "failed process")
    stats = json.loads((dest / "telemetry.json").read_text())
    for stage in stages:
        entry = stats[stage["stage"]]
        require(len(entry["initial_samples"]) == min(8, stage["samples"]), "startup sample count")
        require(all(r["gpu_used_bytes"] <= entry["peak_global_gpu_bytes"] and
                    r["rss_kib"] <= stage["peak_rss_kib"] for r in entry["initial_samples"]),
                "invalid memory peaks")
    jobs = lines(dest / "output.jsonl")
    expected = {}
    for row in jobs:
        kind = row["variant"]
        require(set(row) == (GENERIC if kind == "mlx-lm" else GENERIC | NATIVE) | {"variant"},
                "bad keys")
        require(row["total_ms"] >= row["ttft_ms"] > 0 and row["tokens"] > 0 and
                all(re.fullmatch("[0-9a-f]{64}", row[k]) for k in ("input_sha256", "output_sha256")),
                "bad times or hashes")
        if kind == "mlx-lm":
            expected[row["id"]] = row
            continue
        target = expected[row["id"]]
        require(kind in MODES and row["input_sha256"] == target["input_sha256"]
                and row["exact"] == (row["output_sha256"] == target["output_sha256"])
                and row["common_prefix"] <= min(row["tokens"], target["tokens"]), "wrong parity")
    for mode in ("mlx-lm", *MODES):
        require([r["id"] for r in jobs if r["variant"] == mode] == list(expected), "bad order")
    require(len(expected) > 0, "no real jobs")
    print("Full-size model checks", len(jobs))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("--pack", type=Path)
    p.add_argument("--real", action="store_true")
    p.add_argument("--telemetry", type=Path)
    args = p.parse_args()
    if args.pack:
        pack(args.pack, args.dest)
    if args.telemetry:
        telemetry(args.telemetry, args.dest)
    verify(args.dest, args.real)
