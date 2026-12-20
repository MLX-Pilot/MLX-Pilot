"""Muse-only experimental MLX-LM profiles. Local weights are never rewritten."""
import time

import mlx.core as mx
import mlx.nn as nn
from mlx_lm.generate import generate_step, generation_stream, wired_limit
try:
    from mlx_lm.layers.attention import scaled_dot_product_attention
except ImportError:  # MLX-LM 0d4d3d04f
    from mlx_lm.models.base import scaled_dot_product_attention
from mlx_lm.models.cache import KVCache, QuantizedKVCache, RotatingKVCache
from mlx_lm.utils import load_model

from routing import EOS, proposal, verified


class Ring:
    """Keep the packed values, scales and offsets in three synchronized rings."""

    def __init__(self, old, bits=8, group_size=64):
        if old.offset or old.keep:
            raise ValueError("Need empty local Muse cache")
        self.bits = bits
        self.group_size = group_size
        self.lanes = [RotatingKVCache(old.max_size) for _ in range(3)]

    @property
    def offset(self):
        return self.lanes[0].offset

    @property
    def nbytes(self):
        return sum(c.nbytes for c in self.lanes)

    @property
    def state(self):
        return [c.state for c in self.lanes]

    def make_mask(self, *args, **kwargs):
        return self.lanes[0].make_mask(*args, **kwargs)

    def update_and_fetch(self, k, v):
        keys = mx.quantize(k, group_size=self.group_size, bits=self.bits)
        values = mx.quantize(v, group_size=self.group_size, bits=self.bits)
        updated = [lane.update_and_fetch(a, b)
                   for lane, a, b in zip(self.lanes, keys, values, strict=True)]
        return tuple(zip(*updated))


def make_cache(model, profile):
    caches = model.make_cache()
    if profile.endswith(("kv8", "ring8")):
        for idx, old in enumerate(caches):
            if isinstance(old, KVCache):
                caches[idx] = QuantizedKVCache(group_size=64, bits=8)
            elif isinstance(old, RotatingKVCache):
                if profile.endswith("ring8"):
                    caches[idx] = Ring(old)
            else:
                raise ValueError("Unrecognized cache")
    return caches


def concatenate(*modules):
    """Reuse one quantized module. Avoid initializing a full precision matrix."""
    first = modules[0]
    if not all(isinstance(m, nn.QuantizedLinear) and "bias" not in m
               and m.mode == "affine" and m.bits == first.bits
               and m.group_size == first.group_size
               and m.weight.shape[1] == first.weight.shape[1] for m in modules):
        raise ValueError("Require equally quantized affine projections without bias")
    fields = ("weight", "scales", "biases")
    packed = [mx.concatenate([m[key] for m in modules], axis=0) for key in fields]
    mx.eval(*packed)
    first.update(dict(zip(fields, packed)))
    return first


@mx.compile
def gated(gate, up):
    return gate * mx.sigmoid(gate) * up


@mx.compile
def mix(y, gate):
    return y * mx.sigmoid(gate)


class FusedMLP(nn.Module):
    def __init__(self, old):
        super().__init__()
        self.gate_up = concatenate(old.gate_proj, old.up_proj)
        self.down = old.down_proj

    def __call__(self, x):
        gate, up = mx.split(self.gate_up(x), 2, axis=-1)
        return self.down(gated(gate, up))


class FusedAttention(nn.Module):
    def __init__(self, old):
        super().__init__()
        self.qkvg = concatenate(old.q_proj, old.k_proj, old.v_proj, old.gate_proj)
        self.out = old.o_proj
        self.n_q = old.n_heads
        self.n_kv = old.n_kv_heads
        self.d = old.head_dim
        self.eps = old.eps
        self.scale = old.scale
        self.q_factor = old.qk_scale_factor
        self.layer_type = old.layer_type
        self.rope = old.rope if old.use_rope else None

    def __call__(self, x, mask=None, cache=None):
        batch, length, _ = x.shape
        width = self.d * self.n_q
        kv_width = self.d * self.n_kv
        cuts = [width, width + kv_width, width + 2 * kv_width]
        q, k, v, gate = mx.split(self.qkvg(x), cuts, axis=-1)

        def heads(a, n):
            return a.reshape(batch, length, n, self.d).transpose(0, 2, 1, 3)

        q = mx.fast.rms_norm(heads(q, self.n_q), None, self.eps) * self.q_factor
        k = mx.fast.rms_norm(heads(k, self.n_kv), None, self.eps)
        v = heads(v, self.n_kv)
        if self.rope is not None:
            offset = cache.offset if cache is not None else 0
            q = self.rope(q, offset=offset)
            k = self.rope(k, offset=offset)
        if cache is not None:
            k, v = cache.update_and_fetch(k, v)
        y = scaled_dot_product_attention(q, k, v, cache=cache, scale=self.scale, mask=mask)
        y = y.transpose(0, 2, 1, 3).reshape(batch, length, width)
        return self.out(mix(y, gate))


