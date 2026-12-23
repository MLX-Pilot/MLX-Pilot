"""Bound the CPU-only staging phase of a lazy MLX text tower on a unified M4."""
import time


def materialize(model):
    import mlx.core as mx
    from mlx.utils import tree_flatten
    from mlx_lm.generate import wired_limit
    if model.model_type not in ("muse_glimmer", "muse_glimmer_text") or len(model.layers) != 52:
        raise ValueError("expected the 52-layer Muse text tower")
    mx.set_cache_limit(128 * 2**20)
    tower = getattr(model.model, "language_model", model.model)
    groups = [tower.embed_tokens, *model.layers, tower.norm, model.lm_head]
    start = time.monotonic()
    total = matrices = 0
    with wired_limit(model):
        for layer in groups:
            arrays = [v for _, v in tree_flatten(layer.parameters())]
            mx.eval(arrays)
            probes = []
            for v in arrays:
                total += v.nbytes
                if v.ndim >= 2:
                    # Slice a view of the weight buffer, then read from a GPU kernel.
                    # An eval of the lazy safetensors load alone can leave it on CPU.
                    prefix = v.reshape(-1)[:128]
                    probes.append(mx.sum(prefix.astype(mx.float32, stream=mx.gpu), stream=mx.gpu))
                    matrices += 1
            if probes:
                mx.eval(probes)
    ms = round((time.monotonic() - start) * 1000)
    print(f"residency groups={len(groups)} buffers={matrices} bytes={total} ms={ms}", flush=True)
    return total
