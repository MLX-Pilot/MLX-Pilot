from contextlib import redirect_stderr
import io
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import prefill_direct as replay


class DirectPrefill(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        groups = ["warmup"] + ["short", "long", "long"] * 3 + ["lookup"] * 3 + ["short", "long", "long"] * 6
        self.rows = [dict(id=str(i), group=group, input_digest=str(i), limit=128, n=128, input=3000,
                          pp_ms=750, prefill=4000, decode=160, ttft=760, first=762, total=1500,
                          cache=0, file_reads=0, draft=80, accepted=40)
                     for i, group in enumerate(groups)]
        self.plan = [(r["id"], r["group"], r["input_digest"], r["limit"]) for r in self.rows]

    def simulate(self, policy):
        rows = []
        with (self.root / "results.jsonl").open("w") as stream:
            for row in replay.sequence(policy, self.rows, self.root):
                rows.append(row)
                print(json.dumps(row), file=stream, flush=True)
        self.assertEqual(rows[-18:], self.rows[13:])
        self.assertEqual(len(replay.measured(rows, self.plan)), 12)
        return len(rows) - 18

    def test_identical_measured_blocks_with_bounded_feedback(self):
        self.assertEqual(self.simulate("short"), 1)
        self.assertEqual(self.simulate("reference"), 13)
        self.rows[3]["prefill"] = self.rows[6]["prefill"] = self.rows[9]["prefill"] = 4800
        self.assertEqual(self.simulate("adaptive"), 7)
        self.rows[2]["prefill"] = 973.50
        self.assertEqual(self.simulate("adaptive"), 10)
        self.rows[9]["prefill"] = 4200
        self.assertEqual(self.simulate("adaptive"), 13)

    def test_retains_first_slow_request(self):
        self.rows[14]["prefill"] = 973.50
        summary = replay.summary(replay.measured(self.rows, self.plan))
        self.assertEqual(summary["first_long"]["prefill"], 973.50)
        self.assertEqual(summary["median"]["prefill"], 4000)

    def test_invalid_last_sample_rejected_after_all_thirteen_warmups(self):
        for field, value in (("input_digest", "other"), ("n", 127), ("first", None), ("prefill", float("inf"))):
            with self.subTest(field=field), self.assertRaises(ValueError):
                replay.measured(self.rows[:-1] + [self.rows[-1] | {field: value}], self.plan)
        for field, value in (("cache", 1), ("file_reads", 1), ("pp_ms", 999)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                replay.analyze(None, self.rows[:-1] + [self.rows[-1] | {field: value}], "", "full")
        with self.assertRaises(ValueError):
            replay.measured(self.rows[:-1], self.plan)
        for traffic in ("3 blobs 0.0 MB", "0 blobs 455.1 MB"):
            with self.assertRaises(ValueError):
                replay.analyze(None, self.rows, f"since the start RAM 10 blobs, files {traffic} read", "full")

    def test_startup_signals_and_fused_activation_index(self):
        log = """loaded 11.77 GiB at 0.44 GiB/s
warmed the BF16 and FP16 GEMM libraries on GPU 0 in 6619 ms
window warm-up: ms per width 1:41 2:67, total 289 ms
strata serve: prompt 41 tokens
strata: prompt experts on the fused int8 kernels
strata serve: prompt 2774 tokens"""
        self.rows[0]["tg_ms"] = 1703.4
        stages = replay.phases(self.rows, log)
        self.assertEqual(stages["fused_request"], 2)
        self.assertEqual(stages["warmup_decode_ms"], 1703.4)
        self.assertEqual(stages["window_warmup_ms"], 289)
        self.assertEqual(stages["expert_load_gib_s"], .44)
        with self.assertRaises(ValueError):
            replay.phases(self.rows, log.replace("fused int8", "fp16"))

    def test_missing_or_changed_harness_is_never_imported(self):
        for present in (False, True):
            if present:
                (self.root / "hot24.py").write_text("raise RuntimeError()")
            with self.assertRaisesRegex(ValueError, "--harness"):
                replay.load_harness(self.root)

    def test_failed_admission_prevents_hashing_and_launch(self):
        h = Mock()
        h.cases.return_value = []
        h.admit.side_effect = AssertionError("insufficient headroom")
        args = ["prefill_direct.py", "--harness", str(self.root), "--weights", str(self.root),
                "--output", str(self.root / "out")]
        with patch.object(replay, "load_harness", return_value=h), patch("sys.argv", args), \
                redirect_stderr(io.StringIO()) as stderr, self.assertRaises(SystemExit):
            replay.main()
        self.assertIn("insufficient headroom", stderr.getvalue())
        h.admit.assert_called_once_with("full")
        h.preflight.assert_not_called()
        h.run.assert_not_called()
        self.assertFalse((self.root / "out").exists())

    def test_live_catalog_is_never_an_input_to_the_engine(self):
        h = Mock()
        h.b.OLD = self.root.resolve()
        with self.assertRaisesRegex(ValueError, "isolated"):
            replay.prepare(h, h.b.OLD, False)
        h.preflight.assert_not_called()

    def test_fresh_processes_compare_equal_counts_and_reject_driver_changes(self):
        h = Mock(out=self.root)
        driver = ["621.01"] * 6

        def run(folder, mode, name, sequence):
            self.assertEqual(mode, "full")
            folder.mkdir()
            rows = []
            with (folder / "results.jsonl").open("x") as stream:
                for row in sequence:
                    rows.append(row)
                    print(json.dumps(row), file=stream, flush=True)
            return dict(before=dict(gpu="RTX 5070", driver=driver.pop()), actual={}, load_s=29,
                        min_free={}, peak={}, counters={}, phases={}), rows

        h.run.side_effect = run
        trial = SimpleNamespace(__file__=self.root / "trial.py")
        with patch.dict(sys.modules, trial=trial), patch.object(sys, "path", sys.path.copy()):
            result = replay.replay(h, self.rows, self.plan, self.root / "one")
            self.assertEqual([r["warmup"] for r in result["runs"].values()], [1, 13, 7, 7, 13, 1])
            self.assertEqual([r["n"] for r in result["groups"].values()], [24, 24, 24])
            driver = ["621.02", "621.01"]
            with self.assertRaisesRegex(ValueError, "driver changed"):
                replay.replay(h, self.rows, self.plan, self.root / "two")


if __name__ == "__main__":
    unittest.main()