def fuse(model):
    for block in model.layers:
        block.mlp = FusedMLP(block.mlp)
        block.self_attn = FusedAttention(block.self_attn)
        for name in ("input_layernorm", "post_attention_layernorm",
                     "pre_feedforward_layernorm", "post_feedforward_layernorm"):
            old = block[name]
            norm = nn.RMSNorm(old.weight.size, eps=old.eps)
            norm.weight = old.weight + 1.0
            block[name] = norm
        mx.eval(block.parameters())
    mx.clear_cache()


def rollback(caches, count):
    if count == 0:
        return
    for c in caches:
        if isinstance(c, RotatingKVCache):
            # Only called after verifying a batch (length > 1). In MLX-LM's
            # concat path the local history then precedes the trial block in
            # chronological order, retaining the last window_size-1 old keys.
            if c._idx != c.keys.shape[2] or c.keep != 0 or c._idx <= count:
                raise ValueError("Cannot roll back this ring layout")
            c.keys = c.keys[:, :, :-count, :]
            c.values = c.values[:, :, :-count, :]
            c._idx -= count
            c.offset -= count
        elif not isinstance(c, KVCache) or c.trim(count) != count:
            raise ValueError("Cannot roll back this cache")


def lookup(model, prompt, caches, limit, step, stats, window):
    """Greedy target verification. A zero window provides the serial control."""
    tower = getattr(model.model, "language_model", model.model)
    history = list(prompt)
    emitted = 0
    stats.update(draft_n=0, draft_n_accepted=0)
    for start in range(0, len(prompt) - 1, step):
        block = prompt[start:min(start + step, len(prompt) - 1)]
        tower(mx.array([block]), cache=caches)
        mx.eval([c.state for c in caches])
        mx.clear_cache()
    while emitted < limit:
        n = min(window, limit - emitted - 1) if emitted else 0
        guesses = proposal(history, n)
        x = mx.array([[history[-1], *guesses]])
        logits = model(x, cache=caches)
        winners = mx.argmax(logits[0], axis=-1).tolist()
        output, accepted = verified(guesses, winners)
        stats["draft_n"] += len(guesses)
        stats["draft_n_accepted"] += accepted
        rollback(caches, len(guesses) - accepted)
        for token in output:
            history.append(token)
            emitted += 1
            yield token
            if token in EOS:
                return


class Engine:
    def __init__(self, args):
        mx.set_cache_limit(128 * 2**20)
        self.draft = None
        if args.profile.endswith("dflash2"):
            # Keep the limit process-local through both models. Importing and
            # materializing the assistant after the target can evict the tower.
            from assistant import load
            from mlx.utils import tree_flatten
            mx.set_wired_limit(mx.device_info()["max_recommended_working_set_size"])
            self.draft = load(args.draft)
            for _, v in tree_flatten(self.draft.parameters()):
                if v.ndim >= 2:
                    mx.eval(mx.sum(v.reshape(-1)[:128].astype(mx.float32), stream=mx.gpu))
            mx.clear_cache()
        model, _ = load_model(args.model, lazy=True)
        if model.model_type not in ("muse_glimmer", "muse_glimmer_text") or len(model.layers) != 52:
            raise ValueError("Expected Muse Glimmer 1.5")
        if "ssd" in args.profile:
            from rows import EmbeddingRows
            tower = getattr(model.model, "language_model", model.model)
            self.rows = EmbeddingRows(args.model, tower.embed_tokens)
            tower.embed_tokens = self.rows
        if not getattr(args, "fixture", False) and len(model.layers) == 52:
            import sys
            from pathlib import Path
            sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
            from mlx_residency import materialize
            materialize(model)
        self.profile = args.profile
        self.step = args.step
        self.window = args.window
        self.p_min = args.p_min
        if self.profile.startswith("fused"):
            fuse(model)
        mx.eval(model.parameters())
        self.model = model
        self.load_peak = mx.get_peak_memory()

    def generate(self, prompt, limit, stats):
        mx.reset_peak_memory()
        if "ssd" in self.profile:
            self.rows.requested = 0
        caches = make_cache(self.model, self.profile)
        with wired_limit(self.model, [generation_stream]):
            if self.draft is not None:
                from assistant import speculate
                stream = speculate(self.model, self.draft, prompt, caches, limit, self.step,
                                   stats, self.window, self.p_min)
            elif self.profile.endswith(("serial", "lookup")):
                window = self.window if self.profile.endswith("lookup") else 0
                stream = lookup(self.model, prompt, caches, limit, self.step, stats, window)
            else:
                stream = (t for t, _ in generate_step(
                    mx.array(prompt), self.model, max_tokens=limit, prompt_cache=caches,
                    prefill_step_size=self.step))
            tic = time.perf_counter()
            for n, token in enumerate(stream, start=1):
                last = time.perf_counter()
                if n == 1:
                    first = last
                yield token
                if token in EOS or n == limit:
                    break
            stream.close()
        if "ssd" in self.profile:
            stats.update(offloaded_bytes=self.rows.row_bytes * self.rows.vocab, requested_bytes=self.rows.requested)
        stats.update(prompt_per_second=len(prompt) / (first - tic),
                     peak_mlx_bytes=mx.get_peak_memory(), load_mlx_bytes=self.load_peak,
                     kv_bytes=sum(c.nbytes for c in caches))
        if n > 1:
            stats["predicted_per_second"] = (n - 1) / (last - first)
