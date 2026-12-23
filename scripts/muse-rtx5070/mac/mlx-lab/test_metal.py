"""Exercise the real MLX backend with a small Muse on an otherwise idle Mac."""
import unittest
import unittest.mock
from pathlib import Path
from tempfile import TemporaryDirectory

import mlx.core as mx
import mlx.nn as nn
from mlx.utils import tree_flatten
from mlx_lm.models.cache import RotatingKVCache
from mlx_lm.models.muse_glimmer import Model, ModelArgs

from assistant import Model as Draft, ModelConfig, Target, quantize, speculate
from engine import Engine, Ring, fuse, lookup, make_cache, rollback


def small(bits=4, bf16=False):
    mx.random.seed(42)
    args = ModelArgs(num_hidden_layers=4, hidden_size=128, num_attention_heads=2,
                     num_key_value_heads=1, head_dim=64, intermediate_size=384,
                     sliding_window=8, vocab_size=512)
    m = Model(args)
    if bf16:
        m.set_dtype(mx.bfloat16)
    nn.quantize(m, group_size=64, bits=bits)
    m.eval()
    mx.eval(m.parameters())
    return m


class Kernels(unittest.TestCase):
    def test_lazy_embedding_rows(self):
        import json
        from rows import EmbeddingRows
        for bits in (2, 3, 4):
            with self.subTest(bits=bits), TemporaryDirectory() as folder:
                path = Path(folder)
                previous = small(bits=bits, bf16=True).model.embed_tokens
                weights = {EmbeddingRows.prefix + k: v for k, v in tree_flatten(previous.parameters())}
                mx.save_safetensors(str(path / "tiny.safetensors"), weights)
                (path / "model.safetensors.index.json").write_text(json.dumps({
                    "weight_map": {k: "tiny.safetensors" for k in weights}}))
                rows = EmbeddingRows(path, previous)
                try:
                    x = mx.array([[0, 511, 20], [11, 11, 1]])
                    self.assertTrue(mx.array_equal(previous(x), rows(x)).item())
                    self.assertEqual(rows.requested, 6 * rows.row_bytes)
                    self.assertEqual(rows.parameters(), {})
                    with self.assertRaises(ValueError):
                        rows(mx.array([512]))
                finally:
                    rows.close()

    def test_mixed_cache_and_quantization_profiles(self):
        for bits in (2, 3, 4):
            kv = {}
            counts = {}
            for profile in ("baseline", "fused", "kv8", "ring8", "serial", "lookup"):
                with self.subTest(bits=bits, profile=profile):
                    m = small(bits, bf16=True)
                    if profile.startswith("fused"):
                        fuse(m)
                    engine = Engine.__new__(Engine)
                    engine.profile = profile
                    engine.step, engine.window, engine.p_min = 4, 3, 0.4
                    engine.draft = None
                    engine.model = m
                    engine.load_peak = mx.get_peak_memory()
                    stats = {}
                    prompt = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
                    ids = list(engine.generate(prompt, 12, stats))
                    self.assertEqual(len(ids), 12)
                    self.assertGreater(stats["predicted_per_second"], 0)
                    kv[profile] = stats["kv_bytes"]
                    counts[profile] = ids
            self.assertGreater(kv["baseline"], kv["kv8"])
            self.assertGreater(kv["kv8"], kv["ring8"])
            self.assertEqual(counts["serial"], counts["lookup"])

    def test_packed_projections(self):
        m = small()
        ids = mx.array([[47, 23, 5, 19, 17, 95, 87, 139]])
        first = m(ids, cache=m.make_cache())
        mx.eval(first)
        fuse(m)
        second = m(ids, cache=m.make_cache())
        self.assertTrue(mx.allclose(first, second, atol=2e-4, rtol=1e-4).item())
        self.assertTrue(mx.array_equal(mx.argmax(first, -1), mx.argmax(second, -1)).item())

    def test_native_limitation(self):
        with self.assertRaises(NotImplementedError):
            RotatingKVCache(8).to_quantized(bits=8)

    def test_packed_ring_and_wraparound(self):
        ring = Ring(RotatingKVCache(8))
        ref = RotatingKVCache(8)
        for length in [4, 5, 1, 1, 1, 3, 1, 1, 1]:
            k = mx.random.normal((1, 2, length, 64))
            v = mx.random.normal((1, 2, length, 64))
            packed = ring.update_and_fetch(k, v)
            raw = ref.update_and_fetch(k, v)
            for actual, expected in zip(packed, raw, strict=True):
                full = mx.dequantize(*actual, bits=8, group_size=64)
                self.assertLess(mx.max(mx.abs(full - expected)).item(), .025)
            self.assertEqual(ring.offset, ref.offset)
            self.assertLess(ring.nbytes, ref.nbytes)

    def test_profiles_cross_window(self):
        m = small()
        for profile, expected in [("baseline", 0), ("kv8", 1), ("ring8", 4)]:
            caches = make_cache(m, profile)
            self.assertEqual(sum(hasattr(c, "bits") for c in caches), expected)
            for block in [[1, 2, 3, 4, 5], [8, 17, 3, 2, 1], [25]]:
                scores = m(mx.array([block]), cache=caches)
                self.assertTrue(mx.all(mx.isfinite(scores)).item())

    def test_lookup_with_real_rejections(self):
        m = small()
        prompt = [1, 2, 3] * 5
        stats = {}
        ref = list(lookup(m, prompt, m.make_cache(), 10, 4, {}, 0))
        # Force a suffix match and at least one deterministic wrong guess.
        prefix = [ref[0], 99, 2, 3, *prompt]
        with unittest.mock.patch("engine.proposal", side_effect=lambda h, n: [511] * n):
            got = list(lookup(m, prefix, m.make_cache(), 12, 3, stats, 3))
        expected = list(lookup(m, prefix, m.make_cache(), 12, 3, {}, 0))
        self.assertEqual(got, expected)
        self.assertGreater(stats["draft_n"], stats["draft_n_accepted"])

    def test_teacher_taps_and_ids(self):
        model = small()
        target = Target(model, [1, 3])
        ids = [10, 1, 7, 43, 18, 78, 98]
        actual_hidden, actual = target.forward(ids, model.make_cache())
        caches = model.make_cache()
        expected = model(mx.array([ids]), cache=caches)
        self.assertEqual(actual.tolist(), mx.argmax(expected[0], axis=-1).tolist())
        trace = []
        h = model.model.embed_tokens(mx.array([ids]))
        h = mx.fast.rms_norm(h, None, model.model.embed_eps)
        for i, layer in enumerate(model.layers):
            h = layer(h, mask="causal")
            if i in (1, 3):
                trace.append(h)
        self.assertTrue(mx.allclose(mx.concatenate(trace, axis=-1), actual_hidden).item())

    def test_derived_assistant(self):
        cfg = ModelConfig(hidden_size=128, intermediate_size=384, num_hidden_layers=5,
                          num_attention_heads=2, num_key_value_heads=1, head_dim=64,
                          block_size=4, num_target_layers=8, vocab_size=512,
                          mask_token_id=500, conv_kernel_size=2, conv_group_size=16,
                          selector_rank=64, selector_top_k=16, target_layer_ids=[1, 3, 5, 6, 7],
                          layer_types=["sliding_attention"] * 5, sliding_window=8)
        draft = Draft(cfg)
        draft.set_dtype(mx.bfloat16)
        quantize(draft)
        expected = dict(tree_flatten(draft.parameters()))
        self.assertEqual(sum(k.endswith(".scales") for k in expected), 47)
        with TemporaryDirectory() as root:
            path = str(Path(root) / "test.safetensors")
            mx.save_safetensors(path, expected)
            restored = Draft(cfg)
            quantize(restored)
            restored.load_weights(path, strict=True)
            for name, t in tree_flatten(restored.parameters()):
                self.assertTrue(mx.array_equal(expected[name], t).item())

    def test_dflash2_verifier(self):
        model = small()
        cfg = ModelConfig(hidden_size=128, intermediate_size=384, num_hidden_layers=2,
                          num_attention_heads=2, num_key_value_heads=1, head_dim=64,
                          block_size=4, num_target_layers=4, vocab_size=512,
                          mask_token_id=500, conv_kernel_size=2, conv_group_size=16,
                          selector_rank=64, selector_top_k=16, target_layer_ids=[1, 3],
                          layer_types=["sliding_attention"] * 2, sliding_window=8)
        draft = Draft(cfg)
        quantize(draft)
        mx.eval(draft.parameters())
        prompt = [1, 2, 3, 4, 5, 6, 7, 8, 21, 42, 17, 22]
        expected = list(lookup(model, prompt, model.make_cache(), 16, 4, {}, 0))
        for cutoff in [0, 1]:
            stats = {}
            tokens = list(speculate(model, draft, prompt, model.make_cache(), 16,
                                    4, stats, 3, cutoff))
            self.assertEqual(tokens, expected)
            if cutoff == 0:
                self.assertGreater(stats["draft_n"], stats["draft_n_accepted"])
            else:
                self.assertEqual(stats["draft_n"], 0)

    def test_rejecting_after_local_ring_wrap(self):
        c = RotatingKVCache(8)
        for length in [6, 1, 1, 1, 1]:
            x = mx.full((1, 2, length, 64), 1.0)
            c.update_and_fetch(x, x)
        trial = mx.array([[[[float(i)] * 64 for i in [2, 3, 4, 5]]] * 2])
        c.update_and_fetch(trial, trial)
        rollback([c], 2)
        self.assertEqual(c.offset, 12)
        next_x = mx.full((1, 2, 1, 64), 6.0)
        k, _ = c.update_and_fetch(next_x, next_x)
        self.assertEqual(sorted(k[0, 0, :, 0].tolist()), [1, 1, 1, 1, 1, 2, 3, 6])


if __name__ == "__main__":
    unittest.main()
