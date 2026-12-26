"""Extract only the native MTP head and verify compatibility with the MLX text target.

No Hub code, tokenizer or vision weights from the donor. Never write into a
checkpoint. Fetch separately from measurement and link into a new directory.
"""
import argparse
import concurrent.futures
import hashlib
import json
import math
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

REV = "95e250a45e26d247056b33964ccea908bc3ac1cf"
REPO = "mlx-community/Qwen4-35B-A3B-oQ3e-mtp"
TARGET = "mlx-community/Qwen4-35B-A3B-3bit-text"
TARGET_REV = "4516e87f30a760cf71d80a71b3f36fbdd866242a"
INDEX = "model.safetensors.index.json"
MODEL = "model-mtp.safetensors"
CONFIG = "config.json"
MODEL_HASH = "0a0e48d9cbc4a9b28d08381cf939d18030d653272a3539294a1ab42103b65110"
PROOF_HASH = "5d4d187424f9bf7fd59a578b916406c77bc4bba4943b7c4b958618c313d979a3"
OVERLAY = {
    CONFIG: "5b1f658e369591110209610cf3197b926211af97f5e7a2d7377f27e98778d4d2",
    INDEX: "41bf4909ca20ac53257c2afe4011f47e31d1ff3d3406c1c20012b25463f6d4e1",
}
ADAPTER = "a6c5f4179617501583cce4d15c93ef0b30fbf71d61a77e5493f7a456c084f310"
DONOR = {
    CONFIG: "8bba34b6e1de72d0c1f3bf350d4e24379e9443bf75c03e3ffcc641d2d8973fc4",
    INDEX: "f9ee3f3968bc95d3b30fe86ea11dc5434c5214643f1c67db0cdbe386751df7fe",
}
BASE = {
    CONFIG: "e7551a460f9366fbd5d82979ee526b128f782df7a529d1da90e1f0d0dc4fe649",
    INDEX: "402330fa301d03cff0964b2eec05c3fadabc6596a97a5cbed7ee0f62c7f8eca5",
}
HEADERS = {  # incl. little-endian 8-byte length
    3: (176537, 5006826041, "f4ff3dfe7adc4c83050c3f6ff6456cbebf9084e52ef5280f26108323179d71e1"),
    4: (194181, 5060956511, "9a6e486c3d31644d38ff44559df699847c96f8b59660bac8928dbbc310b32bfe"),
    7: (1951, 687867807, "27868b9de9169b08f22ca54d5b5ac3d5ca767c337c6ba5112ba4ddbdeb31bd60"),
}
ANCHORS = [f"model.layers.{i}.attn_hyper_connection.hc_norm.weight" for i in range(40)]
BYTES = 485_256_832


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def read_json(path, expected):
    require(digest(path) == expected, "bad hash: " + path.name)
    return json.loads(path.read_bytes())


def filename(i):
    return f"model-{i:05}-of-00007.safetensors"


def download(name, dest, span=None):
    args = [
        "curl", "-q", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
        "--connect-timeout", "20", "--max-time", "180", "--retry", "3",
        "--output", str(dest), "-w", "%{http_code}:%header{content-range}",
    ]
    if span is not None:
        lo, hi, size = span
        args += ["--range", f"{lo}-{hi-1}", "--max-filesize", str(max(8192, hi-lo))]
    else:
        args += ["--max-filesize", "500000"]
    status = subprocess.check_output([*args, f"https://huggingface.co/{REPO}/resolve/{REV}/{name}"],
                                     text=True).strip()
    if span:
        require(status == f"206:bytes {lo}-{hi-1}/{size}" and dest.stat().st_size == hi-lo,
                "unexpected range for " + name)
    else:
        require(status.startswith("200:"), "unexpected HTTP status")


def header(path):
    with path.open("rb") as f:
        n = int.from_bytes(f.read(8), "little")
        require(0 < n < 10_000_000, "bad header length")
        return 8+n, json.loads(f.read(n))


