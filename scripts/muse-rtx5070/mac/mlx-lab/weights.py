"""Muse MLX traffic model from safetensors headers. No array materialization."""
import collections
import json
from pathlib import Path
import sys


def inventory(folder):
    entries = {}
    for path in sorted(folder.glob("model*.safetensors")):
        with path.open("rb") as f:
            size = int.from_bytes(f.read(8), "little")
            if size > 64 * 2**20:
                raise ValueError("Invalid safetensors header")
            data = json.loads(f.read(size))
        for key, item in data.items():
            if not key.startswith("language_model."):
                continue
            if key in entries:
                raise ValueError("Repeated tensor")
            entries[key] = item
    index = json.loads((folder / "model.safetensors.index.json").read_text())["weight_map"]
    if set(entries) != {k for k in index if k.startswith("language_model.")}:
        raise ValueError("Incomplete text tower")
    byte_counts = collections.Counter()
    by_bits = collections.Counter()
    for key, item in entries.items():
        lo, hi = item["data_offsets"]
        if len(item["shape"]) == 1:
            group = "norm"
        elif ".embed_tokens." in key:
            group = "embedding"
        elif ".lm_head." in key:
            group = "head"
        elif ".mlp." in key:
            group = "ffn"
        elif ".self_attn." in key:
            group = "attention"
        else:
            raise ValueError("Unexpected text matrix")
        if group != "norm" and key.endswith(".weight"):
            prefix = key.removesuffix(".weight")
            scales = entries[prefix + ".scales"]
            biases = entries[prefix + ".biases"]
            bits, rem = divmod(item["shape"][1] * 32, scales["shape"][1] * 64)
            if (rem or bits not in (2, 3, 4) or item["dtype"] != "U32"
                    or scales["dtype"] != "BF16" or biases["dtype"] != "BF16"
                    or scales["shape"] != biases["shape"]):
                raise ValueError("Expected affine BFloat16 group 64")
            by_bits[bits] += 1
        byte_counts[group] += hi - lo
    if sum(by_bits.values()) != 418:
        raise ValueError("Wrong projection count")
    return dict(bytes=byte_counts, affine_matrices=by_bits, text_bytes=sum(byte_counts.values()),
                dense_matrix_bytes=sum(byte_counts[k] for k in ("head", "ffn", "attention")))


if __name__ == "__main__":
    print(json.dumps(inventory(Path(sys.argv[1])), indent=2, sort_keys=True))
