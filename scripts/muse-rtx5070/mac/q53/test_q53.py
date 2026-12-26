"""Offline invariants for the reviewed M4 capture. No models or servers."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import subprocess
import unittest
from unittest.mock import patch

import results
import strata_cache_report as cache_report
import strata_log
import strata_m4
from q53 import tables
from replay import WEIGHTS, llama, mlx_server, qwen_series, strata_args


class StrataCache(unittest.TestCase):
    plan = {"requested_slots": 80, "largest_blob_bytes": 1785856, "budget_bytes": 80 * 1785856}

    def test_cache_comparison_checks_all_ids_and_separates_warmup(self):
        for suite, count in (("probe", 4), ("q53", 53)):
            rows = cache_report.reference(suite)
            original = {r["id"]: r["answer_hash"] for r in rows}
            self.assertEqual(cache_report.compare(original, original)["same"], count)
            changed = dict(original)
            changed["warmup-0"] = changed[rows[-1]["id"]] = "changed"
            comparison = cache_report.compare(original, changed)
            self.assertEqual(comparison["measured_same"], count - 2)
            self.assertEqual(comparison["changed_ids"], ["warmup-0", rows[-1]["id"]])

    def test_cache_comparison_exports_only_reviewed_metrics(self):
        row = dict(cache_report.reference("probe")[0], answer="private", path="/private/model")
        public, = cache_report.public_requests([row])
        self.assertEqual(set(public), {"id", "answer_hash", "decode", "visible_ms", "total_ms", "tokens"})
        for invalid in ("private", float("inf"), float("nan")):
            with self.assertRaises(cache_report.InvalidTrial):
                cache_report.public_requests([dict(row, decode=invalid)])

    def test_cache_and_prefill_are_independent(self):
        self.assertNotIn("--expert-cache", strata_args(["gsq"], "1234"))
        self.assertEqual(strata_args(["gsq", "c64", "keep10"], "1234")[-4:],
                         ["--keep-free-gb", "10", "--expert-cache", "64"])
        with self.assertRaises(ValueError):
            strata_args(["gsq", "keep10", "keep12"], "1234")
        for flag, value in (("c64", "64"), ("c1500", "1500"), ("c97", "97"),
                            ("auto", "auto"), ("guarded", "guarded")):
            args = strata_args(["xxs", flag], "1234")
            self.assertEqual(args[-2:], ["--expert-cache", value])
            self.assertNotIn("--prefill", args)
        args = strata_args(["gsq", "mtp", "guarded", "mmap", "adaptive"], "1234")
        self.assertEqual(args[-7:], ["--mtp", "--ple-io", "mmap", "--expert-cache", "guarded",
                                    "--prefill", "auto"])
        for flags in (["gsq", "guarded", "c64"], ["gsq", "auto", "guarded"], ["gsq", "c64", "c1500"]):
            with self.assertRaises(ValueError):
                strata_args(flags, "1234")

    @patch("strata_m4.subprocess.run")
    def test_explicit_controls_bypass_the_planner(self, run):
        for choice in ("auto", "0", "64", "1500", "97"):
            cfg = {"args": ["--expert-cache", "auto"]}
            strata_m4.configure_cache(cfg, strata_m4.cache_option(choice))
            self.assertEqual(cfg["args"], ["--expert-cache", choice])
        run.assert_not_called()
        for choice in ("-1", "1.0", "auto:64", "2147483648", "bad"):
            with self.assertRaises(argparse.ArgumentTypeError):
                strata_m4.cache_option(choice)

    @patch("builtins.print")
    @patch("strata_m4.subprocess.run")
    def test_guard_uses_complete_profile_and_logs_only_plan(self, run, output):
        cfg = {"backend": "metal", "args": ["--expert-cache", "auto", "--ple-io", "mmap"],
               "mtp": True, "exe": "/private/path"}
        before = json.dumps(cfg)
        run.return_value.stdout = json.dumps(self.plan)
        strata_m4.configure_cache(cfg, "guarded")
        self.assertEqual(run.call_args.args, ([strata_m4.PLANNER],))
        self.assertEqual(run.call_args.kwargs["input"], before)
        self.assertTrue(run.call_args.kwargs["check"])
        self.assertEqual(cfg["args"], ["--expert-cache", "80", "--ple-io", "mmap"])
        output.assert_called_once_with(strata_log.CACHE_MARKER + json.dumps(self.plan), flush=True)

    @patch("builtins.print")
    @patch("strata_m4.subprocess.run")
    def test_streaming_reserve_is_forwarded_with_the_guard(self, run, output):
        cfg = {"args": ["--expert-cache", "auto"], "env": {"OTHER": "on"}}
        run.return_value.stdout = json.dumps(dict(self.plan, arena_keep_free_gb=11))
        strata_m4.configure_cache(cfg, "guarded")
        self.assertEqual(cfg["env"], {"OTHER": "on", "STRATA_METAL_KEEP_FREE_GB": "11"})

    @patch("strata_m4.subprocess.run")
    def test_failed_plan_never_falls_back_to_auto(self, run):
        cfg = {"args": ["--expert-cache", "auto"]}
        for bad in (None, {}, dict(self.plan, requested_slots=0), dict(self.plan, requested_slots=True),
                    dict(self.plan, budget_bytes=1)):
            run.return_value.stdout = json.dumps(bad)
            with self.assertRaises(ValueError):
                strata_m4.configure_cache(cfg, "guarded")
        run.side_effect = subprocess.CalledProcessError(1, "planner")
        with self.assertRaises(subprocess.CalledProcessError):
            strata_m4.configure_cache(cfg, "guarded")

    def test_validate_effective_bytes_and_keep_historical_results(self):
        marker = strata_log.CACHE_MARKER + json.dumps(self.plan)
        self.assertEqual(strata_log.cache_guard("", "--expert-cache auto", 11.77), {})
        with self.assertRaises(ValueError):
            strata_log.cache_guard("", "--expert-cache auto", 11.77, required=True)
        self.assertEqual(strata_log.cache_guard(marker, "--expert-cache 80", 0.13), {"guard": self.plan})
        for flag, gib in (("auto", 0.13), ("64", 0.13), ("80", 11.77), ("80", None)):
            with self.assertRaises(ValueError):
                strata_log.cache_guard(marker, "--expert-cache " + flag, gib)


class Captures(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = results.read(results.OUT / "resultados.jsonl")
        cls.review = tables.load("revisao")
        cls.records = defaultdict(list)
        for row in cls.rows:
            cls.records[row["run"]].append(row)

    def test_reproduction(self):
        verdicts = results.reviewed(self.rows, self.review)
        summary = results.summary(self.rows, verdicts)
        self.assertEqual(summary, tables.load("resumo"))
        paired = tables.paired(tables.load("metricas"), self.records, verdicts)
        self.assertEqual(paired, tables.load("finalistas"))
        self.assertTrue(all(v["same_hash_36"] == 36 for v in paired.values()))

    def test_prompts_and_order(self):
        for file in ("prompts.json", "gabarito.json"):
            self.assertEqual((results.OUT / file).read_bytes(), Path(__file__).with_name(file).read_bytes())
        cases = tables.load("prompts")
        for rows in self.records.values():
            for r, case in zip(rows, cases, strict=True):
                self.assertEqual(r["prompt_hash"], hashlib.sha256(case["prompt"].encode()).hexdigest())
                self.assertEqual(r["limit"], case["max_tokens"])
                self.assertEqual(r["id"], f'{case["category"]}-{case["key"]}')
                self.assertEqual(set(r), results.PUBLIC | {"run", "plan"})

    def test_no_missing_duplicate_or_ungraded_review(self):
        bad = [self.review[:-1], self.review + self.review[:1],
               [dict(self.review[0], content=None), *self.review[1:]]]
        for decisions in bad:
            with self.assertRaises(ValueError):
                results.reviewed(self.rows, decisions)

    def test_warmups_and_cache(self):
        for r in tables.load("resumo").values():
            self.assertEqual((r["all"]["n"], r["new"]["n"], r["all"]["scored"]), (52, 49, 36))
            self.assertEqual(r["new"]["cache_reported"], 49)
            self.assertEqual(r["new"]["sums"]["cache_n"], 0)

    def test_critical_runs_not_scored(self):
        trials = tables.load("execucoes")
        self.assertEqual(Counter(t["status"] for t in trials.values()), dict(ok=48, critical=6, failed=2))
        for label, trial in trials.items():
            if trial["status"] == "critical":
                self.assertTrue(trial["critical_sigterm"])
                self.assertEqual(trial["watch_exit"], 42)
            self.assertEqual(label in self.records, trial["plan"] == "q53" and trial["status"] == "ok")

    def test_strata_suffixes_do_not_count_as_mtp(self):
        m = tables.load("motores")
        for label, data in tables.load("metricas").items():
            if not label.startswith("strata-"):
                continue
            observed = m[label]["measured"]
            if "-mtp-" not in label:
                self.assertIsNone(data["acceptance_pct"])
                self.assertGreater(observed["suffix_offered"], 0)
            else:
                self.assertTrue(m[label]["mtp"]["layer_loaded"])
                self.assertEqual(data["accepted"], observed["drafts_accepted"] - observed["suffix_accepted"])

    def test_weight_selection(self):
        for name in ("gsq", "xxs"):
            cmd = llama("qwen", [name, "b1024", "kv8", "d3", "p5"], "1234", False)
            self.assertIn(WEIGHTS[name], cmd)
            self.assertIn("draft-mtp", cmd)
            self.assertNotIn("-md", cmd)
        self.assertIn("-md", llama("qwen", ["wide", "d3"], "1234", False))
        self.assertIn("qmlx4", mlx_server("mxq", ["bit4", "experts"], "1234"))
        self.assertTrue(qwen_series("mxq"))
        with self.assertRaises(ValueError):
            mlx_server("mxq", ["bit4", "experts", "r232"], "1234")
        with self.assertRaises(ValueError):
            llama("qwen", ["gsq", "xxs"], "1234", False)


if __name__ == "__main__":
    unittest.main()
