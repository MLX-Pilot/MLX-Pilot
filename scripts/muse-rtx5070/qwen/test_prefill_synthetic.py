from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import prefill_synthetic as bench


SAMPLE = dict(device="test", driver="mock", temp_c=50, ram_mib=22000, commit_mib=28000,
              vram_mib=11000, power_w=60)
DEVICE = ("test", "mock")
START = """GPU 0: NVIDIA GeForce RTX 5070, compute capability 12.0
session is up (engine 0.1.89)
expert arena: cudaHostRegister PORTABLE ok
loaded 11.77 GiB at 4 GiB/s
strata mtp: draft layer loaded
pcie_frac=0.55, STRATA_ADAPT_FETCH=2:
chunks of 1024 tokens or more run 40 of 40 layers on the fused kernels
expert cache 4200 slots, prompt path borrows 1503 CUDA0 cache slots
W8A8 INT8 Tensor Core path active
prompt experts on the fused int8 kernels"""


def fake_engine():
    print(START, file=sys.stderr, flush=True)
    print("INFO mock\nREADY 4096 stop", flush=True)
    answers = iter(("202", "85", "852"))
    for line in sys.stdin:
        if line.strip() == "QUIT":
            return
        verb, limit, *keys, ids = line.split()
        if verb != "GEN" or keys != ["temperature=0", "top_k=20", "top_p=0.95", "seed=42"]:
            sys.exit(2)
        count = len(ids.split(","))
        stop = limit == "32"
        output = bench.tokens(next(answers)) if stop else [20] * int(limit)
        n = len(output) + stop
        print(f"RESUME 0\nPP {count} {count} 700 4000\nREUSED 0")
        for token in output:
            print("T", token)
        print(f"strata serve: prompt {count} tokens = 0 reused + {count} read in 700 ms, "
              f"{n} generated in 800 ms, drafts accepted 1 of 2,", file=sys.stderr, flush=True)
        print(f"DONE {n} {count} 700 800 {'stop' if stop else 'length'} 1 2 0 40 50 0 0 0 {count} 10", flush=True)


