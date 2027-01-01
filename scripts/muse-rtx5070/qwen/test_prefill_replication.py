"""Recompute the published replication using only standard Python and the public CSVs."""
from collections import defaultdict
import csv
import json
from pathlib import Path
from statistics import median
import unittest

import prefill_synthetic as bench


DATA = Path(__file__).resolve().parents[3] / "docs/benchmarks/strata-rtx5070-2026-12-31"


def grouped(filename):
    groups = defaultdict(list)
    with (DATA / filename).open(encoding="utf-8", newline="") as stream:
        for r in csv.DictReader(stream):
            groups[int(r["campaign"]), int(r["position"]), r["policy"]].append(r)
    return groups


class PublishedReplication(unittest.TestCase):
    def test_recompute_balanced_campaigns(self):
        design = json.loads((DATA / "design.json").read_text(encoding="utf-8"))
        self.assertEqual(design["evidence"], "measured-direct-cuda")
        self.assertEqual(design["protocol"], bench.PROTOCOL)
        self.assertEqual(design["orders"], list(map(list, bench.ORDERS)))
        self.assertEqual(design["plan_digest"], bench.digest(bench.workload()))
        self.assertEqual(design["prefill_margin_pct"], 5)
        warm, timed, probes = bench.workload()
        starts, requests, sensors = (grouped(f) for f in ("starts.csv", "requests.csv", "telemetry.csv"))
        for dataset in (starts, requests, sensors):
            self.assertEqual(len(dataset), 36)
        for i, order in enumerate(bench.ORDERS, 1):
            rates = defaultdict(list)
            for j, policy in enumerate(order, 1):
                key = i, j, policy
                start, = starts[key]
                traces = sensors[key]
                self.assertEqual(len(traces), int(start["samples"]))
                self.assertGreater(len(traces), 1)
                self.assertEqual(float(start["peak_c"]), max(float(t["temp_c"]) for t in traces))
                self.assertLess(float(start["peak_c"]), 85)
                for field in ("ram_mib", "commit_mib"):
                    free = min(int(t[field]) for t in traces)
                    self.assertEqual(free, int(start["min_" + field]))
                    self.assertGreaterEqual(free, 3072)
                n = int(start["warmup"])
                self.assertIn(n, {"short": [1], "reference": [13], "adaptive": [7, 10, 13]}[policy])
                cases = warm[:n] + timed + probes
                phases = ["warmup"] * n + ["measurement"] * len(timed) + ["quality"] * len(probes)
                observed = []
                for row, case, phase in zip(requests[key], cases, phases, strict=True):
                    self.assertEqual((row["id"], row["input_digest"], row["phase"]),
                                     (case["id"], case["input_digest"], phase))
                    raw = row["native"].split()
                    self.assertEqual((raw[0], int(raw[2]), int(raw[14])), ("DONE", case["input"], case["input"]))
                    self.assertEqual((int(raw[8]), int(raw[12]), float(raw[13])), (0, 0, 0))
                    if phase == "quality":
                        result = bench.done(raw, case, list(map(int, row["answer_ids"].split())))
                        self.assertTrue(result["passed"])
                        self.assertEqual(result["output_digest"], row["output_digest"])
                    else:
                        self.assertEqual((int(raw[1]), raw[5]), (case["limit"], "length"))
                    if phase == "measurement" and case["family"] != "short":
                        observed.append(1000 * int(raw[2]) / float(raw[3]))
                self.assertEqual(len(observed), 12)
                self.assertAlmostEqual(median(observed), float(start["prefill"]), places=5)
                rates[policy].extend(observed)
            for policy in ("short", "adaptive"):
                delta = 100 * (median(rates[policy]) / median(rates["reference"]) - 1)
                self.assertLessEqual(abs(delta), 5, (i, policy))
