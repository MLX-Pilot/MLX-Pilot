"""Offline analysis only. Pack repeated matvec fields once per case, preserving times."""
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import re
from statistics import median
import sys


def require(valid, message):
    if not valid:
        raise ValueError(message)


def lines(path):
    return [json.loads(line) for line in Path(path).read_text().splitlines()]


def pack(path):
    source = Path(path)
    require(re.fullmatch(r"[a-z0-9-]+", source.stem), "invalid run ID")
    log = source.with_suffix(".log").read_text()
    require("backend: MTL0" in log, "expected MTL0")
    kernels = re.findall(r"loaded (kernel_mul_mv_[a-zA-Z0-9_=]+)", log)
    groups = {}
    for record in lines(path):
        elapsed, run = record.pop("graph_s"), record.pop("run")
        dtype, batch = record["type"], record["batch"]
        key = (dtype, record["cols"], batch)
        require(record["cols"] * record["rows"] == 6656 * 19968, "unexpected shape")
        require(record["copies"] == 4 and record["sample_rows"] == 64, "unexpected sampling")
        require(0 <= record["relative_l2"] < 0.01, "validation failed")
        require(elapsed > 0 and math.isfinite(elapsed), "bad timer")
        first, times = groups.setdefault(key, (record, []))
        require(first == record and run == len(times) + 1, "metadata drift or missing trial")
        times.append(elapsed)
    expected = {(t, c, b) for t in ("iq2_s", "iq2_xxs", "iq3_s", "iq3_xxs", "q3_K", "q4_K")
                for c in (6656, 19968) for b in (1, 4)}
    require(groups.keys() == expected, "incomplete case list")
    for (dtype, _, batch), (first, times) in groups.items():
        require(len(times) == 11, "expected 11 trial times")
        prefix = "kernel_mul_mv_" + ("mma_" if batch == 4 else "") + dtype + "_f32_"
        matches = [kernel for kernel in kernels if kernel.startswith(prefix)]
        require(len(matches) == 1, "missing or ambiguous kernel")
        yield dict(series=source.stem, kernel=matches[0], **first, graph_s=times)


def verify(folder):
    """Expand each series in memory, matching matvec.cpp's exact printf precision."""
    manifest = json.loads((folder / "provenance.json").read_text())
    template = (
        '{{"type":"{type}","tensor_index":{tensor_index},"cols":{cols},"rows":{rows},'
        '"batch":{batch},"copies":{copies},"bytes_per_matrix":{bytes_per_matrix},'
        '"run":{run},"graph_s":{elapsed:.9f},"sample_rows":{sample_rows},'
        '"relative_l2":{relative_l2:.8g},"max_abs":{max_abs:.8g},'
        '"pressure_before":{pressure_before},"pressure_after":{pressure_after}}}\n'
    )
    for label in ("clean", "screen"):
        hashes = defaultdict(hashlib.sha256)
        for case in lines(folder / f"matvec-{label}.jsonl"):
            for run, elapsed in enumerate(case["graph_s"], 1):
                raw = template.format(run=run, elapsed=elapsed, **case).encode("ascii")
                hashes[case["series"]].update(raw)
        require(hashes.keys() == manifest[label].keys(), "unexpected series")
        for name, digest in hashes.items():
            require(digest.hexdigest() == manifest[label][name]["raw_jsonl_sha256"],
                    f"raw SHA-256 mismatch in {name}")
    require(summary(folder) == json.loads((folder / "summary.json").read_text()),
            "summary mismatch")


def stats(values):
    return {name: round(fn(values), 6) for name, fn in
            (("min", min), ("median", median), ("max", max))}


