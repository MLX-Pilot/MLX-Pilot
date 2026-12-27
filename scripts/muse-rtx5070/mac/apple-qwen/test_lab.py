"""No MLX/GPU, network or real weights required."""
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest

import effort
import evidence
import hc3
import local
import mtp
import serve
from staged import batches


class Lab(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "original"
        self.source.mkdir()
        self.cfg = dict(model_type="qwen4_moe", num_hidden_layers=40, num_experts=256,
                        num_experts_per_tok=8, mtp_num_hidden_layers=1,
                        quantization=dict(bits=3, group_size=64))
        (self.source / "config.json").write_text(json.dumps(self.cfg))
        (self.source / "model.safetensors").touch()
        self.index = self.source / "model.safetensors.index.json"
        self.index.write_text(json.dumps({"weight_map": {"model.layers.0": "a"}}))

    def args(self, profile, **kw):
        opts = dict(weights=self.source, port=18487, draft=None, profile=profile, resident=0.75)
        opts.update(kw)
        return SimpleNamespace(**opts)

    def test_weight_batches(self):
        xs = [SimpleNamespace(nbytes=n) for n in (0, 4, 6, 2, 11, 2)]
        self.assertEqual(list(batches(xs, 10)), [xs[1:3], xs[3:4], xs[4:5], xs[5:]])
        with self.assertRaises(ValueError):
            list(batches(xs, 0))

    def test_missing_mtp_is_not_deduced_from_config(self):
        args = self.args("mtp")
        with self.assertRaises(ValueError):
            serve.validate(args, serve.inventory(self.source))
        self.index.write_text(json.dumps({"weight_map": {"model.mtp.layers.0.w": "a"}}))
        serve.validate(args, serve.inventory(self.source))
        self.assertTrue(serve.settings(self.root / "tmp", args)["mtp_enabled"])

    def test_no_expert_cache_below_top_k(self):
        for p in (0, -1, 1, 1.5, 1/256):
            with self.assertRaises(ValueError):
                serve.validate(self.args("experts", resident=p), serve.inventory(self.source))

    def test_only_private_profiles(self):
        for name in ("base", "low", "experts", "dflash", "hc3", "hc3-high", "hc3-dflash"):
            draft = self.source if name.endswith("dflash") else None
            args = self.args(name, draft=draft)
            serve.validate(args, serve.inventory(self.source))
            opt = serve.settings(self.root / name, args)
            self.assertTrue(opt["qwen4_ple_ssd_offload"])
            self.assertEqual(opt.get("moe_expert_offload_enabled", False), name == "experts")
            self.assertEqual(opt.get("dflash_enabled", False), bool(draft))
            self.assertEqual(opt.get("enable_thinking"), name in ("low", "hc3-high"))
            if name == "hc3-high":
                self.assertEqual(opt["chat_template_kwargs"], {"reasoning_effort": "high"})
            self.assertEqual(json.loads((self.source / "config.json").read_text()), self.cfg)
            self.assertFalse((self.source / "model_settings.json").exists())

    def test_effort(self):
        head = "<|im_start|>system\nReasoning effort is set to high."
        tail = "<|im_start|>assistant\n<think>"
        effort.audit(head, tail, True, "high")
        effort.audit(head.replace("high", "off"), tail + "</think>", False, "off")
        for args in [(head, tail, False), (head, tail + "</think>", True),
                     (head.replace("high", "low"), tail, True), ("bad", tail, True)]:
            with self.assertRaises(ValueError):
                effort.audit(*args, "high")
        with self.assertRaises(ValueError):
            serve.validate(self.args("hc3-high"), {"bits": 4})

    def test_qsa_kv_setting_and_conversion(self):
        for bits in (4, 8):
            name = f"kv{bits}"
            opt = serve.settings(self.root / name, self.args(name))
            self.assertEqual(opt["turboquant_kv_bits"], bits)
            self.assertEqual(opt["turboquant_kv_scheme"], f"affine{bits}")
            self.assertTrue(opt["turboquant_skip_last"])
            self.assertTrue(opt["turboquant_kv_enabled"])
            logs = (
                f"affine{bits}: converted 9/40 cache layers to {bits}.0-bit, skipped last KVCache layer",
                f"affine{bits}: 9/40 cache layers set to {bits}.0-bit, skipped last KVCache layer",
            )
            for log in logs:
                self.assertEqual(evidence.parse(log, [])["metadata"]["kv"], [
                    dict(bits=bits, converted=9, layers=40, skip_last=True)])
            with self.assertRaises(ValueError):
                evidence.parse(logs[0].replace("9/40", "41/40"), [])

    def test_reject_mixed_drafts(self):
        for name in ("experts", "base", "mtp"):
            with self.assertRaises(ValueError):
                serve.validate(self.args(name, draft=self.source), serve.inventory(self.source))

    def test_mtp_layout_checks(self):
        original = dict(text_config=dict(rope_parameters=dict(rope_type="default"), layers=40))
        same = dict(text_config=dict(rope_parameters=dict(type="default"), layers=40))
        self.assertEqual(mtp.normalize(original), mtp.normalize(same))
        self.assertEqual(same["text_config"]["rope_parameters"], {"type": "default"})
        with self.assertRaises(ValueError):
            mtp.normalize(dict(text_config=dict(rope_parameters=dict(type="default", rope_type="mixed"))))
        with self.assertRaises(ValueError):
            mtp.model_header({}, {})

    def test_mtp_norm_conversion(self):
        convert = mtp.preserve_residuals(lambda _, values: {k: v - 1 for k, v in values.items()})
        head = {f"mtp.{i}": i for i in range(76)}
        base = {"model.layers.0.norm": 1.25}
        with self.assertRaises(ValueError):
            convert(None, base)
        self.assertEqual(convert(None, {**base, **head}), {"model.layers.0.norm": 0.25, **head})

    def test_direct_gamma_rounding(self):
        # 0, -0.5, 0.00390625, 0.01171875. Last two are ties around 1.0.
        raw = bytes.fromhex("0000 00bf 803b 403c")
        self.assertEqual(mtp.direct_gamma(raw), bytes.fromhex("803f 003f 803f 823f"))
        with self.assertRaises(ValueError):
            mtp.direct_gamma(bytes.fromhex("807f"))

    def test_nested_text_metadata(self):
        cfg = self.cfg.copy()
        cfg["text_config"] = {k: cfg.pop(k) for k in ("num_hidden_layers", "num_experts", "num_experts_per_tok")}
        (self.source / "config.json").write_text(json.dumps(cfg))
        info = serve.inventory(self.source)
        self.assertEqual((info["experts"], info["top_k"], info["layers"]), (256, 8, 40))

    def test_invalid_target_cannot_overwrite_existing_files(self):
        output = self.root / "existing"
        output.write_bytes(b"precious")
        with self.assertRaises(ValueError):
            mtp.link(self.source, self.source, output)
        self.assertEqual(output.read_bytes(), b"precious")

    def test_local_contract(self):
        body = dict(model=serve.MODEL, temperature=0, stream=True, max_tokens=128,
                    chat_template_kwargs=dict(reasoning_effort="off", enable_thinking=False),
                    messages=[dict(role="user", content="hello")])
        local.validate(body, serve.MODEL)
        for changes in (dict(max_tokens=4097), dict(max_tokens=True), dict(temperature=1),
                        dict(tools=["bad"]), dict(seed=99), dict(messages=[]),
                        dict(chat_template_kwargs={"reasoning_effort": "low"})):
            with self.assertRaises(ValueError):
                local.validate(dict(body, **changes), serve.MODEL)

    def test_hc3_change_is_pinned(self):
        with self.assertRaises(ValueError):
            hc3.extend("unrecognized", "layout")
        token = "if (bits == 4)"
        header, tg = hc3.extend("bits == 5 ? 8 :" + token * 2, token)
        self.assertIn("bits == 3 || bits == 5", header)
        self.assertEqual(header.count(hc3.DOT), 1)
        self.assertIn(hc3.READ, tg)

    def test_expert_and_drafting_parsing(self):
        log = """
        Qwen4-Exp Lightning MTP enabled for PRIVATE (checkpoint layout: mtp.)
        Q4_HC3 fused_forward 3 3 64 64
        MoE offload: request=PRIVATE hit_rate=90.0% hits=9 misses=1 fetched=1.2 MB prompt=14 output=63
        MTP[0] finish=parked tokens=31 cycles=10 speed accept=8/13
        Chat completion: model=Qwen4-35B-A3B-3bit-text, 64 tokens in 2s, prompt: 14, finish_reason=length
        """
        raw = dict(id="short-0", answer="PRIVATE", prompt_tokens=14, tokens=64)
        parsed = evidence.parse(log, [raw])
        self.assertNotIn("PRIVATE", json.dumps(parsed))
        self.assertEqual(parsed["metadata"]["draft"]["kind"], "mtp")
        self.assertEqual(parsed["requests"][0]["segments"][0]["accepted"], 8)
        self.assertEqual(parsed["requests"][0]["expert_cache"]["hits"], 9)
        with self.assertRaises(ValueError):
            evidence.parse(log, [])
        with self.assertRaises(ValueError):
            evidence.parse(log.replace("8/13", "14/13"), [raw])
        with self.assertRaises(ValueError):
            evidence.parse(log, [dict(raw, tokens=61)])


if __name__ == "__main__":
    unittest.main()
