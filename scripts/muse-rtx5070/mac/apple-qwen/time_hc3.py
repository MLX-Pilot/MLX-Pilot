"""Time a Qwen4 hyperconnection using synthetic local weights, not a full model."""
from statistics import median
import json
import math
import time
from types import SimpleNamespace

from check_hc3 import packed_dot, sequence
from hc3 import register


def dispatch(fn, repeats, mx):
    mx.synchronize()
    begin = time.perf_counter_ns()
    for _ in range(repeats):
        mx.eval(*fn())
    mx.synchronize()
    return (time.perf_counter_ns() - begin) / (1000 * repeats)


def measure():
    hc = register()
    import mlx.core as mx
    import mlx.nn as nn
    from mlx_vlm.models.qwen4_exp.language import Qwen4ExpGatedResidual, _hc_write
    if packed_dot(mx, hc) != 128 or not mx.metal.is_available():
        raise RuntimeError("missing Metal or 3-bit arithmetic")
    conf = SimpleNamespace(hc_count=4, hidden_size=2048, hc_lowrank=256, rms_norm_eps=1e-6)
    mx.random.seed(42)
    for group in (32, 64):
        for inject in (False, True):
            model = Qwen4ExpGatedResidual(conf, use_combine=inject)
            model.hc_norm.weight = mx.random.normal((8192,)) * 0.1
            model.set_dtype(mx.bfloat16)
            nn.quantize(model, bits=3, group_size=group)
            mx.eval(model.parameters())
            for rows in (1, 4, 8, 128, 512):
                def rand(width):
                    return mx.random.normal((1, rows, width)).astype(mx.bfloat16)

                x, hidden, gates = rand(8192), rand(2048), rand(4)
                mx.eval(x, hidden, gates)

                def base():
                    y = _hc_write(x, hidden, gates)
                    out = sequence(model._forward(y))
                    return out if inject else (*out, y)

                def candidate():
                    # Resolve after warmup. The initial one-shot witness logs the layout.
                    fn = hc.fused_forward if rows <= hc.MAX_ROWS else hc.prefill_forward
                    return sequence(fn(model, x, (hidden, gates)))

                diffs = []
                for a, b in zip(base(), candidate(), strict=True):
                    if b is None or a.shape != b.shape or a.dtype != b.dtype:
                        raise RuntimeError("unexpected projection")
                    y = a.astype(mx.float32)
                    rel = (mx.linalg.norm(y - b.astype(mx.float32)) / mx.linalg.norm(y)).item()
                    if not math.isfinite(rel) or rel > 0.01:
                        raise RuntimeError("accuracy gate")
                    diffs.append(dict(l2=rel, unequal=mx.sum(a != b).item()))
                samples = []
                repeats = 32 if rows < 128 else 8
                for op in (base, candidate):
                    dispatch(op, 5, mx)
                for i in range(12):
                    order = [("base", base), ("fused", candidate)]
                    if i % 2:
                        order.reverse()
                    samples.append({key: dispatch(op, repeats, mx) for key, op in order})
                gain = median(r["base"] / r["fused"] for r in samples)
                print(json.dumps(dict(group=group, rows=rows, inject=inject, version=mx.__version__,
                                      repeats=repeats, samples_us=samples, speedup=gain, diffs=diffs),
                                 allow_nan=False), flush=True)


if __name__ == "__main__":
    measure()
