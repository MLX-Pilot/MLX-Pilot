"""Simulated M4 admissions. No process, hardware probe, model or archive needed."""
from copy import deepcopy
import io
import json
import subprocess
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import strata_m4 as lab


class MatchedStrataAdmission(unittest.TestCase):
    def setUp(self):
        self.cfg = {"backend": "metal", "args": ["--expert-cache", "auto", "--prefill", "1024"],
                    "env": {"OTHER": "1"}, "exe": "/private/executable"}
        self.plan = dict(requested_slots=41, budget_bytes=41 * 1_785_856, largest_blob_bytes=1_785_856,
                         physical_bytes=24 << 30, available_bytes=(24 << 30) - 10_000_000_000,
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
            self.assertEqual(admission["requested_slots"], expected)
            self.assertEqual(admission["initial_budget_bytes"], expected * self.plan["largest_blob_bytes"])
            self.assertEqual(self.marker(lab.CACHE_MARKER), [self.plan] if arm == "guarded" else [])
        self.assertEqual(self.pressure.call_count, 4)
        self.assertEqual(self.planner.call_count, 2)

    def test_fixed_margin_never_weakens_a_stricter_reserve(self):
        for arm in ("64", "guarded"):
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=11,
                          available_bytes=15_294_971_904)
            self.deferred(arm, "insufficient_matched_reserve", arena_keep_free_gb=None,
                          available_bytes=self.plan["available_bytes"] - 1)
            self.invoke(arm, arena_keep_free_gb=None, available_bytes=20_000_000_000)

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
                            dict(arena_keep_free_gb=True), dict(available_bytes=True), dict(context_tokens=8192)):
                with self.assertRaises(ValueError):
                    self.invoke(arm, **changes)
                self.assertEqual(self.actual, self.cfg)
                self.assertEqual(self.output.getvalue(), "")
        self.planner.side_effect = subprocess.CalledProcessError(1, "planner", stderr="malformed layout")
        with self.assertRaises(subprocess.CalledProcessError):
            self.invoke("64")
        self.planner.side_effect = subprocess.CalledProcessError(1, "planner", stderr="Strata Metal load deferred: ...")
        self.deferred("guarded", "arena_floor")


if __name__ == "__main__":
    unittest.main()
