import json
import re
import unittest
from collections import Counter, defaultdict

import low_suite
import suite


def solve(prompt):
    *table, question = prompt.splitlines()
    sep = next(s for s in ("|", ",", " / ") if s in table[0])
    fields = table[0].split(sep)
    rows = [dict(zip(fields, line.split(sep), strict=True)) for line in table[1:]]
    if "falhas" in fields:
        floor = int(re.search(r"≥ (\d+)", question)[1])
        pool = []
        for row in rows:
            score = int(row["pontos"]) - int(row["falhas"]) * 2
            if row["estado"] == "livre" and score >= floor:
                pool.append((row["ID"], int(row["espera"]), score))
        pool.sort(reverse="ID decrescente" in question)
        pool.sort(key=lambda x: x[1], reverse="maior espera" in question)
        pool.sort(key=lambda x: x[2], reverse=True)
        return {"ids": [x[0] for x in pool[:4]], "total": sum(x[2] for x in pool[:4])}
    if "lote" in fields:
        target, cap, rank = map(int, re.findall(r"\d+", question))
        kept = {int(r["versão"]): r["lacre"] for r in rows if int(r["lote"]) == target
                and r["estado"] != "anulada" and int(r["versão"]) <= cap}
        return kept[sorted(kept)[-rank]]
    amount, deadline, discount = map(int, re.findall(r"\d+", question))
    costs = {}
    for row in rows:
        if int(row["estoque"]) < amount or int(row["dias"]) > deadline:
            continue
        cost = int(row["preço"]) * amount + int(row["frete"])
        if int(row["mínimo"]) <= amount:
            cost -= discount * amount
        costs[row["ID"]] = cost
    return min(key for key, cost in costs.items() if cost == min(costs.values()))


class LowSuiteTest(unittest.TestCase):
    def test_new_prompts_and_answers(self):
        splits = {"diagnostic": 60, "validation": 60, "final": 240}
        seen = {c["prompt"] for split in splits for c in suite.cases(split)}
        ids = set()
        for split, size in splits.items():
            rows = low_suite.cases(split)
            self.assertEqual(rows, low_suite.cases(split))
            self.assertEqual(Counter(r["family"] for r in rows),
                             dict.fromkeys(("registros", "revisoes", "decisoes"), size // 3))
            for case in rows:
                prompt = case["prompt"]
                self.assertNotIn(prompt, seen)
                seen.add(prompt)
                self.assertNotIn(case["id"], ids)
                ids.add(case["id"])
                self.assertEqual(case["limit"], 512)
                self.assertEqual(solve(prompt), case["expected"], case["id"])
                answer = case["expected"]
                if isinstance(answer, dict):
                    answer = json.dumps(answer)
                self.assertTrue(suite.score(case, answer, "stop")["strict"])
                hint = low_suite.cued(prompt).removeprefix(prompt)
                self.assertTrue(hint)
                self.assertNotRegex(hint, r"[PLF]\d+")
        self.assertEqual(low_suite.cases("regression"), suite.cases("regression"))
        with self.assertRaises(ValueError):
            low_suite.cases("invalid")

    def test_counterfactual_pairs(self):
        pairs = defaultdict(list)
        for case in low_suite.cases("final"):
            pairs[case["pair"]].append(case)
        self.assertEqual(len(pairs), 120)
        for a, b in pairs.values():
            self.assertEqual(a["prompt"].rsplit("\n", 1)[0], b["prompt"].rsplit("\n", 1)[0])
            self.assertNotEqual(a["expected"], b["expected"])
            other = b["expected"]
            if isinstance(other, dict):
                other = json.dumps(other)
            self.assertFalse(suite.score(a, other, "stop")["correct"])
