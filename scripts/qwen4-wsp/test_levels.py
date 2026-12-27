import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import level_chart
import level_report
import levels


def row(job):
    name, prompt, _ = job
    return dict(id=name, prompt_hash=hashlib.sha256(prompt.encode()).hexdigest(), limit=-1,
                effort="qwen-high", model="qwen4-35b-a3b-gsq-rco-q3_k", finish="stop",
                answer="ignored", strict=False, correct=False, visible_ms=425, tokens=12,
                total_ms=500, decode=100,
                usage={"prompt_tokens": 43, "completion_tokens_details": {"reasoning_tokens": 9}})


class LevelTest(unittest.TestCase):
    def test_orders(self):
        self.assertEqual(levels.LEVELS, ("off", "high", "xhigh"))
        self.assertEqual({j[0] for j in levels.inputs("history")}, levels.lab.evaluate.HISTORY)
        self.assertEqual(len(levels.inputs("speed1")), 12)
        self.assertEqual(len(levels.inputs("final")), 240)
        job = levels.inputs("final")[0]
        valid = row(job)
        levels.validate_jobs([valid], [job], "high")
        for changes in (dict(limit=512), dict(effort="qwen-low"), dict(model="other"), dict(prompt_hash="wrong")):
            with self.assertRaises(ValueError):
                levels.validate_jobs([dict(valid, **changes)], [job], "high")

    def test_energy_matches_the_same_interval_for_all_profiles(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "energy.csv"
            data = "level,completed,millijoules\n" + "".join(
                f"{k},40,10\n{k},60,100\n{k},240,3600100\n" for k in levels.LEVELS)
            path.write_text(data, encoding="utf8")
            self.assertEqual(level_report.energy(path), dict.fromkeys(levels.LEVELS, 1))
            path.write_text(data.replace("high,240,3600100", "high,240,20"), encoding="utf8")
            with self.assertRaises(ValueError):
                level_report.energy(path)

    def test_retry_keeps_order_and_never_replaces_finished_answers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rows = list(map(row, levels.inputs("history")))
            def write(context, results):
                path = root / f"core-{context}" / "06-high-history.jsonl"
                path.parent.mkdir()
                path.write_text("\n".join(map(json.dumps, results)), encoding="utf8")
            write(4096, [dict(rows[0], finish="length")] + rows[1:])
            with self.assertRaises(ValueError):
                level_report.completed(root, "high", "history")
            write(8192, [dict(rows[0], answer="finished")])
            complete = level_report.completed(root, "high", "history")
            self.assertEqual([r["id"] for r in rows], [r["id"] for r in complete])
            self.assertEqual(complete[0]["answer"], "finished")
            write(16384, [rows[1]])
            with self.assertRaises(ValueError):
                level_report.completed(root, "high", "history")

    def test_cost_and_chart(self):
        a, b = map(row, levels.inputs("final")[:2])
        a.update(correct=True, family="registros", conflict=False, incomplete=False, parseable=True)
        b.update(family="decisoes", conflict=False, incomplete=False, parseable=True)
        stats = level_report.metrics([a, b])
        self.assertEqual(stats["seconds_per_correct"], 1)
        self.assertEqual(stats["tokens_per_correct"], 24)
        self.assertEqual(stats["reasoning"], 18)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "report.html"
            levels_data = {level: [a, b] for level in level_report.ORDER}
            level_chart.render(levels_data, path)
            self.assertNotIn(a["answer"], path.read_text(encoding="utf8"))
            levels_data["high"] = [b, b]
            with self.assertRaises(ValueError):
                level_chart.render(levels_data, path)

    def test_markdown_diagnostic_preserves_score_and_ignores_commentary(self):
        cases, jobs = levels.lab.jobs("final", low=True)
        rows = list(map(row, jobs))
        example = next(i for i, c in enumerate(cases) if c["family"] == "revisoes")
        target = rows[example]
        target.update(correct=True, answer=f"**{cases[example]['expected']}**")
        self.assertEqual(level_report.markdown_only(rows)["bold"], 1)
        self.assertFalse(target["strict"])
        target["answer"] += " extra"
        self.assertEqual(level_report.markdown_only(rows)["bold"], 0)

    def test_more_reasoning_can_gain_and_lose(self):
        a = row(levels.inputs("final")[0])
        b = dict(a, correct=True)
        more = {"completion_tokens_details": {"reasoning_tokens": 10}}
        self.assertEqual(level_report.more_thinking([a, b, a], [dict(b, usage=more), dict(a, usage=more), b]),
                         {"more": 2, "gained": 1, "lost": 1})
