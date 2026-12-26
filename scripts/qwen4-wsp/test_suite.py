import itertools
import json
import re
import unittest
from collections import Counter, defaultdict

import suite


def render(value):
    return value if isinstance(value, str) else json.dumps(value)


class TestSuite(unittest.TestCase):
    def test_order_content_and_revision_evidence(self):
        seq = dict(family="decisoes", expected="ABCDEF")
        self.assertTrue(suite.score(seq, "A B C D E F", "stop")["correct"])
        self.assertFalse(suite.score(seq, "A B C D E F", "stop")["strict"])
        self.assertTrue(suite.score(seq, "A → B → C → D → E → F\nABDCEF", "stop")["conflict"])
        rev = dict(family="revisoes", expected="L2020")
        self.assertTrue(suite.score(rev, "- Revisão 1 → L3030\n**L2020**", "stop")["correct"])
        self.assertTrue(suite.score(rev, "L2020\nL3030", "stop")["conflict"])

    def test_splits_and_scoring(self):
        all_rows = []
        for split, size in (("diagnostic", 60), ("validation", 60), ("final", 240), ("regression", 30)):
            rows = suite.cases(split)
            self.assertEqual(rows, suite.cases(split))
            self.assertEqual(len(rows), size)
            if split != "regression":
                self.assertEqual(Counter(c["family"] for c in rows),
                                 dict.fromkeys(("registros", "revisoes", "decisoes"), size // 3))
            all_rows.extend(rows)
        self.assertEqual(len({c["id"] for c in all_rows}), len(all_rows))
        self.assertEqual(len({c["prompt"] for c in all_rows}), len(all_rows))
        for case in all_rows:
            answer = render(case["expected"])
            self.assertTrue(suite.score(case, answer, "stop")["strict"], case["id"])
            self.assertFalse(suite.score(case, answer, "length")["correct"])
            self.assertTrue(suite.score(case, "", "stop")["incomplete"])
            wrapped = suite.score(case, f"```\n{answer}\n```", "stop")
            self.assertTrue(wrapped["correct"])
            self.assertFalse(wrapped["strict"])
            self.assertTrue(wrapped["parseable"])

    def test_final_pairs(self):
        pairs = defaultdict(list)
        for case in suite.cases("final"):
            pairs[case["pair"]].append(case)
        self.assertEqual(len(pairs), 120)
        for a, b in pairs.values():
            self.assertNotEqual(a["expected"], b["expected"])
            x, y = render(a["expected"]), render(b["expected"])
            self.assertFalse(suite.score(a, y, "stop")["correct"])
            score = suite.score(a, x + "\n" + y, "stop")
            self.assertTrue(score["conflict"])
            self.assertFalse(score["correct"])

    def test_unique_order(self):
        for split in ("diagnostic", "validation", "final"):
            for case in suite.cases(split):
                if case["family"] != "decisoes" or len(case["expected"]) != 6:
                    continue
                prompt = case["prompt"]
                edges = re.findall(r"([A-Z]) antes de ([A-Z])", prompt)
                edges += [(b, a) for a, b in re.findall(r"([A-Z]) depende de ([A-Z])", prompt)]
                valid = ["".join(seq) for seq in itertools.permutations(case["expected"])
                         if all(seq.index(x) < seq.index(y) for x, y in edges)]
                self.assertEqual(valid, [case["expected"]])

    def test_json_integrity(self):
        case = {"expected": {"x": True}, "family": "ferramentas"}
        self.assertFalse(suite.score(case, '{"x":1}', "stop")["correct"])
        self.assertTrue(suite.score(case, '{"x":true,"x":false}', "stop")["conflict"])
        self.assertFalse(suite.score(case, '{texto} {"x":true}', "stop")["strict"])


if __name__ == "__main__":
    unittest.main()
