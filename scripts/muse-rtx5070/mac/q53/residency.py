"""Exact tensor payloads for verified Qwen4 MLX text shards. No device allocation."""
import argparse
from collections import Counter
import json
from pathlib import Path


def inspect(folder, *, for_plan=False):
    index = json.loads((folder / "model.safetensors.index.json").read_text())["weight_map"]
    config = json.loads((folder / "config.json").read_text())
    totals, count = Counter(), Counter()
    found = set()
    largest = 0
    if for_plan and set(index.values()) != {p.name for p in folder.glob("*.safetensors")}:
        raise ValueError("unexpected or missing safetensors shard")
    for file in sorted(set(index.values())):
        if Path(file).name != file or not file.endswith(".safetensors"):
            raise ValueError("unexpected shard")
        path = folder / file
        with path.open("rb") as f:
            head = int.from_bytes(f.read(8), "little")
            if not 0 < head <= 64 * 1024**2:
                raise ValueError("invalid header length")
            header = json.loads(f.read(head))
        spans = []
        for name, tensor in header.items():
            if name == "__metadata__":
                continue
            if name in found or index.get(name) != file:
                raise ValueError("index and shard disagree")
            found.add(name)
            lo, hi = tensor["data_offsets"]
            if type(lo) is not int or type(hi) is not int:
                raise ValueError("expected integer tensor offsets")
            spans.append((lo, hi))
            group = ("ple" if ".ple.ple_embedding.ngram_embedding." in name else
                     "experts" if ".mlp.switch_mlp." in name else "other")
            totals[group] += hi - lo
            count[group] += 1
            if group != "ple":
                largest = max(largest, hi - lo)
        cursor = 0
        for lo, hi in sorted(spans):
            if lo != cursor or hi <= lo:
                raise ValueError("inconsistent payload")
            cursor = hi
        if 8 + head + cursor != path.stat().st_size:
            raise ValueError("truncated or trailing bytes")
    if set(index) != found or count["ple"] != 48 or count["experts"] != 40 * 9:
        raise ValueError("not the supported full Qwen4 text layout")
    if for_plan:
        text = config.get("text_config", config)
        geometry = dict(num_hidden_layers=40, num_experts=256, num_experts_per_tok=8,
                        full_attention_interval=4, num_key_value_heads=2,
                        head_dim=256, indexer_head_dim=128)
        if (config["model_type"] != "qwen4_moe" or config["quantization"]["group_size"] != 64
                or count["other"] != 1863 or any(text.get(k) != v for k, v in geometry.items())):
            raise ValueError("unsupported Qwen4 text geometry")
        return dict(bits=config["quantization"]["bits"], expert_bytes=totals["experts"],
                    other_bytes=totals["other"], largest_tensor_bytes=largest)
    return dict(bits=config["quantization"]["bits"], counts=count, bytes=totals,
                resident_without_ple=totals["experts"] + totals["other"],
                payload_at_pct={pct: totals["other"] + totals["experts"] * pct // 100
                                for pct in (50, 75, 87.5, 100)})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folders", nargs="+", type=Path)
    models = [inspect(p) for p in cli.parse_args().folders]
    print(json.dumps(models, indent=2))
