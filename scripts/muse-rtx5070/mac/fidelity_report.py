"""Compare quantization only on matching text and token positions."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

from fidelity import CORPUS_SHA
from moe.replay import parse_ppl
from report import OUT, memory, read, write


def ids(path):
    with path.open("rb") as source:
        header = source.read(20)
        if struct.unpack("<8siii", header) != (b"_logits_", 512, 202048, 8):
            raise ValueError("unexpected b13514 logits header")
        tokens = source.read(8 * 512 * 4)
        if len(tokens) != 8 * 512 * 4:
            raise ValueError("truncated token ids")
        bos = struct.pack("<i", 200000)
        if tokens[:4] != bos:
            raise ValueError("unexpected BOS")
        effective = bytearray(tokens)
        for start in range(0, len(tokens), 512 * 4):
            effective[start:start + 4] = bos
        return hashlib.sha256(tokens).hexdigest(), hashlib.sha256(effective).hexdigest()


def audit(lab, include_mlx):
    gguf = lab / "fidelity"
    digest, effective = ids(gguf / "base.bin")
    data = dict(corpus_sha256=CORPUS_SHA, ids_sha256=digest, effective_ids_sha256=effective, chunks=8, length=512,
                scored_tokens=2040, gguf_reference="q4", gguf={})
    for key in ("q4", "iq", "q3", "meta"):
        meta = json.loads((gguf / (key + ".json")).read_text())
        if meta["exit"] or meta["guard"]:
            raise ValueError("interrupted comparison " + key)
        samples = read(gguf / (key + ".jsonl"))
        log = (gguf / (key + ".log")).read_text(errors="replace")
        data["gguf"][key] = dict(**parse_ppl(log, key == "q4"), **meta, memory=memory(samples, meta))
    if include_mlx:
        data.update(mlx_reference="mmlx", mlx={})
        for key in ("mmlx", "m2", "m3", "mmix"):
            path = lab / "mlx-ppl" / (key + ".json")
            trial = json.loads(path.read_text())
            if (trial["corpus_sha256"] != CORPUS_SHA or trial["ids_sha256"] != digest
                    or trial["effective_ids_sha256"] != effective
                    or trial["positions"] != 2040 or trial["model"] != key
                    or len(trial["chunks"]) != 8):
                raise ValueError("mismatched tokenization or test " + key)
            data["mlx"][key] = trial
        write(OUT / "quantization.json", json.loads((lab / "quantization.json").read_text()))
    write(OUT / "fidelidade.json", data)
    for engine in ("gguf", "mlx"):
        for key, row in data.get(engine, {}).items():
            print(key, *(round(row.get(k, 0), 5) for k in ("ppl", "ratio", "kl", "top1_pct")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lab", type=Path)
    parser.add_argument("--gguf-only", action="store_true")
    args = parser.parse_args()
    audit(args.lab, not args.gguf_only)
