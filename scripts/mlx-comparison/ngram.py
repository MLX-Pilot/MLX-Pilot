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


def _indices_only(rows):
    # NGramEmbedding concatenates one result per head. Ask for indices instead,
    # retaining its implementation of hashing, EOS boundaries and cache updates.
    return rows[..., None]


class _GroupedEmbedding(nn.Module):
    """One host synchronization and one affine dequantization per PLE layer."""

    def __init__(self, native, heads):
        super().__init__()
        layouts = {(h.bits, h.group_size, h.weight.shape[1], h.scales.shape[1],
                    h.biases.shape[1]) for h in heads}
        if len(layouts) != 1:
            raise ValueError("Grouped PLE requires a uniform layout within each layer")
        self.native = native
        self.eos_token_id = native.eos_token_id
        self.heads = heads

    def __call__(self, ids, cache=None):
        rows = np.asarray(self.native(ids, cache))
        if rows.shape != (*ids.shape, len(self.heads)):
            raise ValueError("Unexpected PLE indices")

        def gather(key):
            return mx.array(np.stack([
                getattr(head, key)[rows[..., i]] for i, head in enumerate(self.heads)
            ], axis=-2))

        first = self.heads[0]
        return mx.dequantize(
            gather("weight"),
            scales=gather("scales").view(mx.bfloat16),
            biases=gather("biases").view(mx.bfloat16),
            group_size=first.group_size,
            bits=first.bits,
            mode="affine",
        ).reshape(*ids.shape, -1)


def offload(model, path, *, grouped=False):
    """After mlx_lm.load(path, lazy=True), before mx.eval, return mapped tensor bytes.

    Preserve native PLE hashing and history. Only the per-head lookup changes.
    Keep the model files unchanged while the model is in use.
    """
    tables = _tables(path)
    replacements = []
    for layer_id, layer in enumerate(model.model.layers):
        if getattr(layer, "ple", None) is None:
            continue
        native = layer.ple.ple_embedding
        prefix = f"model.layers.{layer_id}.ple.ple_embedding.ngram_embedding"
        heads = [_PagedEmbedding(head, tables, f"{prefix}.{i}")
                 for i, head in enumerate(native.ngram_embedding)]
        wrapper = _GroupedEmbedding(native, heads) if grouped else None
        replacements.append((layer.ple, heads, wrapper))
    if not tables or len(tables) != sum(len(r[1]) for r in replacements) * 3:
        raise ValueError("Expected one weight, scale and bias matrix per PLE head")
    # Avoid partially modifying the model if validation fails on a later layer.
    for layer, heads, wrapper in replacements:
        if grouped:
            layer.ple_embedding.ngram_embedding = [_indices_only] * len(heads)
            layer.ple_embedding = wrapper
        else:
            layer.ple_embedding.ngram_embedding = heads
    return sum(array.nbytes for array in tables.values())
