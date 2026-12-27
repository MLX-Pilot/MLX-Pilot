"""Offline checks using the published b13514 fixture logs from Windows."""
import tempfile
import unittest
from pathlib import Path

import replay

DATA = replay.HERE.parents[3] / "docs/benchmarks/muse-moe-rtx5070"


class ReplayTest(unittest.TestCase):
    def test_paired_log(self):
        dense = replay.parse_ppl((DATA / "eval/dense.txt").read_text(), True)
        self.assertEqual(dense["ppl"], 5.5668)
        self.assertNotIn("kl", dense)
        for split, kl, top in [("eval", 0.01481, 94.804), ("holdout", 0.020131, 94.167)]:
            row = replay.parse_ppl((DATA / split / "pair-stable.txt").read_text(), False)
            self.assertEqual(row["scored_tokens"], 2040)
            self.assertEqual(row["kl"], kl)
            self.assertEqual(row["top1_pct"], top)
            self.assertAlmostEqual(row["ratio"], row["ppl"] / row["ppl_base"], places=5)

    def test_incomplete_log(self):
        log = (DATA / "eval/pair-stable.txt").read_text()
        for bad in [log.replace("8 chunks", "7 chunks"), log.split("Same top p:")[0]]:
            with self.assertRaises(RuntimeError):
                replay.parse_ppl(bad, False)

    def test_routes(self):
        file = DATA / "final-z/routes.csv"
        replay.validate_routes(file)
        data = file.read_text().splitlines(keepends=True)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "bad.csv"
            for rows in [data[:-1], data + [data[-1]], [data[0], data[1].replace("4096", "4095"), *data[2:]]]:
                path.write_text("".join(rows))
                with self.assertRaises(RuntimeError):
                    replay.validate_routes(path)


if __name__ == "__main__":
    unittest.main()
