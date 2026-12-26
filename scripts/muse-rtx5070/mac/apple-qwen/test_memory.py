"""Integration contracts without MLX, network or real model data."""
import contextlib
import io
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import serve
import replay
from q53 import residency


class Admission(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.source = self.root / "qmlx"
        self.source.mkdir()
        self.config = self.source / "config.json"
        self.cfg = dict(model_type="qwen4_moe", quantization=dict(bits=3, group_size=64),
                        text_config=dict(num_hidden_layers=40, num_experts=256, num_experts_per_tok=8,
                                         full_attention_interval=4, num_key_value_heads=2,
                                         head_dim=256, indexer_head_dim=128))
        self.config.write_text(json.dumps(self.cfg))
        self.shard = self.source / "model.safetensors"
        lengths = {f"model.layers.{i}.mlp.switch_mlp.w{j}": 256
                   for i in range(40) for j in range(9)}
        lengths.update({f"model.ple.ple_embedding.ngram_embedding.{i}": 512 for i in range(48)})
        lengths.update({f"other.{i}": 4 for i in range(1863)})
        header, end = {}, 0
        for key, n in lengths.items():
            header[key] = dict(dtype="U8", shape=[n], data_offsets=[end, end + n])
            end += n
        raw = json.dumps(header).encode()
        self.shard.write_bytes(len(raw).to_bytes(8, "little") + raw + bytes(end))
        (self.source / "model.safetensors.index.json").write_text(
            json.dumps(dict(weight_map=dict.fromkeys(header, self.shard.name))))
        self.args = SimpleNamespace(weights=self.source, port=18487, draft=None, profile="hc3-high",
                                    resident=None, context=4096, chunk_mib=None,
                                    chunked_load=False, allow_kv8=False)

    def plan(self, **overrides):
        decision = dict(action="load", estimated_peak_bytes=2**30, budget_bytes=2**31,
                        resident_slots=232, context=4096, largest_tensor_bytes=256,
                        manual_chunk=False, chunk_bytes=128 << 20, kv_bits=16)
        decision.update(overrides)
        with patch.object(serve.subprocess, "run", return_value=SimpleNamespace(
                stdout=json.dumps(decision))) as run:
            plan = serve.memory_plan(self.args)
            self.assertEqual(run.call_args.args[0], [serve.WATCH, "--plan"])
            self.request = json.loads(run.call_args.kwargs["input"])
            return plan

    def test_payload_excludes_ple_and_respects_high_and_source(self):
        plan = self.plan()
        self.assertEqual(self.request, dict(bits=3, other_bytes=4 * 1863, expert_bytes=360 * 256,
                                           largest_tensor_bytes=256, context=4096, resident_slots=None,
                                           allow_kv8=False, chunk_bytes=None, kv_bits=None))
        entry = serve.settings(self.root / "tmp", self.args, plan)
        self.assertTrue(entry["qwen4_ple_ssd_offload"])
        self.assertTrue(entry["enable_thinking"])
        self.assertEqual(entry["chat_template_kwargs"]["reasoning_effort"], "high")
        self.assertEqual(entry["moe_expert_offload_resident_fraction"], 232 / 256)
        self.assertNotIn("turboquant_kv_enabled", entry)
        self.assertFalse((self.source / "model_settings.json").exists())

    def test_layout_drift_extra_shard_and_truncation_are_rejected(self):
        self.config.write_text(json.dumps(dict(self.cfg, text_config={})))
        with self.assertRaises(ValueError):
            residency.inspect(self.source, for_plan=True)
        self.config.write_text(json.dumps(self.cfg))
        extra = self.source / "unused.safetensors"
        extra.touch()
        with self.assertRaises(ValueError):
            residency.inspect(self.source, for_plan=True)
        extra.unlink()
        self.shard.write_bytes(self.shard.read_bytes()[:-1])
        with self.assertRaises(ValueError):
            residency.inspect(self.source, for_plan=True)

    def test_fixed_kv_residency_context_and_chunks(self):
        self.args.context, self.args.resident, self.args.chunk_mib = 8192, 0.75, 64
        for bits in (4, 8):
            self.args.profile = f"kv{bits}"
            plan = self.plan(kv_bits=bits, context=8192, resident_slots=192,
                             manual_chunk=True, chunk_bytes=64 << 20)
            entry = serve.settings(self.root / str(bits), self.args, plan)
            self.assertEqual(entry["max_context_window"], 8192)
            self.assertEqual(entry["turboquant_kv_scheme"], f"affine{bits}")
            self.assertTrue(entry["turboquant_skip_last"])
            self.assertEqual(self.request["resident_slots"], 192)
            self.assertEqual(self.request["chunk_bytes"], 64 << 20)
        self.args.allow_kv8 = True
        with self.assertRaises(ValueError):
            serve.memory_plan(self.args)

    def test_reject_silent_reductions(self):
        self.args.resident, self.args.chunked_load = 1, True
        expected = dict(manual_chunk=True, chunk_bytes=256 << 20, resident_slots=256)
        self.plan(**expected)
        for change in (dict(resident_slots=232), dict(kv_bits=8), dict(context=2048),
                       dict(chunk_bytes=128 << 20), dict(manual_chunk=False),
                       dict(largest_tensor_bytes=255), dict(estimated_peak_bytes=3 << 30)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.plan(**(expected | change))

    def test_lazy_load_rechecks_only_if_delayed_and_never_relaxes(self):
        plan = self.plan(resident_bytes=12345)
        with patch.object(serve.time, "monotonic", return_value=10), \
                patch.object(serve, "memory_plan", return_value=dict(action="defer")) as check:
            self.assertIs(serve.refresh_plan(self.args, plan, 7), plan)
            check.assert_not_called()
            with self.assertRaises(RuntimeError):
                serve.refresh_plan(self.args, plan, 1)
            check.return_value = dict(plan, manual_chunk=True, budget_bytes=4 << 30)
            self.assertEqual(serve.refresh_plan(self.args, plan, 1), plan)

    def test_defer_and_plan_only_create_no_profile_or_server(self):
        self.cfg["quantization"]["bits"] = 4
        self.config.write_text(json.dumps(self.cfg))
        for option in ("--plan-only", "--adaptive-memory"):
            args = ["serve", "--weights", str(self.source), "--profile", "experts", option]
            with patch.object(sys, "argv", args), patch.object(os, "umask"), \
                    patch.object(serve, "memory_plan", return_value=dict(action="defer")) as plan, \
                    patch.object(serve.tempfile, "TemporaryDirectory") as tmp, \
                    contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as exit:
                serve.run()
            self.assertEqual(exit.exception.code, 75)
            self.assertEqual(plan.call_args.args[0].resident, 0.75)
            tmp.assert_not_called()
        with patch.object(sys, "argv", args[:-1] + ["--plan-only"]), patch.object(os, "umask"), \
                patch.object(serve, "memory_plan", return_value=dict(action="load")), \
                patch.object(serve, "launch") as launch, contextlib.redirect_stdout(io.StringIO()):
            serve.run()
            launch.assert_not_called()

    def test_replay_opt_in_preserves_legacy_profiles(self):
        def command(*flags):
            return replay.mlx_server("mxq", list(flags), "1234")
        old = command("chunks", "hc3", "high")
        self.assertNotIn("--adaptive-memory", old)
        self.assertIn("hc3-high", old)
        self.assertEqual(command("auto", "chunks", "hc3", "high"),
                         old[:-1] + ["--adaptive-memory", "--chunked-load"])
        self.assertIn(str(204 / 256), command("auto", "bit4", "experts", "r204"))
        for flags in (["auto"], ["mtp"], ["dflash"], ["staged"], ["bit4", "experts", "r232"]):
            with self.assertRaises(ValueError):
                command("auto", *flags)

    def test_replay_requires_execution_evidence_and_keeps_watch_failures(self):
        log = self.root / "server.log"
        plan = dict(action="load", resident_slots=192, chunk_bytes=128,
                    largest_tensor_bytes=180, budget_bytes=4096)
        staged = dict(offload_bytes=1000, batches=10, weight_bytes=500,
                      peak_bytes=3000, max_group_bytes=180)
        header = "Q4_MEMORY " + json.dumps(plan) + "\n"
        good = header + "Q4_STAGED " + json.dumps(staged) + "\n"
        for text, status, code, expected in (
            (header, "ok", 0, "invalid memory evidence"),
            (good, "ok", 0, "ok"),
            (good.replace("1000", "0"), "ok", 0, "invalid memory evidence"),
            (header + "Q4_STAGED {", "critical", 42, "critical"),
            ('Q4_MEMORY {"action":"defer"}', "failed", 75, "deferred"),
        ):
            log.write_text(text)
            meta = dict(status=status)
            replay.record_memory(meta, log, code)
            self.assertEqual(meta["status"], expected)
            if expected == "ok":
                self.assertEqual(meta["memory_load"], staged)


if __name__ == "__main__":
    unittest.main()
