"""Measure local Muse FFN error after dropping contiguous groups. No weight edits."""
import argparse
import itertools
import json
from pathlib import Path

import numpy as np


def errors(reference, contributions):
    """Relative L2 error per position before post-FFN normalization, no reweighting."""
    if contributions.shape != (8, *reference.shape):
        raise ValueError("Expected eight contributions per token")
    norm = np.linalg.norm(reference, axis=-1)
    if not np.all(np.isfinite(norm) & (norm > 0)):
        raise ValueError("Expected a finite, nonzero reference for every token")

    def error(output):
        return np.linalg.norm(output - reference, axis=-1) / norm

    def stats(values):
        return dict(median=float(np.median(values)), p90=float(np.quantile(values, 0.9)),
                    maximum=float(np.max(values)))

    full = error(contributions.sum(axis=0))
    result = {"all": stats(full)}
    for k in (2, 4):
        # Oracle selection sees the dense output and every possible subset.
        best = np.full_like(norm, np.inf)
        for indices in itertools.combinations(range(8), k):
            best = np.minimum(best, error(contributions[list(indices)].sum(axis=0)))
        result[f"best_{k}"] = stats(best)
    return result


def measure(mlp, inputs):
    import mlx.core as mx
    import mlx.nn as nn

    activation = nn.silu(mlp.gate_proj(inputs)) * mlp.up_proj(inputs)
    if activation.shape[-1] != 19968 or mlp.down_proj.get("bias") is not None:
        raise ValueError("Expected Muse 1.5 FFN layout")
    group = mx.arange(19968) // (19968 // 8)
    reference = np.asarray(mlp(inputs).astype(mx.float32))
    parts = []
    for i in range(8):
        masked = mx.where(group == i, activation, mx.zeros_like(activation))
        parts.append(np.asarray(mlp.down_proj(masked).astype(mx.float32)))
    return errors(reference, np.stack(parts))


def probe(weights, plan):
    import mlx.core as mx
    import mlx_lm

    config = json.loads((weights / "config.json").read_text())
    if config["model_type"] != "muse_glimmer" or config["quantization"]["bits"] != 4:
        raise ValueError("Expected the Muse Glimmer 4-bit checkpoint")
    mx.set_cache_limit(256 * 1024**2)
    model, tokenizer = mlx_lm.load(str(weights.resolve()), lazy=True)
    text = model.model.language_model
    if len(text.layers) != 52:
        raise ValueError("Expected 52 layers")
    cases = {c["id"]: c for c in json.loads(plan.read_text(encoding="utf-8"))}
    for name in ("short-0", "quality-2", "json-0"):
        case = cases[name]
        ids = tokenizer.encode(case["prompt"], add_special_tokens=False)
        h = mx.fast.rms_norm(text.embed_tokens(mx.array([ids])), None, text.embed_eps)
        masks = text._masks(h, [None] * len(text.layers))
        for i, (layer, mask) in enumerate(zip(text.layers, masks, strict=True)):
            if i in (0, 25, 51):
                attn = layer.self_attn(layer.input_layernorm(h), mask, None)
                hidden = layer.pre_feedforward_layernorm(h + layer.post_attention_layernorm(attn))
                yield dict(id=name, prompt_sha256=case["prompt_sha256"], layer=i,
                           positions=len(ids), relative_l2=measure(layer.mlp, hidden))
            # Keep the path feeding later layers fully dense.
            h = layer(h, mask, None)
            mx.eval(h)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("weights", type=Path)
    parser.add_argument("plan", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.output.open("x", encoding="utf-8") as out:
        for row in probe(args.weights, args.plan):
            print(json.dumps(row, allow_nan=False), file=out, flush=True)
