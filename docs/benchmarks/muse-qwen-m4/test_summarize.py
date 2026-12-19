"""Exercise the validator with mutations of real, redacted run records."""
import json
import tempfile
import unittest
from pathlib import Path

from summarize import collect, report

HERE = Path(__file__).resolve().parent
PLAN = HERE / "plan.json"
BASE = HERE / "runs/omlx-base.jsonl"


class ValidationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.file = Path(temp.name) / BASE.name
        self.rows = [json.loads(line) for line in BASE.read_text(encoding="utf-8").splitlines()]
        self.cases = json.loads(PLAN.read_text(encoding="utf-8"))

    def save(self, rows):
        self.file.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")

    def test_manifest_detects_historical_truncation_at_probe_boundary(self):
        self.save(self.rows[:20])
        self.assertEqual(report(self.file, self.cases)["suite"], "probe")
        manifest = json.loads((HERE / "manifest.json").read_text(encoding="utf-8"))
        manifest["runs"] = {BASE.stem: manifest["runs"][BASE.stem]}
        subset = self.file.with_suffix(".manifest")
        subset.write_text(json.dumps(manifest), encoding="utf-8")
        self.assertEqual(collect(PLAN, [BASE], subset)[BASE.stem]["suite"], "historical")
        with self.assertRaisesRegex(ValueError, "incomplete run"):
            collect(PLAN, [self.file], subset)

    def test_rejects_mixed_cache_and_bad_measurements(self):
        for change in (dict(cached=1), dict(messages_sha256="0" * 64), dict(ttft_s=0),
                       dict(drafts=1, accepted=2), dict(tokens=63), dict(decode_tps=-1),
                       dict(run="wrong")):
            self.save([dict(self.rows[0], **change), *self.rows[1:]])
            with self.subTest(change=change), self.assertRaises(ValueError):
                report(self.file, self.cases)

    def test_limits_exclude_truncated_passes_and_warmup(self):
        self.rows[-1].update(finish="length", ok=True)
        self.save(self.rows)
        groups = report(self.file, self.cases)["groups"]
        self.assertNotIn("warmup", groups)
        self.assertEqual(groups["lists"]["n"], 3)
        self.assertEqual(groups["lists"]["passed"], 0)
