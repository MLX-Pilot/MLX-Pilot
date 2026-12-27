"""Physical, small numerical validation. No model downloads."""
import itertools
import json
import math
from types import SimpleNamespace
from hc3 import register


def packed_dot(mx, hc):
    op = mx.fast.metal_kernel(
        name="pilot_hc3_check_16",
        input_names=["w", "x"], output_names=["out"], header=hc._HEADER,
        source="""
            const int row = int(thread_position_in_grid.x);
            float v[16];
            float sum = hc_load_vector<float, 16, 3>(x + row * 16, v);
            out[row] = hc_qdot<16, 3>(w + row * 6, v, 0.5f, -2.0f, sum);
        """,
    )
    # Every 3-bit code at every position in each of two packs, with both
    # cross-byte positions and a nonzero bias. Binary-exact test vectors.
    data, inputs, expected = [], [], []
    for offset in range(8):
        codes = [(offset + i * (1 if i < 8 else 3)) % 8 for i in range(16)]
        bits = sum(code << (3 * i) for i, code in enumerate(codes))
        data.extend(bits.to_bytes(6, "little"))
        for j in range(16):
            v = [float(i == j) for i in range(16)]
            inputs.extend(v)
            expected.append(0.5 * codes[j] - 2)
            if j < 15:
                data.extend(bits.to_bytes(6, "little"))
    n = len(expected)
    got = op(inputs=[mx.array(data, dtype=mx.uint8), mx.array(inputs)],
             template=[], grid=(n, 1, 1), threadgroup=(32, 1, 1),
             output_shapes=[(n,)], output_dtypes=[mx.float32])[0]
    if got.tolist() != expected:
        raise ValueError("3-bit code unpacking failed")
    return n


def sequence(values):
    return values if isinstance(values, tuple) else (values,)


def check():
    hc = register()
    import mlx.core as mx
    import mlx.nn as nn
    from mlx_vlm.models.qwen4_exp.language import Qwen4ExpGatedResidual, _hc_write

    mx.random.seed(42)
    count = packed_dot(mx, hc)
    print(json.dumps({"one_hot_checks": count, "passed": True}), flush=True)
    conf = SimpleNamespace(hc_count=4, hidden_size=2048, hc_lowrank=256, rms_norm_eps=1e-6)
    for group, inject in itertools.product([32, 64], [False, True]):
        m = Qwen4ExpGatedResidual(conf, use_combine=inject)
        m.hc_norm.weight = mx.random.normal((8192,)) * 0.1
        m.set_dtype(mx.bfloat16)
        nn.quantize(m, bits=3, group_size=group)
        mx.eval(m.parameters())
        for rows, write in itertools.product([1, 4, 8, 17], [False, True]):
            def rand(width):
                return mx.random.normal((1, rows, width)).astype(mx.bfloat16)

            x = rand(8192)
            pair = (rand(2048), rand(4)) if write else None
            normalized = _hc_write(x, *pair) if write else x
            base = sequence(m._forward(normalized))
            if write and not inject:
                base = (*base, normalized)
            fn = hc.fused_forward if rows <= hc.MAX_ROWS else hc.prefill_forward
            if not (hc.compatible(m, x) or hc.prefill_compatible(m, x)):
                raise RuntimeError("ineligible HC layout")
            candidate = sequence(fn(m, x, pair))
            diffs = []
            for a, b in zip(base, candidate, strict=True):
                if b is None or a.shape != b.shape or a.dtype != b.dtype:
                    raise ValueError("unexpected fusion result")
                ref = a.astype(mx.float32)
                diff = b.astype(mx.float32) - ref
                rel = (mx.linalg.norm(diff) / mx.linalg.norm(ref)).item()
                peak = mx.max(mx.abs(diff)).item()
                if not math.isfinite(rel) or rel > 0.01:
                    raise ValueError(f"relative L2 > 1%: {rel}")
                diffs.append(dict(relative_l2=rel, max_abs=peak, unequal=mx.sum(a != b).item()))
            row = dict(group=group, inject=inject, rows=rows, write=write, diffs=diffs)
            print(json.dumps(row, allow_nan=False), flush=True)


if __name__ == "__main__":
    check()
