"""Keep numeric evidence for serial Qwen4 runs, including parked draft segments."""
import argparse
import json
from pathlib import Path
import re


def parse(log, requests):
    drafts = []
    experts, local, records = [], [], []
    meta = {}
    for line in log.splitlines():
        if line.startswith("Q4_METADATA "):
            metadata = json.loads(line[len("Q4_METADATA "):])
            meta["checkpoint"] = {k: int(metadata[k]) if metadata[k] is not None else None
                                  for k in ("tensors", "mtp_tensors", "ngram_tensors", "layers",
                                            "experts", "top_k", "bits", "group_size")}
        if line.startswith("Q4_STAGED "):
            data = json.loads(line[len("Q4_STAGED "):])
            meta["staged"] = {k: int(data[k]) for k in ("batches", "weight_bytes", "peak_bytes")}
            for key in ("offload_bytes", "max_group_bytes", "chunk_bytes", "budget_bytes", "estimated_peak_bytes"):
                if key in data:
                    meta["staged"][key] = int(data[key])
        if line.startswith("Q4_PLE "):
            ple = json.loads(line[len("Q4_PLE "):])
            meta["ple"] = dict(mapped_bytes=int(ple["mapped_bytes"]), grouped=bool(ple["grouped"]))
        if line.strip() == "Q4_MTP preserved_residuals 76":
            meta["mtp_residuals_preserved"] = True
        if line.startswith("Q4_MLX "):
            stats = json.loads(line[len("Q4_MLX "):])
            local.append(dict(peak_bytes=int(stats["peak_mlx_bytes"]),
                              tokens=int(stats["completion_tokens"]),
                              prompt=int(stats["prompt_tokens"])))
        if match := re.search(r"Q4_HC3 (fused_forward|prefill_forward) (\d+) (\d+) (\d+) (\d+)", line):
            meta[match[1]] = dict(zip(("down_bits", "up_bits", "down_group", "up_group"),
                                      map(int, match.groups()[1:])))
        if match := re.search(r"affine([48]): (?:converted )?(\d+)/(\d+) cache layers "
                              r"(?:set )?to ([48])(?:\.0)?-bit(, skipped last KVCache layer)?", line):
            if match[1] != match[4] or int(match[2]) > int(match[3]):
                raise ValueError("inconsistent KV conversion")
            meta.setdefault("kv", []).append(dict(bits=int(match[1]), converted=int(match[2]),
                                                layers=int(match[3]), skip_last=bool(match[5])))
        if match := re.search(r"moe expert offload: wrapped (\d+) layers at (\d+\.\d+)% residency "
                              r"\(expert tables: (\d+\.\d+) GB total, (\d+\.\d+) GB resident\)", line):
            meta["expert_cache"] = dict(layers=int(match[1]), resident_pct=float(match[2]),
                                        total_gb=float(match[3]), resident_gb=float(match[4]))
        if match := re.search(r"MoE offload: .*?hits=(\d+) misses=(\d+) "
                              r"fetched=(\d+\.\d+) MB prompt=(\d+) output=(\d+)", line):
            experts.append(dict(hits=int(match[1]), misses=int(match[2]),
                                fetched_mb=float(match[3]), prompt=int(match[4]),
                                tokens=int(match[5])))
        if match := re.search(r"MTP\[\d+\] finish=(stop|length|parked|eos) tokens=(\d+) "
                              r"cycles=(\d+).*?accept=(\d+)/(\d+)", line):
            accepted, proposed = int(match[4]), int(match[5])
            if accepted > proposed:
                raise ValueError("draft counts inconsistent")
            drafts.append(dict(finish=match[1], tokens=int(match[2]), cycles=int(match[3]),
                               accepted=accepted, proposed=proposed))
        if match := re.search(r"DFlash drafter loaded: .*?kind=(dflash2|dflash) block=(\d+) "
                              r"adaptive=(True|False)", line):
            meta["draft"] = dict(kind=match[1], block=int(match[2]), adaptive=match[3] == "True")
        if "Qwen4-Exp Lightning MTP enabled for " in line and "(checkpoint layout: mtp.)" in line:
            meta["draft"] = dict(kind="mtp", source="embedded")
        if match := re.search(r"PLE mode for .*?: (mmap|resident)\b", line):
            meta["ple_mode"] = match[1]
        if match := re.search(r"Loaded model: Qwen4-35B-A3B-[34]bit-text \(actual: (\d+\.\d+)GB", line):
            meta["loaded_gib"] = float(match[1])
        if match := re.search(r"Chat completion: model=Qwen4-35B-A3B-[34]bit-text, (\d+) tokens .*?"
                              r"prompt: (\d+),", line):
            row = dict(tokens=int(match[1]), prompt=int(match[2]))
            if drafts:
                row["segments"], drafts = drafts, []
            records.append(row)
    if drafts:
        raise ValueError("unmatched draft segments")
    if experts:
        for row, details in zip(records, experts, strict=True):
            if row["prompt"] != details["prompt"]:
                raise ValueError("expert counters do not match this request")
            row["expert_cache"] = details
    if local:
        if records:
            raise ValueError("multiple servers in one log")
        records = local
    for i, (actual, expected) in enumerate(zip(records, requests, strict=True)):
        if actual["tokens"] != expected["tokens"] or actual["prompt"] != expected["prompt_tokens"]:
            raise ValueError(f"token counts differ at index {i}")
        if not re.fullmatch("[a-z0-9_-]+", expected["id"]):
            raise ValueError("unknown case name")
        actual["id"] = expected["id"]
    return dict(metadata=meta, requests=records)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("runs", type=Path, nargs="+")
    args = cli.parse_args()
    packed = {}
    for path in args.runs:
        if path.name in packed or not re.fullmatch("[a-z0-9_-]+", path.name):
            raise ValueError("bad run name")
        raw = [json.loads(row) for row in (path / "raw.jsonl").open()]
        packed[path.name] = parse((path / "server.log").read_text(errors="replace"), raw)
    print(json.dumps(packed, allow_nan=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
