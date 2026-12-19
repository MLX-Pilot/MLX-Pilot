"""Inference-only, row-wise paging of the Qwen4 text checkpoint's PLE tables."""

import json
import mmap
from pathlib import Path

import mlx.core as mx
import mlx.nn as nn
import numpy as np


def _tables(path):
    """Map only shards with per-head PLE tensors. Keep mappings alive via ndarray.base."""
    tables = {}
    for file in sorted(Path(path).glob("model*.safetensors")):
        with file.open("rb") as stream:
            length = int.from_bytes(stream.read(8), "little")
            if not 0 < length <= 100_000_000:
                raise ValueError(f"Invalid safetensors header in {file.name}")
            header = json.loads(stream.read(length))
            data = None
            for name, meta in header.items():
                if ".ple.ple_embedding.ngram_embedding." not in name:
                    continue
                if data is None:
                    data = mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ)
                dtype = {"U32": "<u4", "BF16": "<u2"}.get(meta["dtype"])
                if dtype is None or name in tables:
                    raise ValueError(f"Unsupported or duplicate tensor: {name}")
                start, end = meta["data_offsets"]
                rows, cols = meta["shape"]
                if (min(rows, cols) <= 0 or start < 0 or
                        end - start != rows * cols * np.dtype(dtype).itemsize):
                    raise ValueError(f"Invalid row layout: {name}")
                tables[name] = np.ndarray(
                    (rows, cols), dtype=dtype, buffer=data, offset=8 + length + start
                )
    return tables


class _PagedEmbedding(nn.Module):
    def __init__(self, head, tables, name):
        super().__init__()
        if not isinstance(head, nn.QuantizedEmbedding) or head.mode != "affine":
            raise ValueError(f"Expected an affine quantized embedding: {name}")
        self.group_size, self.bits = head.group_size, head.bits
        for key, dtype in (("weight", mx.uint32), ("scales", mx.bfloat16),
                           ("biases", mx.bfloat16)):
            tensor = f"{name}.{key}"
            array = tables.get(tensor)
            original = head.get(key)
            if (array is None or original is None or original.dtype != dtype
                    or array.shape != original.shape or array.itemsize != original.itemsize):
                raise ValueError(f"Missing or mismatched tensor: {tensor}")
            setattr(self, key, array)

    def __call__(self, indices):
        # NumPy advanced indexing copies only requested rows. Reinterpret the
        # 16-bit words as BF16, preserving the original scale and bias bits.
        rows = np.asarray(indices)
        return mx.dequantize(
            mx.array(self.weight[rows]),
            scales=mx.array(self.scales[rows]).view(mx.bfloat16),
            biases=mx.array(self.biases[rows]).view(mx.bfloat16),
            group_size=self.group_size,
            bits=self.bits,
            mode="affine",
        )


def offload(model, path):
    """After mlx_lm.load(path, lazy=True), before mx.eval, return mapped tensor bytes.

    Preserve native PLE hashing and history. Only the per-head lookup changes.
    Keep the model files unchanged while the model is in use.
    """
    tables = _tables(path)
    replacements = []
    for layer_id, layer in enumerate(model.model.layers):
        if getattr(layer, "ple", None) is None:
            continue
        heads = layer.ple.ple_embedding.ngram_embedding
        prefix = f"model.layers.{layer_id}.ple.ple_embedding.ngram_embedding"
        for i, head in enumerate(heads):
            replacements.append((heads, i, _PagedEmbedding(head, tables, f"{prefix}.{i}")))
    if not replacements or len(tables) != len(replacements) * 3:
        raise ValueError("Expected one weight, scale and bias matrix per PLE head")
    # Avoid partially modifying the model if validation fails on a later head.
    for heads, i, replacement in replacements:
        heads[i] = replacement
    return sum(array.nbytes for array in tables.values())