def metadata(cache, remote):
    for name in DONOR:
        if remote:
            download(name, cache / name)
    cfg = read_json(cache / CONFIG, DONOR[CONFIG])
    idx = read_json(cache / INDEX, DONOR[INDEX])["weight_map"]
    q = {k: v for k, v in cfg["quantization"].items() if k.startswith("mtp.")}
    require(len(q) == 22, "unexpected quantization table")
    selected = {k for k in idx if k.startswith("mtp.")}
    require(len(selected) == 76, "unexpected MTP tensors")
    selected.update("language_model." + k for k in ANCHORS)
    spec, slices = {}, {}
    for i, (length, size, expected) in HEADERS.items():
        name = filename(i)
        path = cache / f"{i}.header"
        if remote:
            download(name, path, (0, length, size))
        require(digest(path) == expected, "unpinned header")
        start, data = header(path)
        require(start == length, "bad header size")
        for key in sorted(selected.intersection(data)):
            require(key not in spec and idx[key] == name, "shard mismatch")
            info = data[key]
            lo, hi = info["data_offsets"]
            width = {"U32": 4, "BF16": 2}[info["dtype"]]
            require(0 <= lo < hi <= size-start and math.prod(info["shape"]) * width == hi-lo,
                    "invalid tensor offsets")
            spec[key] = info
            slices[key] = (i, lo+start, hi+start)
    require(spec.keys() == selected, "incomplete set")
    for key, quant in q.items():
        require(quant["mode"] == "affine" and quant["bits"] in (4, 8), "unexpected scheme")
        w, s, b = [spec[key + "." + suffix] for suffix in ("weight", "scales", "biases")]
        length = w["shape"][-1] * 32 // quant["bits"]
        require(w["dtype"] == "U32" and s["dtype"] == b["dtype"] == "BF16" and
                length % quant["group_size"] == 0 and
                s["shape"] == b["shape"] == [*w["shape"][:-1], length // quant["group_size"]],
                "incompatible affine shapes")
    return cfg, q, spec, slices


def model_header(spec, q):
    entries = {}
    count = total = 0
    for name, info in sorted(spec.items()):
        if not name.startswith("mtp."):
            continue
        lo, hi = info["data_offsets"]
        entries[name] = dict(dtype=info["dtype"], shape=info["shape"],
                             data_offsets=[total, total + hi-lo])
        total += hi-lo
        if name.endswith(".weight"):
            count += math.prod(info["shape"]) * (32 // q[name[:-7]]["bits"] if info["dtype"] == "U32" else 1)
    require(total == BYTES, "wrong MTP payload length")
    encoded = json.dumps(entries, separators=(",", ":")).encode()
    encoded += b" " * (-len(encoded) % 8)
    return len(encoded).to_bytes(8, "little") + encoded, entries, count


def direct_gamma(raw):
    """BF16(1 + residual) for matching MLX-LM's direct RMSNorm format."""
    result = bytearray()
    for (word,) in struct.iter_unpack("<H", raw):
        value = struct.unpack("<f", struct.pack("<I", word << 16))[0]
        require(math.isfinite(value), "invalid RMSNorm weight")
        single = struct.unpack("<I", struct.pack("<f", 1.0 + value))[0]
        # FP32 to BF16, round to nearest, ties to even.
        result.extend(struct.pack("<H", (single + 0x7fff + ((single >> 16) & 1)) >> 16))
    return bytes(result)


def fetch(cache):
    cache.mkdir()
    _, q, spec, slices = metadata(cache, True)
    encoded, entries, params = model_header(spec, q)
    output = cache / MODEL
    evidence = {}
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        def pull(key):
            i, lo, hi = slices[key]
            path = Path(tmp) / key
            download(filename(i), path, (lo, hi, HEADERS[i][1]))
            return key, digest(path)

        with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
            results = dict(pool.map(pull, sorted(slices)))
        with output.open("xb") as f:
            f.write(encoded)
            for key in entries:
                with (Path(tmp) / key).open("rb") as data:
                    shutil.copyfileobj(data, f)
        evidence["anchors"] = {k: results["language_model." + k] for k in ANCHORS}
        evidence["anchors_as_gamma"] = {
            k: hashlib.sha256(direct_gamma((Path(tmp) / ("language_model." + k)).read_bytes())).hexdigest()
            for k in ANCHORS
        }
        evidence["tensor_sha256"] = {k: results[k] for k in entries}
    got = digest(output)
    require(got == MODEL_HASH, "head digest mismatch")
    evidence.update(repo=REPO, revision=REV, source_headers={i: v[2] for i, v in HEADERS.items()},
                    payload_bytes=BYTES, model_sha256=got, tensors=len(entries), parameters=params)
    (cache / "proof.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    require(digest(cache / "proof.json") == PROOF_HASH, "proof digest mismatch")
    print("Extracted", got, params, flush=True)


def normalize(cfg):
    text = cfg["text_config"].copy()
    rope = text["rope_parameters"].copy()
    if "type" in rope:
        require("rope_type" not in rope, "ambiguous rope type")
        rope["rope_type"] = rope.pop("type")
    text["rope_parameters"] = rope
    return text


def match_anchors(weights, index, anchors):
    observed = {}
    for shard in set(index["weight_map"][k] for k in ANCHORS):
        start, data = header(weights / shard)
        with (weights / shard).open("rb") as f:
            for key in ANCHORS:
                if index["weight_map"][key] != shard:
                    continue
                info = data[key]
                lo, hi = info["data_offsets"]
                require(info["shape"] == [8192] and info["dtype"] == "BF16" and hi-lo == 16384,
                        "bad RMSNorm anchor")
                f.seek(start + lo)
                observed[key] = hashlib.sha256(f.read(hi-lo)).hexdigest()
    require(observed == anchors, "RMSNorm mismatch between variants")


def link(weights, cache, dest):
    """Use the target's existing tokenizer, template, PLE tables and backbone."""
    cfg = read_json(weights / CONFIG, BASE[CONFIG])
    idx = read_json(weights / INDEX, BASE[INDEX])
    donor, q, spec, _ = metadata(cache, False)
    encoded, names, params = model_header(spec, q)
    require(normalize(cfg) == normalize(donor), "incompatible text configs")
    require(not any(k.startswith("mtp.") for k in idx["weight_map"]), "existing MTP")
    require(digest(cache / MODEL) == MODEL_HASH, "head digest mismatch")
    with (cache / MODEL).open("rb") as f:
        require(f.read(len(encoded)) == encoded, "incompatible layout")
    evidence = read_json(cache / "proof.json", PROOF_HASH)
    match_anchors(weights, idx, evidence["anchors_as_gamma"])
    dest.mkdir()
    for key in ("quantization", "quantization_config"):
        cfg[key].update(q)
    idx["metadata"]["total_size"] += BYTES
    idx["metadata"]["total_parameters"] += params
    idx["weight_map"].update({k: MODEL for k in names})
    for name, data in ((INDEX, idx), (CONFIG, cfg)):
        (dest / name).write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
        require(digest(dest / name) == OVERLAY[name], "overlay hash mismatch")
    files = set(idx["weight_map"].values()) - {MODEL}
    require(files == {f"model-{i:05}-of-00005.safetensors" for i in range(1, 6)},
            "unexpected backbone files")
    for name in files:
        (dest / name).symlink_to((weights / name).resolve(strict=True))
    (dest / MODEL).symlink_to((cache / MODEL).resolve(strict=True))
    for name in ("chat_template.jinja", "tokenizer.json", "tokenizer_config.json", "merges.txt",
                 "vocab.json", "generation_config.json"):
        shutil.copyfile(weights / name, dest / name)
    print(json.dumps(dict(base=TARGET, revision=TARGET_REV, mtp_tensors=len(names), matching_direct_gamma_norms=40,
                          config_sha256=digest(dest / CONFIG), index_sha256=digest(dest / INDEX))))


def preserve_residuals(original):
    """Apply MLX-LM layout conversion only to the MLX-LM part of the checkpoint."""
    def convert(model, weights):
        if not any(k.startswith("model.layers.") for k in weights):
            return original(model, weights)
        # oMLX subtracts 1 from *all* RMSNorms of MLX-LM checkpoints.
        # The MTP donor is already in the residual convention.
        head = {k: v for k, v in weights.items() if k.startswith("mtp.")}
        require(len(head) == 76, "unexpected MTP layout at conversion")
        base = original(model, {k: v for k, v in weights.items() if k not in head})
        require(head.keys().isdisjoint(base), "MTP key collision")
        base.update(head)
        print("Q4_MTP preserved_residuals", len(head), file=sys.stderr, flush=True)
        return base

    return convert


def register(weights):
    """The pinned overlay requires two distinct RMSNorm conventions."""
    for name, sha in OVERLAY.items():
        require(digest(weights / name) == sha, "expected derived overlay")
    require(digest(weights / MODEL) == MODEL_HASH, "MTP head digest mismatch")
    from omlx.patches.mlx_vlm_qwen4_exp_compat import apply_mlx_vlm_qwen4_exp_compat_patch

    apply_mlx_vlm_qwen4_exp_compat_patch()
    from mlx_vlm.models.qwen4_exp import qwen4_exp as adapter

    require(digest(Path(adapter.__file__)) == ADAPTER, "unexpected Qwen4 adapter")
    adapter._from_mlx_lm_layout = preserve_residuals(adapter._from_mlx_lm_layout)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    get = sub.add_parser("fetch")
    get.add_argument("cache", type=Path)
    join = sub.add_parser("link")
    join.add_argument("weights", type=Path)
    join.add_argument("cache", type=Path)
    join.add_argument("dest", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    if args.action == "fetch":
        fetch(args.cache)
    else:
        link(args.weights, args.cache, args.dest)
