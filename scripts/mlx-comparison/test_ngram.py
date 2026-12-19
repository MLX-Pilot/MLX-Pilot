"""Tiny Qwen4 PLE parity checks. No model download or full checkpoint needed."""

import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

import mlx.core as mx
import mlx.nn as nn
from mlx.utils import tree_flatten
from mlx_lm.models.cache import ArraysCache
from mlx_lm.models.qwen4_exp.layers import NGramEmbedding

from ngram import offload


class PagedEmbeddingTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        args = SimpleNamespace(
            ngram_size=3, heads_per_ngram=2, eos_token_id=0, ple_embed_dim=512,
            ngram_vocab_size_base=17, vocab_size=256, seed=42,
        )
        self.ple = NGramEmbedding(args, ple_layer_index=0)
        self.ple.set_dtype(mx.bfloat16)
        nn.quantize(self.ple, bits=3, group_size=64)
        self.model = nn.Module()
        self.model.model = nn.Module()
        layer = nn.Module()
        layer.ple = nn.Module()
        layer.ple.ple_embedding = self.ple
        self.model.model.layers = [nn.Module(), layer]
        self.weights = dict(tree_flatten(self.model.parameters()))

    def save(self):
        # Split within heads to exercise tensor lookup across shards.
        pairs = list(self.weights.items())
        for i in (0, 1):
            mx.save_safetensors(str(self.path / f"model-{i}.safetensors"), dict(pairs[i::2]))

    def sequences(self):
        cache = ArraysCache(4)
        ple = self.model.model.layers[1].ple.ple_embedding
        prompt = ple(mx.array([[1, 7, 0, 9], [1, 7, 7, 9]]), cache)
        step = ple(mx.array([[8], [8]]), cache)
        mx.eval(prompt, step)
        return prompt, step

    def test_native_prefill_and_cached_decode_are_bit_exact(self):
        self.save()
        expected = self.sequences()
        self.assertEqual(offload(self.model, self.path), sum(t.nbytes for t in self.weights.values()))
        mx.eval(self.model.parameters())
        self.assertFalse(tree_flatten(self.model.parameters()))
        for reference, actual in zip(expected, self.sequences(), strict=True):
            self.assertEqual(actual.dtype, mx.bfloat16)
            self.assertTrue(mx.array_equal(reference.view(mx.uint16), actual.view(mx.uint16)))

    def test_grouped_prefill_and_cached_decode_are_bit_exact(self):
        self.save()
        expected = self.sequences()
        offload(self.model, self.path, grouped=True)
        mx.eval(self.model.parameters())
        self.assertFalse(tree_flatten(self.model.parameters()))
        for reference, actual in zip(expected, self.sequences(), strict=True):
            self.assertEqual(actual.dtype, mx.bfloat16)
            self.assertTrue(mx.array_equal(reference.view(mx.uint16), actual.view(mx.uint16)))

    def test_missing_head_tensor_preserves_all_native_heads(self):
        del self.weights["model.layers.1.ple.ple_embedding.ngram_embedding.3.biases"]
        self.save()
        with self.assertRaisesRegex(ValueError, "3.biases"):
            offload(self.model, self.path)
        for head in self.ple.ngram_embedding:
            self.assertIsInstance(head, nn.QuantizedEmbedding)


if __name__ == "__main__":
    unittest.main()