def stream(path):
    readings = defaultdict(list)
    data = lines(path)
    require(len(data) == 60, "incomplete stream")
    for i, row in enumerate(data):
        jobs = (1, 4, 10, 0)[(i % 4 + i // 4 + 3) % 4]
        require(row["jobs"] == jobs and row["run"] == i // 4 + 1 and
                row["order"] == i % 4 + 1, "unexpected stream order")
        require(row["input_bytes"] == 512 << 20 and row["checked_blocks"] == 16384,
                "incomplete reduction")
        name = f"neon_{jobs}" if jobs else "metal_wall"
        readings[name].append(row["input_bytes"] / row["wall_s"] / 1e9)
        if not jobs:
            readings["metal_gpu"].append(row["input_bytes"] / row["gpu_s"] / 1e9)
    return {key: stats(values) for key, values in readings.items()}


def summary(folder):
    streams = {path.stem: stream(path) for path in sorted(folder.glob("stream*.jsonl"))}
    measures = {}
    for path in sorted(folder.glob("matvec*.jsonl")):
        for r in lines(path):
            key = (r["series"], r["type"], r["cols"], r["batch"])
            require(key not in measures, "duplicate case")
            require(len(r["graph_s"]) == 11, "incomplete case")
            values = [s * 1000 / r["copies"] for s in r["graph_s"]]
            measures[key] = dict(ms=stats(values), relative_l2=r["relative_l2"],
                                 gb_s=r["bytes_per_matrix"] / median(values) / 1e6)
    dense = {}
    for path in sorted(folder.glob("inventory-*.json")):
        data = json.loads(path.read_text())
        active = [r for r in data["groups"] if r["group"] not in {"embedding", "norm"}]
        ffn = [r for r in active if r["group"].startswith("ffn_")]
        require(sum(r["tensors"] for r in ffn) == 156, "unexpected FFN count")
        size = sum(r["bytes"] for r in active)
        require(size == data["dense_matrix_bytes"], "matrix sum mismatch")
        dense[path.stem] = dict(bits_per_weight=8 * size / data["dense_matrix_params"],
                                ffn_bytes=sum(r["bytes"] for r in ffn),
                                ideal_single_scan_tps_120_GB_s=120e9 / size)
        # Only project timings for the two source GGUF, never extrapolate to
        # a format or a model whose quantized bytes were not tested.
        if path.stem in {"inventory-UD-IQ2_XXS", "inventory-UD-Q4_K_XL"}:
            weighted = {}
            for series in sorted({key[0] for key in measures if key[0].startswith("clean-")}):
                elapsed = 0
                for r in ffn:
                    dtype = r["type"][:-1].lower() + "K" if r["type"].endswith("_K") else r["type"].lower()
                    cols = 19968 if r["group"] == "ffn_down" else 6656
                    elapsed += r["tensors"] * measures[series, dtype, cols, 1]["ms"]["median"]
                weighted[series] = round(elapsed, 4)
            dense[path.stem]["sum_of_amortized_ffn_medians_ms"] = weighted
    clean = []
    for (series, dtype, cols, batch), result in sorted(measures.items()):
        if series.startswith("clean-"):
            clean.append(dict(series=series, type=dtype, cols=cols, batch=batch, **result))
    return dict(stream_GB_s=streams, matrix_estimates=dense, clean_matvec=clean,
                total_matvec_graphs=len(measures) * 11,
                worst_sampled_relative_l2=max(v["relative_l2"] for v in measures.values()))


if __name__ == "__main__":
    if sys.argv[1:2] == ["pack"] and len(sys.argv) > 2:
        for arg in sys.argv[2:]:
            for case in pack(arg):
                print(json.dumps(case, separators=(",", ":"), allow_nan=False))
    elif len(sys.argv) == 3 and sys.argv[1] == "summary":
        print(json.dumps(summary(Path(sys.argv[2])), indent=2, allow_nan=False))
    elif len(sys.argv) == 3 and sys.argv[1] == "verify":
        verify(Path(sys.argv[2]))
        print("Raw SHA-256 digests and summary verified.")
    else:
        sys.exit("usage: analyze.py pack RUN.jsonl [...] | summary DIRECTORY | verify DIRECTORY")
