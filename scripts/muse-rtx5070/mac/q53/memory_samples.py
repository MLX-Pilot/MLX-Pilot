"""Export the first two watch-mac samples and the first at +5 s for each HC3 launch."""
import argparse
import json
from pathlib import Path


ARCHIVE = (Path(__file__).resolve().parents[4] / "docs/benchmarks/muse-qwen-m4"
           / "2026-12-20-hc3-high/execucoes.json")
FIELDS = ("page_size_bytes", "free_pages", "inactive_pages", "pressure",
          "compressor_pages", "swapouts", "gpu_used_bytes")


def samples(path):
    result = []
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            row = json.loads(line)
            if not result:
                start = row["unix_ms"]
            elapsed = row["unix_ms"] - start
            if len(result) == 2 and elapsed < 5000:
                continue
            sample = {key: row[key] for key in FIELDS}
            sample["elapsed_ms"] = elapsed
            if any(type(n) is not int or n < 0 for n in sample.values()):
                raise ValueError("expected nonnegative integer counters")
            result.append(sample)
            if len(result) == 3:
                if not 0 < result[1]["elapsed_ms"] < 5000 <= elapsed < 6000:
                    raise ValueError("unexpected sampling interval")
                return result
    raise ValueError("incomplete startup trace")


def collect(folder):
    archive = json.loads(ARCHIVE.read_text(encoding="utf-8"))
    runs = {p.name: p for p in folder.iterdir() if p.is_dir()}
    if runs.keys() != archive.keys():
        raise ValueError("run labels differ from the HC3 archive")
    result = {}
    for label in sorted(archive):
        meta = json.loads((runs[label] / "meta.json").read_text(encoding="utf-8"))
        if meta["label"] != label or meta["before"]["time"] != archive[label]["start"]:
            raise ValueError(f"launch identity mismatch for {label}")
        result[label] = samples(runs[label] / "mem.jsonl")
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("q_runs", type=Path, help="private q-runs directory from the HC3 high campaign")
    print(json.dumps(collect(cli.parse_args().q_runs), indent=2))
