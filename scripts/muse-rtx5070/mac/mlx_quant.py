"""Quantize the Meta BF16 text tower directly, by shard. Never alter the source."""
import collections
import hashlib
import json
from pathlib import Path
import shutil
import sys

ORIGINAL = "4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa"
TEXT = "model.language_model."


def target(key):
    if key == "lm_head.weight":
        return "language_model." + key
    if key.startswith(TEXT):
        return "language_model.model." + key[len(TEXT):]
    return None


def params(profile, key):
    if profile == "mix":
        # Keep attention, both ends of the residual stream and output at 4b.
        if ".mlp." not in key or int(key.split(".layers.")[1].split(".")[0]) not in range(4, 48):
            return 4
        return 3 if ".down_proj." in key else 2
    return int(profile)


def quant(bits):
    return dict(bits=bits, group_size=64, mode="affine")


def hash_file(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def convert(source, template, metadata, profiles):
    import mlx.core as mx
    desc = json.loads(metadata.read_text())
    if desc["sha"] != ORIGINAL or desc["id"] != "meta-models/Muse-Glimmer-1.5-30B":
        raise ValueError("wrong source revision")
    expected = {f["rfilename"]: f for f in desc["siblings"]}
    index = json.loads((source / "model.safetensors.index.json").read_text())["weight_map"]
    inventory = json.loads((template / "model.safetensors.index.json").read_text())["weight_map"]
    keys = {k for k in inventory if k.startswith("language_model.")}
    names = sorted({index[k] for k in index if target(k)})
    if len(names) != 12:
        raise ValueError("missing shards")
    config = json.loads((template / "config.json").read_text())
    original = json.loads((source / "config.json").read_text())
    for key in ("hidden_size", "num_hidden_layers", "num_key_value_heads", "vocab_size", "layer_types"):
        if config["text_config"][key] != original["text_config"][key]:
            raise ValueError(key)
    products = {}
    for p in profiles:
        dest = Path("m" + p)
        dest.mkdir()
        products[p] = dict(weights={}, bytes=0, files={}, types=collections.Counter(), overrides={})
    for i, name in enumerate(names):
        path = source / name
        info = expected[name]
        if path.stat().st_size != info["size"] or hash_file(path) != info["lfs"]["sha256"]:
            raise ValueError("source hash mismatch")
        part = mx.load(str(path))
        for p in profiles:
            out = products[p]
            shard = {}
            for key, tensor in part.items():
                new = target(key)
                if new is None:
                    continue
                if tensor.ndim == 1:
                    shard[new] = tensor
                    continue
                if tensor.dtype != mx.bfloat16 or tensor.ndim != 2 or tensor.shape[1] % 64:
                    raise ValueError("expected BF16 matrix " + key)
                bits = params(p, new)
                out["types"][bits] += 1
                prefix = new.removesuffix(".weight")
                if p == "mix" and bits != 4:
                    out["overrides"][prefix.removeprefix("language_model.")] = quant(bits)
                packed = mx.quantize(tensor, **quant(bits))
                mx.eval(*packed)
                for field, a in zip(("weight", "scales", "biases"), packed, strict=True):
                    shard[prefix + "." + field] = a
            if set(shard) - keys or set(shard) & set(out["weights"]):
                raise ValueError("unexpected tensor names")
            dest = Path("m" + p) / name
            mx.save_safetensors(str(dest), shard, metadata={"format": "mlx"})
            out["files"][name] = dict(sha256=hash_file(dest), bytes=dest.stat().st_size)
            out["weights"].update({k: name for k in shard})
            out["bytes"] += sum(a.nbytes for a in shard.values())
            del shard
            mx.clear_cache()
        del part
        print(i + 1, "of", len(names), "peak", mx.get_peak_memory(), flush=True)
    for p, out in products.items():
        folder = Path("m" + p)
        if set(out["weights"]) != keys:
            raise ValueError("incomplete text tower")
        q = quant(4 if p == "mix" else int(p))
        q.update(out.pop("overrides"))
        config.update(quantization=q, quantization_config=q)
        (folder / "config.json").write_text(json.dumps(config, indent=2) + "\n")
        for name in ["generation_config.json", "tokenizer.json", "tokenizer_config.json", "chat_template.jinja"]:
            shutil.copyfile(template / name, folder / name)
        idx = dict(metadata=dict(total_size=out["bytes"]), weight_map=out.pop("weights"))
        (folder / "model.safetensors.index.json").write_text(json.dumps(idx, indent=2, sort_keys=True) + "\n")
        out["index_sha256"] = hash_file(folder / "model.safetensors.index.json")
        out["config_sha256"] = hash_file(folder / "config.json")
    Path("quantization.json").write_text(json.dumps(
        dict(source=ORIGINAL, mlx=mx.__version__, products=products, peak_bytes=mx.get_peak_memory()),
        indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    selections = sys.argv[1:] or ["2", "3", "mix"]
    if not set(selections) <= {"2", "3", "mix", "4"}:
        raise ValueError("choose 2, 3, mix, 4")
    convert(Path("bf16"), Path("mmlx"), Path("bf16.json"), selections)