class SyntheticPrefill(unittest.TestCase):
    def setUp(self):
        self.plan = bench.workload()
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_plan_and_uniform_ranking(self):
        self.assertEqual(bench.digest(self.plan), "5defb40e69ba44031be6fbfd45f726986ad7df80fc95d9a95f2cc31760164162")
        for _, expected in bench.QUALITY.values():
            for prompt, example in bench.EXAMPLES:
                self.assertNotIn(expected, prompt + " " + example)
        # Warm-up and timed inputs must remain identical to v1.
        self.assertEqual(bench.digest(self.plan[:2]), "2a599d1081b0c250c2d3839a35eae3a379cb92404b56bf8958e97c1f13ffaca2")
        self.assertEqual(hashlib.sha256(bench.uniform_ranking()).hexdigest(),
                         "2d2b771dcf90d3a9d56b0ebb4180717eade94adbf4392308dfe90782040a292c")
        warm, measured, checks = self.plan
        self.assertEqual([len(warm), len(measured), len(checks)], [13, 18, 3])
        for j in warm + measured + checks:
            self.assertLessEqual(j["input"] + j["limit"], 4096)
        self.assertEqual(len({j["input_digest"] for j in measured if j["input"] > 2000}), 6)

    def test_adaptive_boundaries_and_quality(self):
        for rates, expected in [([100, 105, 300], 7), ([100, 106, 106], 10), ([100, 106, 112], 13)]:
            def send(case):
                rate = rates[int(case["id"][5])] if case["id"].startswith("warm") and case["family"] == "records" else 100
                return dict(case, prefill=rate, total_ms=1, decode=1, pp_ms=1, tg_ms=1,
                            ttft_ms=1, passed=case["id"] != "purchase")
            report, rows = bench.session("adaptive", self.plan, send, io.StringIO())
            self.assertEqual(report["warmup"], expected)
            self.assertEqual(report["stop"], "cap" if expected == 13 else "stable")
            self.assertFalse(report["quality"]["purchase"])
            self.assertEqual([r["id"] for r in rows[expected:-3]], [j["id"] for j in self.plan[1]])
        case = self.plan[2][0]
        line = f"DONE 4 {case['input']} 20 35 stop 1 2 0 1 2 0 0 0 {case['input']} 0".split()
        self.assertFalse(bench.done(line, case, bench.tokens("303"))["passed"])
        correct = bench.done(line, case, bench.tokens("202"))
        self.assertTrue(correct["passed"])
        self.assertEqual(correct["answer_ids"], [17, 15, 17])
        self.assertTrue(bench.done(line, case, bench.tokens("202") + [248046])["passed"])
        self.assertTrue(bench.done(line, case, bench.tokens("202") + [248044])["passed"])
        line[1] = "5"
        self.assertTrue(bench.done(line, case, [271] + bench.tokens("202"))["passed"])
        self.assertFalse(bench.done(line, case, bench.tokens("2 02"))["passed"])
        line[1] = "6"
        self.assertFalse(bench.done(line, case, [332, 17, 15, 17, 332, 248046])["passed"])
        line[1] = "8"
        self.assertFalse(bench.done(line, case, [332, 1555, 220, 17, 15, 17, 332, 248046])["passed"])

    def test_rejects_nonzero_reuse_markers(self):
        for verb in ("REUSED", "RESUME"):
            with patch("subprocess.Popen") as proc:
                proc.stdout = io.StringIO(f"{verb} 1\n")
                proc.stdin = io.StringIO()
                with self.assertRaisesRegex(ValueError, "Unexpected engine response"):
                    bench.request(proc, self.plan[0][0])

    def test_private_output(self):
        engine = self.root / "engine/strata.exe"
        weights = self.root / "weights"
        (self.root / ".git").mkdir()
        with patch.object(bench.subprocess, "run") as git:
            git.return_value.returncode = 0
            bench.check_output(self.root / "target/run", weights, engine)
            self.assertEqual(git.call_args.args[0][-1], "target/run/")
            for folder in (weights, engine.parent):
                with self.assertRaises(ValueError):
                    bench.check_output(folder / "run", weights, engine)
            for status in (1, 128):
                git.return_value.returncode = status
                with self.assertRaises(ValueError):
                    bench.check_output(self.root / "run", weights, engine)

    def test_inventory_rejects_live_or_unverified_assets(self):
        engine = self.root / "strata.exe"
        engine.write_bytes(b"mock")
        with patch.dict(bench.os.environ, MLX_PILOT_DATA_DIR=str(self.root)):
            with self.assertRaisesRegex(ValueError, "live"):
                bench.inventory(engine, self.root)
        with patch.dict(bench.os.environ, MLX_PILOT_DATA_DIR=""):
            with self.assertRaisesRegex(ValueError, "Missing asset"):
                bench.inventory(engine, self.root)
            for name in json.loads(Path(bench.__file__).with_name("prefill_assets.json").read_text()):
                path = self.root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"mock")
            with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
                bench.inventory(engine, self.root)

    def test_native_counters(self):
        case = self.plan[0][0]
        fields = "DONE 48 41 10 320 length 1 2 0 10 15 0 0 0.0 41 2".split()
        self.assertEqual(bench.done(fields, case, [1] * 48)["prefill"], 4100)
        for index, eos in ((17, 248044), (47, 248046)):
            with self.assertRaises(ValueError):
                bench.done(fields, case, [1] * index + [eos] + [1] * (47 - index))
        for i, bad in [(1, "47"), (2, "40"), (3, "nan"), (4, "0"), (5, "cancel"), (6, "3"),
                       (8, "1"), (12, "1"), (13, "0.1"), (14, "40"), (15, "-1")]:
            with self.subTest(field=i), self.assertRaises(ValueError):
                bench.done(fields[:i] + [bad] + fields[i + 1:], case, [1] * 48)
        with self.assertRaises(ValueError):
            bench.identity(START.replace("11.77", "7.34"))

    def test_guards(self):
        for key, value in dict(ram_mib=21599, commit_mib=26999, temp_c=75, vram_mib=10499).items():
            with self.assertRaises(ValueError):
                bench.guard(dict(SAMPLE, **{key: value}), DEVICE, True)
        for key, value in dict(ram_mib=3071, commit_mib=3071, temp_c=85, driver="other").items():
            with self.assertRaises(ValueError):
                bench.guard(dict(SAMPLE, **{key: value}), DEVICE, False)
        with patch.object(bench.subprocess, "CREATE_NO_WINDOW", 0, create=True), \
                patch.object(bench.subprocess, "check_output", return_value=b"rustc\n"):
            with self.assertRaisesRegex(ValueError, "exclusive"):
                bench.guard(SAMPLE, DEVICE, True)

    def test_watchdog_kills_a_stalled_process(self):
        with patch.object(bench, "sample", side_effect=[SAMPLE, dict(SAMPLE, temp_c=85)]), \
                patch.object(bench, "guard", side_effect=[None, ValueError("too hot")]):
            with self.assertRaisesRegex(ValueError, "too hot"):
                bench.execute(self.root, [sys.executable, "-c", "import time;time.sleep(10)"],
                              None, "short", self.plan, DEVICE)
        self.assertFalse((self.root / "summary.json").exists())

    def test_delayed_ready_cannot_reset_deadline(self):
        with patch.object(bench, "sample", return_value=SAMPLE), patch.object(bench, "guard"), \
                patch.object(bench.threading, "Thread"), patch.object(bench.time, "monotonic", side_effect=[0, 180]), \
                patch.object(bench.subprocess, "Popen") as popen:
            popen.return_value.stdout = io.StringIO("READY 4096 stop\n")
            popen.return_value.poll.return_value = None
            with self.assertRaisesRegex(ValueError, "deadline"):
                bench.execute(self.root, ["fake"], None, "short", self.plan, DEVICE)
            popen.return_value.kill.assert_called_once()

    def test_missing_quality_rejects_replication(self):
        def incomplete(*args):
            return dict(quality={}, warmup_ms=1), [
                dict(id="fake", phase="measurement", family="records", prefill=1, decode=1,
                     pp_ms=1, tg_ms=1, ttft_ms=1, total_ms=1)] * 12

        root = self.root / "rejected"
        with patch.object(bench, "execute", side_effect=incomplete), redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(ValueError, "Quality gate"):
                bench.replicate(root, Path("unused"), self.root, {}, {}, self.plan, DEVICE)
        self.assertFalse((root / "replication.json").exists())
        self.assertFalse((root / "campaign-2").exists())

    def test_replication_order_and_margin(self):
        self.assertEqual(len(set(bench.ORDERS)), 6)
        for order in bench.ORDERS:
            self.assertEqual(order[:3], order[5:2:-1])
            self.assertCountEqual(order[:3], bench.ORDER[:3])
        for column in zip(*bench.ORDERS):
            self.assertCountEqual(column, bench.ORDER)
        for delta in (-5, 5, -5.01, 5.01):
            groups = {k: dict(prefill_vs_reference_pct=delta) for k in bench.ORDER}
            folder = self.root / str(delta)
            with patch.object(bench, "campaign", return_value=groups) as run, redirect_stdout(io.StringIO()):
                if abs(delta) > 5:
                    with self.assertRaisesRegex(ValueError, "margin"):
                        bench.replicate(folder, None, None, {}, {}, self.plan, DEVICE)
                else:
                    bench.replicate(folder, None, None, {}, {}, self.plan, DEVICE)
                self.assertEqual(tuple(call.args[-1] for call in run.call_args_list), bench.ORDERS)
            result = json.loads((folder / "replication.json").read_text())
            self.assertEqual(result["consistent"], abs(delta) <= 5)
            self.assertEqual(result["evidence"], "simulation")

    def test_six_processes_over_real_pipes(self):
        execute = bench.execute
        root = self.root / "simulation"

        def simulate(folder, command, env, *args):
            self.assertIn("--serve", command)
            self.assertEqual(env["STRATA_ADAPT_FETCH"], "2")
            return execute(folder, [sys.executable, "-B", str(Path(__file__).resolve()), "--fake"], env, *args)

        with patch.object(bench, "sample", return_value=SAMPLE), patch.object(bench, "guard"), \
                patch.object(bench, "execute", side_effect=simulate), redirect_stdout(io.StringIO()):
            bench.campaign(root, Path("unused"), self.root, {}, {}, self.plan, DEVICE)
        result = json.loads((root / "summary.json").read_text())
        self.assertEqual([r["warmup"] for r in result["runs"].values()], [1, 13, 7, 7, 13, 1])
        self.assertTrue(result["quality_passed"])
        self.assertEqual(result["evidence"], "simulation")
        self.assertEqual([g["n"] for g in result["groups"].values()], [24] * 3)
        self.assertEqual(result["groups"]["short"]["prefill_vs_reference_pct"], 0)
        for folder in result["runs"]:
            self.assertTrue((root / folder / "telemetry.jsonl").stat().st_size)
        with self.assertRaises(FileExistsError):
            bench.campaign(root, Path("unused"), self.root, {}, {}, self.plan, DEVICE)


if __name__ == "__main__":
    if "--fake" in sys.argv:
        fake_engine()
    else:
        unittest.main()
