"""Offline cross-check of model and client evidence for HC3."""
import json
import unittest

import high
from results import OUT, read


class High(unittest.TestCase):
    def test_budget_and_template(self):
        log = ("Q4_EFFORT high 3072\nChat completion: model=Qwen4-35B-A3B-3bit-text, "
               "1 tokens in 1s, prompt: 3072, finish_reason=stop, max_tokens=1024, request_max_tokens=1024")
        row = dict(prompt_tokens=3072, limit=1024, finish="stop", cache_n=0,
                   model="Qwen4-35B-A3B-3bit-text", effort="qwen-omlx-high")
        self.assertEqual(high.audit(log, [row], "high")["max_context"], 4096)
        for bad in [log.replace("high", "off"), log.replace("stop", "length"),
                    log.replace("request_max_tokens=1024", "request_max_tokens=1000"),
                    log + "\nQ4_EFFORT high 3072", log.replace("3072", "3012")]:
            with self.assertRaises(ValueError):
                high.audit(bad, [row], "high")
        with self.assertRaises(ValueError):
            high.audit(log.replace("3072", "3073"), [dict(row, prompt_tokens=3073)], "high")

    def test_trials(self):
        def load(name):
            return json.loads((high.OUT / (name + ".json")).read_text())

        captures = read(high.OUT / "resultados.jsonl")
        engines, attempts = load("motores"), load("execucoes")
        self.assertEqual(load("resumo"), high.analyze(captures, load("revisao"), engines))
        self.assertEqual(set(engines), {name for name, v in attempts.items() if v["status"] == "ok"})
        missing = next(r for r in captures if r["score"] is False and r["visible_ms"] is None)
        decisions = load("revisao")
        next(d for d in decisions if high.review_key(d) == high.review_key(missing))["content"] = True
        with self.assertRaises(ValueError):
            high.analyze(captures, decisions, engines)
        original = json.loads((OUT / "prompts.json").read_text())
        for name, engine in engines.items():
            high_mode = attempts[name]["mode"] == "qwen-omlx-high"
            self.assertEqual(engine["metadata"]["effort"]["mode"], "high" if high_mode else "off")
            rows = [r for r in captures if r["run"] == name]
            self.assertEqual(any(r["reason_chars"] for r in rows), high_mode)
            for r, case in zip(rows, original, strict=True):
                budgets = {"q53": case["max_tokens"], "q53-room": 1024,
                           "q53-wide": 1200 if case["category"] == "long" else 3072}
                self.assertEqual(r["limit"], budgets[r["plan"]])
                self.assertLessEqual(r["prompt_tokens"] + r["limit"], 4096)
                self.assertEqual(r["cache_n"], 0)


if __name__ == "__main__":
    unittest.main()
