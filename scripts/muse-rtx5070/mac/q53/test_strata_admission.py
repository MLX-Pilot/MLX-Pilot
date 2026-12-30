"""Simulated M4 admissions. No process, hardware probe, model or archive needed."""
from copy import deepcopy
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import strata_m4 as lab
import paired
import paired_lab


WINDOW = dict(action="defer", reason="arena_floor", available_bytes=8 << 30,
              working_set_bytes=19_069_665_280, minimum_bytes=8_924_062_272,
              limit_bytes=8 << 30, arena_floor_bytes=3_010_461_696)


class MatchedStrataAdmission(unittest.TestCase):
    def setUp(self):
        self.cfg = {"backend": "metal", "args": ["--expert-cache", "auto", "--prefill", "1024"],
                    "env": {"OTHER": "1"}, "exe": "/private/executable"}
        self.plan = dict(requested_slots=41, budget_bytes=41 * 1_785_856, largest_blob_bytes=1_785_856,
                         physical_bytes=24 << 30, available_bytes=17_769_803_776, window_limit_bytes=15_769_803_776,
                         expert_bytes=12_635_340_800, dense_bytes=3_492_609_344,
                         arena_floor_bytes=3_010_461_696, arena_floor_slots=2304, arena_size_classes=4,
                         estimated_arena_bytes=4_000_000_000, arena_keep_free_gb=10,
                         estimated_kv_bytes=41_943_040, context_tokens=4096, ple_reserve_bytes=500_000_000)
        self.pressure = self.enterContext(patch.object(lab.subprocess, "check_output", return_value="1\n"))
        self.planner = self.enterContext(patch.object(lab.subprocess, "run"))
        self.output = self.enterContext(patch("sys.stdout", new_callable=io.StringIO))

    def invoke(self, arm, **changes):
        self.output.seek(0)
        self.output.truncate()
        self.planner.return_value.stdout = json.dumps(dict(self.plan, **changes))
        self.actual = deepcopy(self.cfg)
        lab.configure_cache(self.actual, arm, paired=True)

    def marker(self, prefix):
        return [json.loads(s[len(prefix):]) for s in self.output.getvalue().splitlines() if s.startswith(prefix)]

    def deferred(self, arm, reason, **changes):
        with self.assertRaises(SystemExit) as exit_status:
            self.invoke(arm, **changes)
        self.assertEqual(exit_status.exception.code, 75)
        self.assertEqual(self.actual, self.cfg)
        self.assertEqual(self.marker(lab.CACHE_MARKER), [])
        record, = self.marker(lab.ADMISSION_MARKER)
        self.assertEqual((record["action"], record["reason"]), ("defer", reason))

    def test_only_matched_gsq_profiles_are_selected(self):
        args = dict(variant="gsq", keep_free_gb=10, prefill="1024", ple_io=None, mtp=False, expert_cache="64")
        for arm in ("64", "guarded"):
            self.assertTrue(lab.matched_arm(SimpleNamespace(**dict(args, expert_cache=arm))))
        for field, value in (("mtp", True), ("variant", "xxs"), ("keep_free_gb", None),
                             ("prefill", "auto"), ("expert_cache", "auto"), ("ple_io", "mmap")):
            self.assertFalse(lab.matched_arm(SimpleNamespace(**dict(args, **{field: value}))))

    def test_both_arms_probe_the_same_profile_and_only_b_applies_the_plan(self):
        for arm, expected in (("64", 64), ("guarded", 41)):
            self.invoke(arm)
            self.assertEqual(json.loads(self.planner.call_args.kwargs["input"]), self.cfg)
            self.assertEqual(self.actual["args"][1], str(expected))
            self.assertNotIn("private", self.output.getvalue())
            admission, = self.marker(lab.ADMISSION_MARKER)
            self.assertEqual(admission["action"], "load")
            self.assertEqual(admission["window_limit_bytes"], 15_769_803_776)
            self.assertEqual(admission["requested_slots"], expected)
            self.assertEqual(admission["initial_budget_bytes"], expected * self.plan["largest_blob_bytes"])
            self.assertEqual(self.marker(lab.CACHE_MARKER), [self.plan] if arm == "guarded" else [])
        self.assertEqual(self.pressure.call_count, 4)
        self.assertEqual(self.planner.call_count, 2)

    def test_fixed_margin_never_weakens_a_stricter_reserve(self):
        for arm in ("64", "guarded"):
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=11,
                          available_bytes=17_769_803_775, window_limit_bytes=14_769_803_776)
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=14,
                          available_bytes=14_538_866_688, window_limit_bytes=11_769_803_776)
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=None,
                          available_bytes=self.plan["available_bytes"] - 1)
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=8,
                          available_bytes=18_131_927_040, window_limit_bytes=17_769_803_776)
            self.invoke(arm, available_bytes=18_131_927_040)
            self.invoke(arm, arena_keep_free_gb=None, available_bytes=21_000_000_000,
                        window_limit_bytes=18_769_803_776)

    def test_pressure_must_be_normal_before_and_after_planning(self):
        for arm in ("64", "guarded"):
            for level in ("0", "2", "4"):
                self.planner.reset_mock()
                self.pressure.side_effect = [level]
                self.deferred(arm, "pressure_not_normal")
                self.planner.assert_not_called()
                self.pressure.side_effect = ["1", level]
                self.deferred(arm, "pressure_not_normal")
            self.pressure.side_effect = [OSError("unavailable")]
            self.deferred(arm, "pressure_unavailable")

    def test_malformed_or_stale_helpers_do_not_start_a_worker(self):
        for arm in ("64", "guarded"):
            for changes in (dict(arena_floor_bytes=None), dict(estimated_arena_bytes=1_800_000_000),
                            dict(window_limit_bytes=None), dict(window_limit_bytes=18_000_000_000),
                            dict(arena_keep_free_gb=True), dict(available_bytes=True), dict(context_tokens=8192)):
                with self.assertRaises(ValueError):
                    self.invoke(arm, **changes)
                self.assertEqual(self.actual, self.cfg)
                self.assertEqual(self.output.getvalue(), "")
        self.planner.side_effect = subprocess.CalledProcessError(1, "planner", stderr="malformed layout")
        with self.assertRaises(subprocess.CalledProcessError):
            self.invoke("64")
        self.planner.side_effect = subprocess.CalledProcessError(1, "planner", stderr=(
            "Error: Cannot size the Strata Metal expert cache\n\nCaused by:\n"
            "    Strata Metal load deferred: estimated minimum window 8924062272 bytes exceeds "
            "8589934592 bytes including the arena floor"))
        self.deferred("guarded", "arena_floor")

    def test_window_deferral_requires_one_consistent_record_and_exit_75(self):
        raw = json.dumps(WINDOW)
        self.planner.side_effect = subprocess.CalledProcessError(75, "planner", output=raw)
        for arm in ("64", "guarded"):
            self.deferred(arm, "arena_floor")
            self.assertEqual(self.marker(lab.ADMISSION_MARKER), [WINDOW])
        for invalid in ["", raw + raw, raw.replace("{", '{"action":"load",'), "null",
                        *(json.dumps(WINDOW | change) for change in (
                            dict(action="load"), dict(reason="unknown"), dict(minimum_bytes=8 << 30),
                            dict(available_bytes=True), dict(limit_bytes=-1), dict(working_set_bytes=2**64),
                            dict(arena_floor_bytes=None), dict(private="secret")))]:
            self.planner.side_effect = subprocess.CalledProcessError(75, "planner", output=invalid)
            with self.assertRaises(ValueError):
                self.invoke("guarded")
            self.assertEqual(self.actual, self.cfg)
            self.assertEqual(self.output.getvalue(), "")
        self.planner.side_effect = subprocess.CalledProcessError(1, "planner", output=raw)
        with self.assertRaises(subprocess.CalledProcessError):
            self.invoke("64")

    def test_evaluation_preserves_window_but_never_counts_it_as_a_measurement(self):
        plan = paired.campaign("strata", "mock")
        label = plan["runs"][0]["run"]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "q-runs" / label / "meta.json"
            path.parent.mkdir(parents=True)
            path.write_text(json.dumps(dict(label=label, status="deferred", metal_admission=WINDOW,
                                            before=dict(time="2025-01-01T00:00:00+00:00"),
                                            after=dict(time="2025-01-01T00:01:00+00:00"))))
            report = paired_lab.evaluate(root, plan, dict(plan=plan, before=0), None)
            self.assertEqual(report["runs"][0]["window"], WINDOW)
            self.assertFalse(report["verified"])
            self.assertEqual(report["decision"], "retain")

    def test_abba_preflight_checks_real_profile_without_worker_or_writes(self):
        plan = paired.campaign("strata", "mock")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            control = root / "control"
            for name in ("control/strata_control/qwen4_family.py", "gsq/pack/native_experts.txt",
                         "gsq/pack/tokenizer/vocab.json", "gsq/trunk.gguf", "gsq/profile", "python"):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.touch()
            q = SimpleNamespace(__file__=control / "strata_control/qwen4_family.py", GGUF_PROFILE_FILE="profile",
                                ARCH="qwen4exp_q4_lite", gguf_trunk_view=lambda build: "trunk.gguf",
                                gguf_engine_args=lambda *a, **kw: ["--expert-cache", "auto", "--prefill", "4096"],
                                gguf_run_env=lambda build: {}, model_key=str, effort_keys=lambda mode: {})
            self.planner.return_value.stdout = json.dumps(self.plan)
            with patch.multiple(lab, LAB=root, ROOT=root, CONTROL=control, PY=root / "python"), \
                    patch.dict(sys.modules, strata_control=SimpleNamespace(qwen4_family=q)), \
                    patch.object(paired_lab, "fingerprint", return_value={}), \
                    patch.object(lab.os, "execv") as launch, patch.object(Path, "write_text") as write:
                report = paired_lab.preflight(root, plan)
                self.assertEqual(report["action"], "ready")
                self.assertEqual([p["requested_slots"] for p in report["probes"]], [64, 41, 41, 64])
                self.assertEqual(len({call.kwargs["input"] for call in self.planner.call_args_list}), 1)
                self.assertEqual(self.planner.call_count, 4)
                cfg = json.loads(self.planner.call_args.kwargs["input"])
                self.assertEqual(cfg["args"], ["--expert-cache", "auto", "--prefill", "1024",
                                               "--conversation-cache-mib", "0"])
                self.assertFalse(cfg["mtp"])
                self.planner.side_effect = subprocess.CalledProcessError(75, "planner", output=json.dumps(WINDOW))
                report = paired_lab.preflight(root, plan)
                self.assertEqual(report["probes"], [dict(WINDOW, arm=a) for a in "ABBA"])
                self.assertEqual((report["action"], report["measured"], report["verified"]), ("defer", 0, False))
                self.assertNotIn(str(root), json.dumps(report))
                self.assertEqual(self.output.getvalue(), "")
                write.assert_not_called()
                launch.assert_not_called()


if __name__ == "__main__":
    unittest.main()
