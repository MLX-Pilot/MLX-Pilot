"""Load the official Meta DFlash2 assistant separately from the MLX-LM target.

Run `python assistant.py SOURCE EMPTY_NEW_PATH` once before starting the server.
Only the two source files below are supported. No remote code or model updates.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path

import mlx.core as mx
import mlx.nn as nn
from mlx.utils import tree_flatten
from mlx_vlm.speculative.drafters.dflash2 import Model, ModelConfig

from engine import rollback
from routing import EOS, verified


CONFIG_SHA = "95cc5118840ab82671bce4f68b05d670b27794a1c7eedc4fdfe15e39a404f92c"
BF16_SHA = "8efd4ed1bdafd9f0b606a58a5c6d7fe36ae56cc0b64989140a0c5f1a8cbeecfa"
TAPS = [1, 13, 25, 37, 49]


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def configuration(path):
    raw = (path / "config.json").read_bytes()
    if hashlib.sha256(raw).hexdigest() != CONFIG_SHA:
        raise ValueError("Unexpected Meta config")
    cfg = ModelConfig.from_dict(json.loads(raw))
    if (cfg.target_layer_ids != TAPS or cfg.mask_token_id != 201818
            or cfg.block_size != 16 or cfg.selector_top_k != 16):
        raise ValueError("Unexpected DFlash2 settings")
    return cfg


def quantize(module):
    def linear(_, m):
        return isinstance(m, nn.Linear) and m.weight.shape[-1] % 64 == 0
    nn.quantize(module, bits=4, group_size=64, mode="affine", class_predicate=linear)


def prepare(source, dest):
    path = source / "model.safetensors"
    if digest(path) != BF16_SHA:
        raise ValueError("Unexpected BF16 assistant")
    cfg = configuration(source)
    dest.mkdir(mode=0o700)
    mx.set_cache_limit(128 * 2**20)
    model = Model(cfg)
    model.load_weights(list(model.sanitize(mx.load(str(path))).items()), strict=True)
    quantize(model)
    weights = dict(tree_flatten(model.parameters()))
    for value in weights.values():
        mx.eval(value)
    projected = sum(k.endswith(".scales") for k in weights)
    if projected != 47:
        raise ValueError(f"Expected 47 projections, got {projected}")
    out = dest / "model.safetensors"
    mx.save_safetensors(str(out), weights)
    (dest / "config.json").write_bytes((source / "config.json").read_bytes())
    metadata = dict(input_sha256=BF16_SHA, input_bytes=path.stat().st_size,
                    config_sha256=CONFIG_SHA, output_sha256=digest(out),
                    output_bytes=out.stat().st_size, peak_mlx_bytes=mx.get_peak_memory(),
                    affine_bits=4, group_size=64, projections=projected, tensors=len(weights))
    (dest / "pack.json").write_text(json.dumps(metadata, indent=2) + "\n")
    print(json.dumps(metadata), flush=True)


def load(path):
    cfg = configuration(path)
    meta = json.loads((path / "pack.json").read_text())
    weights = path / "model.safetensors"
    if meta["input_sha256"] != BF16_SHA or meta["output_sha256"] != digest(weights):
        raise ValueError("Wrong assistant file")
    model = Model(cfg)
    quantize(model)
    model.load_weights(str(weights), strict=True)
    model.eval()
    mx.eval(model.parameters())
    return model


class Target:
    """Small single-sequence adapter around the loaded MLX-LM text tower."""

    def __init__(self, model, taps):
        self.args = model.args
        self.model = getattr(model.model, "language_model", model.model)
        self.lm_head = model.lm_head
        self.taps = set(taps)

    def forward(self, ids, caches, project=True):
        hidden = self.model.embed_tokens(mx.array([ids]))
        hidden = mx.fast.rms_norm(hidden, None, self.model.embed_eps)
        states = []
        masks = self.model._masks(hidden, caches)
        for i, (block, mask, cache) in enumerate(zip(self.model.layers, masks, caches, strict=True)):
            hidden = block(hidden, mask, cache)
            if i in self.taps:
                states.append(hidden)
        features = mx.concatenate(states, axis=-1)
        if not project:
            return features, None
        cap = self.args.final_logit_softcapping
        logits = self.lm_head(self.model.norm(hidden)) * self.args.output_multiplier
        return features, mx.argmax(mx.tanh(logits[0] / cap) * cap, axis=-1)

    @staticmethod
    def rollback_speculative_cache(caches, gdn_states, accepted, block_size):
        if gdn_states is not None or type(accepted) is not int or not 0 <= accepted < block_size:
            raise ValueError("Expected single-sequence Muse verification")
        rollback(caches, block_size - accepted - 1)


class Confidence:
    """Apply the cutoff to the selector's conditional top-16 distribution."""

    def __init__(self):
        self.maxima = []

    def sample_proposal(self, scores):
        self.maxima.append(mx.max(mx.softmax(scores.astype(mx.float32), axis=-1)))
        return mx.argmax(scores, axis=-1)

    def prefix(self, tokens, threshold):
        if len(self.maxima) != tokens.shape[-1]:
            raise ValueError("Expected selector diagnostics for all draft tokens")
        confidence = mx.stack(self.maxima)
        mx.eval(tokens, confidence)
        length = next((i for i, p in enumerate(confidence.tolist()) if p < threshold),
                      len(self.maxima))
        return tokens[0].tolist()[:length]


def speculate(model, drafter, prompt, caches, limit, step, stats, window, p_min):
    target = Target(model, drafter.config.target_layer_ids)
    draft_cache = drafter.reset(target)
    parts = []
    for start in range(0, len(prompt) - 1, step):
        chunk = prompt[start:min(start + step, len(prompt) - 1)]
        h, _ = target.forward(chunk, caches, project=False)
        mx.eval(h, [c.state for c in caches])
        parts.append(h)
        mx.clear_cache()
    last, head = target.forward(prompt[-1:], caches)
    context = mx.concatenate([*parts, last], axis=1)
    parts.clear()
    anchor = head.item()
    stats.update(draft_n=0, draft_n_accepted=0)
    yield anchor
    emitted = 1
    while anchor not in EOS and emitted < limit:
        n = min(window, limit - emitted - 1)
        guesses = []
        if n:
            selector = Confidence()
            tokens = drafter.draft_block(anchor, context, draft_cache, n + 1, selector)
            guesses = selector.prefix(tokens, p_min)
        context, winners = target.forward([anchor, *guesses], caches)
        output, accepted = verified(guesses, winners.tolist())
        stats["draft_n"] += len(guesses)
        stats["draft_n_accepted"] += accepted
        target.rollback_speculative_cache(caches, None, accepted, len(guesses) + 1)
        context = context[:, :accepted + 1]
        stats["draft_kv_bytes"] = sum(c.nbytes for c in draft_cache)
        for anchor in output:
            yield anchor
            emitted += 1
            if anchor in EOS:
                return


if __name__ == "__main__":
    os.umask(0o077)
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("source", type=Path)
    ap.add_argument("dest", type=Path)
    args = ap.parse_args()
    prepare(args.source, args.dest)
