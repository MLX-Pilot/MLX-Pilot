"""Opt-in 3-bit affine support for the two oMLX Qwen4 HC kernels.

No changes to installed files. The parent launchers run one model in a fresh
process. oMLX 0.8.7 supplies the dispatch and fused epilogues. This extension
adds only the 3-bit MLX packing geometry and arithmetic in Metal.
"""
import hashlib
import sys
from pathlib import Path

PINNED = {
    "hc_fused.py": "a1e069bd774174ae3f08601c040fee40941586043539ea6af80ea7c295ca8381",
    "hc_projection.py": "a58ab55c1c47bd67cc1456d12e620231982e39265148ffb69e9f860b226693af",
}

# Keep raw activations in registers for both device and threadgroup memory.
# Bias multiplies the unweighted sum of that pack, once per affine group slice.
READ = """
    if (bits == 3) {
        for (int base = 0; base < N; base += 8) {
            float block = 0.0f;
            for (int j = 0; j < 8; ++j) {
                float value = float(x[base + j]);
                xt[base + j] = value;
                block += value;
            }
            sum += block;
        }
    } else """

# A fourth byte might lie beyond the last row. Read exactly three.
DOT = """
    if (bits == 3) {
        for (int p = 0; p < N / 8; ++p) {
            uint codes = uint(w[3 * p])
                       | (uint(w[3 * p + 1]) << 8)
                       | (uint(w[3 * p + 2]) << 16);
            for (int j = 0; j < 8; ++j) {
                uint code = (codes >> (3 * j)) & 7u;
                accum += float(code) * xt[8 * p + j];
            }
        }
    } else """


def extend(header, tg):
    geom = "bits == 5 ? 8 :"
    marker = "if (bits == 4)"
    if (header.count(geom), header.count(marker), tg.count(marker)) != (1, 2, 1):
        raise ValueError("unexpected HC header")
    header = header.replace(geom, "(bits == 3 || bits == 5) ? 8 :")
    before, middle, after = header.split(marker)
    return before + READ + marker + middle + DOT + marker + after, tg.replace(marker, READ + marker)


def register():
    from omlx.patches.mlx_vlm_qwen4_exp_compat import apply_mlx_vlm_qwen4_exp_compat_patch

    if not apply_mlx_vlm_qwen4_exp_compat_patch():
        raise RuntimeError("oMLX Qwen4 module unavailable")
    from mlx_vlm.models.qwen4_exp import hc_fused as hc

    for file, expected in PINNED.items():
        data = Path(hc.__file__).with_name(file).read_bytes()
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"unrecognized version of {file}")
    if hc._KERNELS or hc._VALIDATED or 3 in hc._SUPPORTED_BITS:
        raise ValueError("must install once before model loading")
    header, tg = extend(hc._HEADER, hc._TG_HEADER)
    orig_factor = hc._pack_factor
    hc._HEADER, hc._TG_HEADER, hc._V2_HEADER = header, tg, header + tg
    hc._pack_factor = lambda bits: 8 if bits == 3 else orig_factor(bits)
    hc._NAX_DISABLED = True  # M4. NAX projections have their own type dispatch.
    hc._SUPPORTED_BITS = (*hc._SUPPORTED_BITS, 3)

    def witness(name):
        original = getattr(hc, name)

        def first(module, *args, **kwargs):
            value = original(module, *args, **kwargs)
            if value is not None:
                down, up = module.input_mix_weight_down, module.input_mix_weight_up
                print("Q4_HC3", name, down.bits, up.bits, down.group_size, up.group_size, file=sys.stderr, flush=True)
                setattr(hc, name, original)
            return value

        setattr(hc, name, first)

    witness("fused_forward")
    witness("prefill_forward")
    return hc
