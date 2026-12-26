"""Read only the requested rows of a local Muse input embedding."""
import json
import os
from pathlib import Path

import mlx.core as mx
import mlx.nn as nn
import numpy as np


class EmbeddingRows(nn.Module):
    prefix = "language_model.model.embed_tokens."

    def __init__(self, directory, previous):
        super().__init__()
        self.bits = previous.bits
        self.group_size = previous.group_size
        if previous.mode != "affine" or self.bits not in (2, 3, 4) or self.group_size != 64:
            raise ValueError("expected affine g64")
        self.vocab = previous.weight.shape[0]
        index = json.loads((directory / "model.safetensors.index.json").read_text())["weight_map"]
        name = index[self.prefix + "weight"]
        if Path(name).name != name or not name.endswith(".safetensors"):
            raise ValueError("invalid embedding shard")
        self._file = (directory / name).open("rb")
        length = int.from_bytes(self._file.read(8), "little")
        if not 0 < length <= 64 * 2**20:
            raise ValueError("invalid header")
        header = json.loads(self._file.read(length))
        self._spans = []
        for field, dtype, item_bytes in (("weight", "U32", 4), ("scales", "BF16", 2), ("biases", "BF16", 2)):
            key = self.prefix + field
            description = header[key]
            shape = description["shape"]
            begin, end = description["data_offsets"]
            if (index[key] != name or description["dtype"] != dtype or len(shape) != 2
                    or shape != list(previous[field].shape) or shape[0] != self.vocab
                    or end - begin != self.vocab * shape[1] * item_bytes
                    or not 0 <= begin < end <= os.fstat(self._file.fileno()).st_size - length - 8):
                raise ValueError("invalid embedding extent")
            self._spans.append((begin + length + 8, item_bytes * shape[1], item_bytes))
        self.row_bytes = sum(n for _, n, _ in self._spans)
        self.requested = 0

    def __call__(self, inputs):
        ids = inputs.reshape(-1).tolist()
        if not ids or any(i < 0 or i >= self.vocab for i in ids):
            raise ValueError("invalid embedding ID")
        values = []
        for start, size, width in self._spans:
            raw = b"".join(os.pread(self._file.fileno(), size, start + size * i) for i in ids)
            if len(raw) != size * len(ids):
                raise EOFError("truncated embedding")
            x = mx.array(np.frombuffer(raw, dtype="<u4" if width == 4 else "<u2"))
            if width == 2:
                x = x.view(mx.bfloat16)
            values.append(x.reshape(len(ids), -1))
        self.requested += len(ids) * self.row_bytes
        rows = mx.dequantize(*values, group_size=self.group_size, bits=self.bits, mode="affine")
        return rows.reshape(*inputs.shape, -1)

    def close(self):
        self._file.close()
