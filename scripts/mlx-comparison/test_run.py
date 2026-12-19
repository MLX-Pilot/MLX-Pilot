import json
import tempfile
import unittest
from pathlib import Path

from report import read_run, summary
from run import CAP, SAMPLING, SEEDS, digest, final_span, node, plan, schema


class TestThinking(unittest.TestCase):
    def test_marker_already_in_prompt_or_in_output(self):
        self.assertEqual(final_span([8, 2, 5], 1, 2, True), 2)
        self.assertEqual(final_span([1, 8, 2, 5], 1, 2, False), 3)
        self.assertEqual(final_span([5], 1, 2, False), 0)
        self.assertEqual(final_span([1, 8, 2, 1, 5], 1, 2, False), 5)
        self.assertEqual(final_span([8, 5], 1, 2, True), 2)

    def test_answer_keys_and_strict_formats(self):
        tasks = node()
        answers = ["return sum(x for x in xs if x % 2 == 0)", "11:38", "chá verde",
                   '{"unidades":4,"total":40,"pedido":4827}', "B-35"]
        for task, answer in zip(tasks, answers, strict=True):
            self.assertTrue(node(task["id"], text=answer))
            self.assertFalse(node(task["id"], text="extra " + answer))
        for wrong in ("return sum(xs)", "return sum(x for x in xs if x % 2 == 1)"):
            self.assertFalse(node("code-1", text=wrong))
        for wrong in ('{"pedido":4827,"unidades":4,"total":41}',
                      '{"pedido":0,"pedido":4827,"unidades":4,"total":40}'):
            self.assertFalse(node("json-order", text=wrong))

    def test_three_seeds_required_even_when_one_run_is_truncated(self):
        tasks = node()
        header = dict(schema="mlx-pilot/mlx-thinking-v1", cap=CAP, seeds=SEEDS,
                      tasks_sha256=digest(json.dumps(tasks, ensure_ascii=False)),
                      sampling=SAMPLING, template={"enable_thinking": True})
        rows = [dict(seed=seed, id=t["id"], output_tokens=10, answer_tokens=9,
                     before_answer_tokens=1, correct=True, finish="stop", first_s=0.1,
                     visible_s=0.2, total_s=1, end_to_end_tps=10, decode_tps=10, peak_mlx_bytes=42)
                for seed in SEEDS for t in tasks]
        rows[-1].update(visible_s=None, correct=False, finish="length", output_tokens=CAP,
                        before_answer_tokens=CAP, answer_tokens=0, end_to_end_tps=CAP)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "run.jsonl"

            def read(samples):
                path.write_text("\n".join(map(json.dumps, [header, *samples])))
                return read_run(path, tasks)[1]

            result = summary(read(rows))
            self.assertEqual(result[0], "14/15")
            self.assertEqual(result[-1], 1)
            for incomplete in (rows[:-1], rows + [rows[0]], rows[:-1] + [rows[0]]):
                with self.assertRaises(ValueError):
                    read(incomplete)
            rows[-1]["correct"] = True
            with self.assertRaises(ValueError):
                read(rows)

    def test_direct_code_control_cannot_enter_thinking_score(self):
        tasks = plan(True)
        self.assertEqual([t["id"] for t in tasks], ["code-1"])
        header = dict(schema=schema(True), cap=CAP, seeds=SEEDS,
                      tasks_sha256=digest(json.dumps(tasks, ensure_ascii=False)),
                      sampling=SAMPLING, template={"enable_thinking": False})
        rows = [dict(seed=seed, id="code-1", output_tokens=10, answer_tokens=10,
                     before_answer_tokens=0, correct=True, finish="stop", first_s=0.1,
                     visible_s=0.1, total_s=1, end_to_end_tps=10, decode_tps=10, peak_mlx_bytes=42)
                for seed in SEEDS]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "control.jsonl"
            path.write_text("\n".join(map(json.dumps, [header, *rows])))
            self.assertEqual(summary(read_run(path, tasks, True)[1])[0], "3/3")
            with self.assertRaises(ValueError):
                read_run(path, tasks)


if __name__ == "__main__":
    unittest.main()
