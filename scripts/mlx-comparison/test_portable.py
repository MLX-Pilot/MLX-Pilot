"""No downloads, no server, no generated code."""
import json
import tempfile
import unittest
from pathlib import Path

from muse_direct import direct_template
from omlx_text import prepare


class PortableTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def test_only_generation_recipient_changes(self):
        original = b"to=self<|message|> {{ '<|start|>assistant' }}"
        marker = b"tokenizer.chat_template"
        header = (b"GGUF" + len(marker).to_bytes(8, "little") + marker
                  + (8).to_bytes(4, "little") + len(original).to_bytes(8, "little"))
        gguf = self.root / "test.gguf"
        gguf.write_bytes(header + original)
        self.assertEqual(direct_template(gguf),
                         "to=self<|message|> {{ '<|start|>assistant to=user<|message|>' }}")
        self.assertEqual(gguf.read_bytes(), header + original)
        for invalid in (header, header + original[:-1], header + original + header + original,
                        header + original.replace(b"assistant", b"something")):
            gguf.write_bytes(invalid)
            with self.assertRaises(ValueError):
                direct_template(gguf)

    def test_private_omlx_settings(self):
        source = self.root / "weights"
        source.mkdir()
        config = source / "config.json"
        config.write_text('{"model_type":"qwen4_moe","quantization":{"bits":3}}')
        (source / "model.safetensors").touch()
        for draft in (None, source):
            base = self.root / ("spec" if draft else "plain")
            prepare(base, source, draft)
            settings = json.loads((base / "model_settings.json").read_text())
            model, = (base / "models").iterdir()
            options = settings["models"][model.name]
            self.assertEqual(bool(options.get("dflash_enabled")), bool(draft))
            self.assertTrue(options["qwen4_ple_ssd_offload"])
            self.assertTrue((model / "model.safetensors").is_symlink())
            self.assertFalse((model / "config.json").is_symlink())
            self.assertEqual((model / "config.json").read_bytes(), config.read_bytes())
            self.assertFalse((source / "model_settings.json").exists())
        config.write_text('{"model_type":"other"}')
        with self.assertRaises(ValueError):
            prepare(self.root / "other", source, None)

    def test_muse_template_only_changes_private_state(self):
        source = self.root / "weights"
        source.mkdir()
        (source / "config.json").write_text('{"model_type":"muse_glimmer","quantization":{"bits":4}}')
        original = source / "chat_template.jinja"
        original.write_text("original")
        direct = self.root / "direct.jinja"
        direct.write_text("<|start|>assistant to=user<|message|>")
        base = self.root / "private"
        prepare(base, source, None, direct)
        model, = (base / "models").iterdir()
        settings = json.loads((base / "model_settings.json").read_text())["models"][model.name]
        self.assertEqual(settings["model_type_override"], "llm")
        self.assertEqual((model / original.name).read_text(), direct.read_text())
        self.assertEqual(original.read_text(), "original")
        with self.assertRaises(ValueError):
            prepare(self.root / "wrong", source, source, direct)

    def test_oracle_chooses_groups_independently_per_position(self):
        import numpy as np
        from muse_groups import errors

        parts = np.zeros((8, 2, 8))
        parts[:, 0, :] = np.eye(8)
        parts[6:, 1, 0] = 1
        target = parts.sum(axis=0)
        stats = errors(target, parts)
        self.assertEqual(stats["all"]["maximum"], 0)
        self.assertAlmostEqual(stats["best_2"]["maximum"], (6 / 8) ** 0.5)
        self.assertAlmostEqual(stats["best_2"]["median"], (6 / 8) ** 0.5 / 2)
        self.assertAlmostEqual(stats["best_4"]["maximum"], (4 / 8) ** 0.5)
        with self.assertRaises(ValueError):
            errors(np.zeros_like(target), parts)
