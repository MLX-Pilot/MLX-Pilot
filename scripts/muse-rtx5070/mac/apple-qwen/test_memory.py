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
    def test_builder_preferences_round_trip_without_telemetry_or_untrusted_flags(self):
        options = dict(bits=4, context=8192, chunk_mib=128, resident_slots=192,
                       kv_bits=8, allow_kv8=False)
        name = "mxq-auto-bit4-kv8"
        cmd = replay.mlx_server("mxq", name.split("-")[1:], "18000")
        cmd += replay.preview_args(name, options)
        self.assertIn("kv8", cmd)
        self.assertIn("--adaptive-memory", cmd)
        self.assertEqual(cmd[-6:], ["--context", "8192", "--resident", "0.75", "--chunk-mib", "128"])
        for changes in (dict(bits=3), dict(context=1), dict(kv_bits=4), dict(resident_slots=True),
                        dict(budget_bytes=1), dict(weights="/tmp"), dict(chunk_mib=96),
                        dict(allow_kv8=True), dict(context="--inspect")):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                replay.preview_args(name, options | changes)
        auto = dict(bits=3, context=16384, chunk_mib=None, resident_slots=None,
                    kv_bits=None, allow_kv8=True)
        self.assertEqual(replay.preview_args("mxq-auto", auto), ["--context", "16384", "--allow-kv8"])
        for other in ("strata", "mxq", "mxq-auto-mtp", "mxq-auto-dflash"):
            with self.assertRaises(ValueError):
                replay.preview_args(other, auto)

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
        decision.setdefault("resident_bytes", 4 * 1863 + 360 * decision["resident_slots"])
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

    def test_lazy_load_always_rechecks_and_never_relaxes(self):
        plan = self.plan()
        with patch.object(serve, "memory_plan", return_value=dict(action="defer")) as check:
            with self.assertRaises(RuntimeError):
                serve.refresh_plan(self.args, plan)
            check.assert_called_once_with(self.args, plan)
            check.return_value = dict(plan, manual_chunk=True, budget_bytes=4 << 30)
            self.assertEqual(serve.refresh_plan(self.args, plan), plan)
            for change in (dict(resident_bytes=123), dict(context=8192), dict(kv_bits=8),
                           dict(estimated_peak_bytes=3 << 30, budget_bytes=4 << 30)):
                check.return_value = dict(plan, **change)
                with self.assertRaises(RuntimeError):
                    serve.refresh_plan(self.args, plan)

    def test_only_confirmed_deferrals_and_critical_precedence(self):
        path = self.root / "server.log"
        marker = 'MLX Pilot Metal admission {"action":"defer","reason":"arena_floor"}\n'
        for body, code, status, expected in [
                (marker, 75, "failed", "deferred"), (marker + marker, 75, "failed", "failed"),
                (marker, 42, "failed", "failed"), (marker, 75, "critical", "critical"),
                ("", 75, "failed", "failed")]:
            path.write_text(body)
            meta = dict(status=status)
            replay.record_strata_admission(meta, path, code)
            self.assertEqual(meta["status"], expected)
        for code, expected in ((-2, "cancelled"), (42, "critical")):
            meta = dict(status="cancelled")
            replay.finish_watch(SimpleNamespace(wait=lambda timeout: code), meta)
            self.assertEqual(meta["status"], expected)

    def test_quantization_mismatch_rejected_before_probe_and_at_refresh(self):
        self.args.expected_bits = 4
        with self.assertRaisesRegex(ValueError, "quantization"):
            serve.validate(self.args, serve.inventory(self.source))
        with self.assertRaisesRegex(ValueError, "quantization"):
            serve.memory_plan(self.args)

    def test_refresh_recomputes_auto_chunks_without_relaxing_them(self):
        prior = self.plan()
        for size in (64, 256):
            fresh = dict(prior, chunk_bytes=size << 20)
            with patch.object(serve.subprocess, "run", return_value=SimpleNamespace(
                    stdout=json.dumps(fresh))) as run:
                decision = serve.refresh_plan(self.args, prior)
            self.assertIsNone(json.loads(run.call_args.kwargs["input"])["chunk_bytes"])
            self.assertEqual(decision["chunk_bytes"], min(128, size) << 20)
            self.assertFalse(decision["manual_chunk"])
        with patch.object(serve, "memory_plan", return_value=fresh), self.assertRaises(RuntimeError):
            serve.refresh_plan(self.args, dict(prior, manual_chunk=True))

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
                         old[:-1] + ["--adaptive-memory", "--expected-bits", "3", "--chunked-load"])
        self.assertIn(str(204 / 256), command("auto", "bit4", "experts", "r204"))
        for flags in (["auto"], ["mtp"], ["dflash"], ["staged"], ["bit4", "experts", "r232"]):
            with self.assertRaises(ValueError):
                command("auto", *flags)

    def test_replay_requires_execution_evidence_and_keeps_watch_failures(self):
        log = self.root / "server.log"
        plan = dict(action="load", resident_slots=192, chunk_bytes=128, context=4096,
                    largest_tensor_bytes=180, budget_bytes=4096)
        staged = dict(offload_bytes=1000, batches=10, weight_bytes=500,
                      peak_bytes=3000, max_group_bytes=180, budget_bytes=3500, estimated_peak_bytes=3200)
        header = "Q4_MEMORY " + json.dumps(plan) + "\n"
        loaded = header + "Q4_STAGED " + json.dumps(staged) + "\n"
        entry = dict(prompt_tokens=1024, max_tokens=3072, context=4096)
        good = loaded + "Q4_CONTEXT " + json.dumps(entry) + "\n"
        for text, status, code, expected in (
            (header, "ok", 0, "invalid memory evidence"),
            (loaded, "ok", 0, "invalid memory evidence"),
            (good, "ok", 0, "ok"),
            (good.replace("3072", "3073"), "ok", 0, "invalid memory evidence"),
            (good.replace("3500", "2900"), "ok", 0, "invalid memory evidence"),
            (good + "Q4_LOAD_FAILED RuntimeError", "ok", 0, "invalid memory evidence"),
            (good.replace("1000", "0"), "ok", 0, "invalid memory evidence"),
            (header + "Q4_STAGED {", "critical", 42, "critical"),
            ('Q4_MEMORY {"action":"defer"}', "failed", 75, "deferred"),
        ):
            log.write_text(text)
            meta = dict(status=status, plan="q53")
            replay.record_memory(meta, log, code)
            self.assertEqual(meta["status"], expected)
            if expected == "ok":
                self.assertEqual(meta["memory_load"], staged)
                self.assertEqual(meta["memory_context"], [entry])


if __name__ == "__main__":
    unittest.main()
