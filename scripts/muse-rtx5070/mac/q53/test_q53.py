"""Offline invariants for the reviewed M4 capture. No models or servers."""
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import unittest

import results
import tables
from replay import WEIGHTS, llama, mlx_server, qwen_series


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
