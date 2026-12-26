import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from strata_report import ARMS, EXPECTED, compare, plan


class StrataComparison(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for order, arm in enumerate(ARMS, start=1):
            folder = self.root / arm
            folder.mkdir()
            candidate = arm.startswith("B")
            engine = dict(version="0.1.89" if candidate else "0.1.81", model="qwen", gen=1,
                          kv="int8", context=4096, drafting="mtp", spec=12, mtp_max=3,
                          conversation_cache_mib=0, prefill_cap=1024, pcie_frac="0.50",
                          arena_mib=1500, expert_slots=4200)
            cmd = "strata.exe --serve --native trunk" + (" --lookup-max-t 12" if candidate else "")
            session = dict(engine=engine, release="0.2.37" if candidate else "0.2.32",
                           command=cmd, profileSHA256="same", files=["trunk"], startupMs=1000)
            (folder / "ready.json").write_text(json.dumps({"created_at": order}))
            (folder / "session.json").write_text(json.dumps(session))
            (folder / "after.json").write_text(json.dumps(engine))
            (folder / "profile.json").write_text("{}")
            for mode, cases in plan().items():
                with (folder / f"{mode}.jsonl").open("w") as out:
                    for name, prompt, limit in cases:
                        lookup = name in EXPECTED
                        n = 20 if lookup else limit
                        ttft = 50 if candidate else 100
                        row = dict(id=name, effort=mode, limit=limit, model="qwen", tokens=n,
                                   prompt_hash=hashlib.sha256(prompt.encode()).hexdigest(),
                                   usage=dict(prompt_tokens=100, completion_tokens=n,
                                              prompt_tokens_details=dict(cached_tokens=0),
                                              completion_tokens_details=dict(reasoning_tokens=int(lookup))),
                                   timings=dict(cache_n=0, prompt_n=100, predicted_n=n),
                                   prefill=200 if candidate else 100, decode=20, total_ms=500,
                                   ttft=ttft, visible_ms=ttft + 80 if lookup else ttft,
                                   reason_chars=int(lookup), answer=EXPECTED.get(name, "private"),
                                   finish="stop" if lookup else "length")
                        print(json.dumps(row), file=out)

    def test_paired_medians_exclude_warmup_and_distinguish_visible_text(self):
        report = compare(self.root)
        groups = report["groups"]
        self.assertEqual(groups["short"]["A"]["n"], 6)
        self.assertEqual(groups["long"]["change_pct"]["ttft"], -50)
        self.assertEqual(groups["long"]["change_pct"]["prefill"], 100)
        self.assertEqual(groups["lookup"]["B"]["visible_ms"], 130)
        self.assertEqual(groups["lookup"]["B"]["correct"], 6)
        self.assertNotIn("private", json.dumps(report))

    def test_incomplete_cached_or_changed_requests_fail(self):
        path = self.root / "B2/qwen.jsonl"
        lines = path.read_text().splitlines()
        for change in (None, {"prompt_hash": "different"}, {"finish": "error"}, {"decode": None}, {"visible_ms": 0},
                       {"timings": {"cache_n": 1}}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                last = [json.dumps(json.loads(lines[-1]) | change)] if change else []
                path.write_text("\n".join(lines[:-1] + last))
                compare(self.root)

    def test_reject_mixed_prefill_modes(self):
        (self.root / "A2/profile.json").write_text('{"env":{"STRATA_PREFILL_LAYER_MAJOR":"0"}}')
        with self.assertRaisesRegex(ValueError, "settings"):
            compare(self.root)

    def test_reject_changed_weights_or_reused_session(self):
        path = self.root / "B2/session.json"
        original = path.read_text()
        path.write_text(original.replace('"trunk"', '"other"'))
        with self.assertRaisesRegex(ValueError, "weights"):
            compare(self.root)
        path.write_text(original)
        (self.root / "B2/ready.json").write_text((self.root / "B1/ready.json").read_text())
        with self.assertRaisesRegex(ValueError, "order"):
            compare(self.root)

    def test_no_visible_response_is_a_miss_and_censors_latency(self):
        path = self.root / "B1/qwen-low.jsonl"
        lines = path.read_text().splitlines()
        lines[0] = json.dumps(dict(json.loads(lines[0]), answer="", visible_ms=None, finish="length"))
        path.write_text("\n".join(lines))
        group = compare(self.root)["groups"]["lookup"]
        self.assertEqual(group["B"]["correct"], 5)
        self.assertIsNone(group["change_pct"]["visible_ms"])


if __name__ == "__main__":
    unittest.main()
