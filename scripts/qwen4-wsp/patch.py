"""Reversible attention edits on the private Strata trunk.

apply BASE WORK PATCH --directions VECTORS --edits 3:0.1,7:-0.25 creates PATCH.
restore BASE WORK PATCH undoes it. apply BASE WORK PATCH replays it without VECTORS.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import stat
import sys

import numpy as np


LAB = Path(__file__).resolve().parents[2] / "output" / "qwen4-wsp"
TRUNK = "trunk40-GSQ-RCO-Q3_K.gguf"
LAYERS = range(3, 36, 4)
Q8 = np.dtype([("scale", "<f2"), ("code", "i1", (32,))])
SIZE = 2048 * (4096 // 32) * Q8.itemsize


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def targets(base, work, patch):
    require(base.is_absolute() and base.is_file(), "BASE must be an absolute file")
    for p in (work, patch):
        require(p.is_relative_to(LAB) and p.parent.resolve(strict=True) == p.parent
                and not p.is_symlink() and ":" not in p.name, f"unsafe laboratory path: {p}")
    require(work.name == TRUNK and patch.suffix == ".npz", "unexpected WORK or PATCH name")
    info = work.stat()
    require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and not work.samefile(base),
            "WORK must be a standalone physical copy")
    require(info.st_size == base.stat().st_size == 16_127_950_144, "unexpected trunk size")
    return info


def layout(base):
    data = Path(os.environ.get("MLX_PILOT_DATA_DIR") or "G:/MLX-Pilot-Local/MLX-Pilot-Data")
    sys.path.insert(0, str(data / "strata/control-v0.2.32/tools"))
    from gguf_reader import GGUFFile
    gguf = GGUFFile(base)
    require(gguf.metadata.get("general.architecture") == "qwen4exp", "unexpected architecture")
    pos = {}
    for layer in LAYERS:
        name = f"blk.{layer}.attn_output.weight"
        t, = [t for t in gguf.tensors if t.name == name]
        require(t.type_name == "Q8_0" and t.shape == [4096, 2048] and t.expected_bytes() == SIZE,
                f"invalid tensor {name}")
        pos[layer] = gguf.data_start + t.offset
    return gguf.data_start, pos


def validate_edits(items):
    edits = {}
    for layer, alpha in items:
        require(type(layer) is int and layer in LAYERS and layer not in edits, "bad or duplicate layer")
        require(type(alpha) in (float, int) and abs(alpha) <= 1, "invalid strength")
        edits[layer] = alpha
    require(edits, "no layers")
    return edits


def project(raw, vector, alpha):
    v = np.asarray(vector, dtype=np.float32)
    require(v.ndim == 1 and np.isfinite(v).all() and abs(np.linalg.norm(v) - 1) < 1e-4,
            "expected a finite unit direction")
    blocks = np.frombuffer(raw, Q8)
    d = blocks["scale"].astype(np.float32)[:, None]
    require(np.isfinite(d).all(), "invalid Q8_0 scales")
    q = blocks["code"]
    w = (q * d).reshape(len(v), -1)
    delta = np.outer(alpha * v, v @ w).reshape(q.shape)
    # Preserve the original fp16 scales. Even a zero edit drifts under full requantization.
    step = np.rint(np.divide(delta, d, out=np.zeros_like(delta), where=d != 0))
    proposal = q + step
    skip = (q == -128) | (q == 127) | (proposal < -128) | (proposal > 127)
    skipped = int(np.count_nonzero(skip & (step != 0)))
    step[skip] = 0
    return step.astype(np.int16), skipped


def reconstruct(raw, step):
    blocks = np.frombuffer(raw, Q8).copy()
    q = blocks["code"]
    require(step.dtype == np.int16 and step.shape == q.shape, "invalid patch shape or type")
    values = q.astype(np.int32) + step
    require(values.min() >= -128 and values.max() <= 127, "patch would overflow Q8_0")
    require(not np.any((step != 0) & ((q == -128) | (q == 127) | (blocks["scale"][:, None] == 0))),
            "patch targets frozen codes")
    q[:] = values
    return blocks.tobytes()


def read_at(f, offset, count):
    f.seek(offset)
    value = f.read(count)
    require(len(value) == count, "truncated trunk")
    return value


def delta_l2(raw, step):
    # A code step has a different physical magnitude in each Q8_0 block.
    scale = np.frombuffer(raw, Q8)["scale"].astype(np.float64)
    squared = np.einsum("ij,ij->i", step, step, dtype=np.int64)
    return float(np.sqrt(np.sum(squared * scale * scale)))


def match_control(base, winner_path, vectors):
    header, offsets = layout(base)
    result = []
    with base.open("rb") as src, np.load(winner_path, allow_pickle=False) as winner:
        report = json.loads(winner["manifest"].item())
        require(sha(read_at(src, 0, header)) == report["header_sha256"], "wrong control base")
        validate_edits((r["layer"], r["alpha"]) for r in report["layers"])
        for r in report["layers"]:
            layer = r["layer"]
            key = f"L{layer}"
            raw = read_at(src, offsets[layer], SIZE)
            step = winner[key]
            require(sha(raw) == r["before_sha256"] and sha(reconstruct(raw, step)) == r["after_sha256"],
                    f"wrong control target {key}")
            target = delta_l2(raw, step)
            require(target == r["delta_l2"] and target > 0, f"invalid target norm {key}")
            v = vectors[key]
            require(v.shape == (2048,) and v.dtype.kind == "f", f"invalid control vector {key}")
            sign = -1.0 if r["alpha"] < 0 else 1.0
            lo, hi = 0.0, 1.0
            best = (float("inf"), 0.0, 0.0)
            for i in range(18):
                a = hi if i == 0 else (lo + hi) / 2
                measured = delta_l2(raw, project(raw, v, sign * a)[0])
                # Saturation can make the norm locally non-monotone. Keep the closest trial.
                best = min(best, (abs(measured - target), sign * a, measured))
                if best[0] <= target * 0.01:
                    break
                if i == 0:
                    continue
                if measured < target:
                    lo = a
                else:
                    hi = a
            error, alpha, measured = best
            require(measured > 0, f"ineffective control {key}")
            if error > target * 0.01:
                print(f"{key}: control alpha={alpha} L2={measured} target={target}, outside 1%", file=sys.stderr)
            result.append((layer, alpha))
    return result


def prepare(src, dst, header, offsets, action, archive, edits):
    source = read_at(src, 0, header)
    require(read_at(dst, 0, header) == source, "header mismatch")
    report = {"version": 1, "header_sha256": sha(source), "layers": []}
    if edits is None:
        saved = json.loads(archive["manifest"].item())
        edits = validate_edits((r["layer"], r["alpha"]) for r in saved["layers"])
        prior = {r["layer"]: r for r in saved["layers"]}
    changes, arrays = [], {}
    for layer, offset in offsets.items():
        raw = read_at(src, offset, SIZE)
        current = read_at(dst, offset, SIZE)
        if layer not in edits:
            require(current == raw, f"unexpected previous edit at layer {layer}")
            continue
        alpha = edits[layer]
        key = f"L{layer}"
        if "manifest" in archive:
            step, skipped = archive[key], prior[layer]["skipped"]
        else:
            vector = archive[key]
            require(vector.shape == (2048,) and vector.dtype.kind == "f", f"invalid vector {key}")
            step, skipped = project(raw, vector, alpha)
        modified = reconstruct(raw, step)
        changed = int(np.count_nonzero(step))
        require((alpha == 0) == (changed == 0), f"ineffective or inconsistent edit {key}")
        report["layers"].append(dict(layer=layer, alpha=alpha, changed=changed, skipped=skipped,
                                     delta_l2=delta_l2(raw, step),
                                     before_sha256=sha(raw), after_sha256=sha(modified)))
        before, after = (raw, modified) if action == "apply" else (modified, raw)
        require(current == before, f"WORK hash mismatch for {key}")
        changes.append((offset, before, after))
        arrays[key] = step
    if "manifest" in archive:
        require(report == saved, "patch integrity check failed")
    return report, changes, arrays


def commit(dst, changes):
    def write(column):
        for entry in changes:
            if entry[1] != entry[2]:
                dst.seek(entry[0])
                require(dst.write(entry[column]) == len(entry[column]), "short write")
        dst.flush()
        os.fsync(dst.fileno())
        for entry in changes:
            require(read_at(dst, entry[0], len(entry[column])) == entry[column], "readback mismatch")

    try:
        write(2)
    except BaseException:
        write(1)
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["apply", "restore"])
    for name in ("base", "work", "patch"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--directions", type=Path)
    parser.add_argument("--edits")
    args = parser.parse_args()
    info = targets(args.base, args.work, args.patch)
    edits = None
    if args.directions is not None or args.edits is not None:
        require(args.action == "apply" and args.directions and args.edits, "use both apply options")
        fields = [term.split(":") for term in args.edits.split(",")]
        edits = validate_edits((int(layer), float(alpha)) for layer, alpha in fields)
    header, offsets = layout(args.base)
    with args.base.open("rb") as src, args.work.open("r+b") as dst:
        actual = os.fstat(dst.fileno())
        require(os.path.samestat(info, actual) and actual.st_nlink == 1, "WORK changed")
        with np.load(args.directions or args.patch, allow_pickle=False) as archive:
            require(("manifest" in archive) == (edits is None), "expected directions or saved patch")
            report, changes, arrays = prepare(src, dst, header, offsets, args.action, archive, edits)
        if edits is not None:
            with args.patch.open("xb") as f:
                np.savez_compressed(f, manifest=json.dumps(report), **arrays)
                f.flush()
                os.fsync(f.fileno())
        commit(dst, changes)
    print(json.dumps({"action": args.action, **report}))


if __name__ == "__main__":
    main()
