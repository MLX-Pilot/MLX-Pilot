"""Exact tensor payloads for verified Qwen4 MLX text shards. No device allocation."""
import argparse
from collections import Counter
import json
from pathlib import Path


def inspect(folder):
    index = json.loads((folder / "model.safetensors.index.json").read_text())["weight_map"]
    config = json.loads((folder / "config.json").read_text())
    totals, count = Counter(), Counter()
    found = set()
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
            if name in found or index[name] != file:
                raise ValueError("index and shard disagree")
            found.add(name)
            lo, hi = tensor["data_offsets"]
            spans.append((lo, hi))
            group = ("ple" if ".ple.ple_embedding.ngram_embedding." in name else
                     "experts" if ".mlp.switch_mlp." in name else "other")
            totals[group] += hi - lo
            count[group] += 1
        cursor = 0
        for lo, hi in sorted(spans):
            if lo != cursor or hi <= lo:
                raise ValueError("inconsistent payload")
            cursor = hi
        if 8 + head + cursor != path.stat().st_size:
            raise ValueError("truncated or trailing bytes")
    if set(index) != found or count["ple"] != 48 or count["experts"] != 40 * 9:
        raise ValueError("not the supported full Qwen4 text layout")
    return dict(bits=config["quantization"]["bits"], counts=count, bytes=totals,
                resident_without_ple=totals["experts"] + totals["other"],
                payload_at_pct={pct: totals["other"] + totals["experts"] * pct // 100
                                for pct in (50, 75, 87.5, 100)})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folders", nargs="+", type=Path)
    models = [inspect(p) for p in cli.parse_args().folders]
    print(json.dumps(models, indent=2))
