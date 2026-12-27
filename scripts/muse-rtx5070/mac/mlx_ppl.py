"""Offline MLX teacher forcing. Emit scores, never private predictions or logits."""
from pathlib import Path
import hashlib
import json
import math
import sys
import time
import numpy as np

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parent / "moe/eval/corpus.txt"
ROOT = Path("mlx-ppl")
HASH = "de091ec6459e8754e13925d4399df9ab6da107e5f72ff25da4486c3ad6b0db34"
BOS, VOCAB = 200000, 202048


def positions(model):
    from tokenizers import Tokenizer
    text = CORPUS.read_bytes()
    if hashlib.sha256(text).hexdigest() != HASH:
        raise ValueError("changed corpus")
    tokenizer = Tokenizer.from_file(str(model / "tokenizer.json"))
    tokens = [BOS] + tokenizer.encode(text.decode(), add_special_tokens=False).ids
    chunks = np.array(tokens[:4096], dtype="<i4").reshape(8, 512)
    digest = hashlib.sha256(chunks.tobytes()).hexdigest()
    chunks[:, 0] = BOS
    return chunks, digest


def compare(values, reference, expected):
    # Work in log-space. The reference contains full-vocabulary float32 log probabilities.
    raw = values.astype(np.float32)
    raw -= raw.max(axis=1, keepdims=True)
    raw -= np.log(np.exp(raw).sum(axis=1, keepdims=True, dtype=np.float64))
    if not np.isfinite(raw).all():
        raise ArithmeticError("nonfinite logits")
    hit = (raw.argmax(axis=-1) == reference.argmax(axis=-1)) if reference is not None else None
    kl = (np.exp(reference) * (reference - raw)).sum(dtype=np.float64) if reference is not None else None
    nll = -raw[np.arange(len(expected)), expected].sum(dtype=np.float64)
    return raw, nll, kl, hit


def run(folder):
    import mlx.core as mx
    from mlx_lm.utils import load_model
    chunks, digest = positions(folder)
    effective = hashlib.sha256(chunks.tobytes()).hexdigest()
    teacher = folder.name == "mmlx"
    ROOT.mkdir(exist_ok=True)
    out = ROOT / (folder.name + ".json")
    if out.exists():
        raise FileExistsError(out)
    logits = ROOT / "teacher.fp32"
    if not teacher:
        truth = json.loads((ROOT / "mmlx.json").read_text())
        if truth["ids_sha256"] != digest or logits.stat().st_size != 2040 * VOCAB * 4:
            raise ValueError("unmatched reference")
    from mlx_lm.generate import wired_limit
    model, _ = load_model(folder, lazy=True)
    from mlx_residency import materialize
    materialize(model)
    summary = []
    with wired_limit(model), logits.open("xb" if teacher else "rb") as f:
        for batch in chunks:
            start = time.monotonic()
            y = model(mx.array(batch[None, :]))[0, 256:511, :]
            if y.shape != (255, VOCAB):
                raise ValueError(y.shape)
            mx.eval(y)
            hits = loss = kl = 0
            for i in range(0, 255, 16):
                pred = np.asarray(y[i:i+16].astype(mx.float32))
                expected = batch[257+i:257+i+len(pred)]
                ref = None if teacher else np.fromfile(
                    f, dtype="<f4", count=pred.size).reshape(pred.shape)
                raw, nll, div, hit = compare(pred, ref, expected)
                if teacher:
                    raw.tofile(f)
                else:
                    hits += int(hit.sum())
                    kl += float(div)
                loss += float(nll)
            del y
            summary.append(dict(nll=loss, kl=None if teacher else kl / 255, hits=None if teacher else hits,
                                wall_s=round(time.monotonic()-start, 3)))
            print(folder.name, len(summary), flush=True)
    result = dict(model=folder.name, reference="mmlx", mlx=mx.__version__, corpus_sha256=HASH,
                  ids_sha256=digest, effective_ids_sha256=effective,
                  peak_bytes=mx.get_peak_memory(), positions=2040, chunks=summary,
                  ppl=math.exp(sum(s["nll"] for s in summary) / 2040))
    if not teacher:
        result.update(kl=sum(s["kl"] for s in summary) / 8,
                      top1_pct=100 * sum(s["hits"] for s in summary) / 2040,
                      ratio=result["ppl"] / truth["ppl"])
    out.write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    run(Path(sys.argv[1]))
