import json
import unittest

from evaluate import FAMILIES, HISTORY, compare, history, verdict


def fake(i, hit):
    return dict(id=str(i), pair=str(i // 2), family=FAMILIES[i // 80], prompt_hash=str(i), limit=512,
                correct=hit, strict=hit, conflict=False, incomplete=False, parseable=True)


class EvaluationTest(unittest.TestCase):
    def setUp(self):
        self.base = [fake(i, i % 80 >= 60) for i in range(240)]
        self.edit = [fake(i, i % 80 >= 40) for i in range(240)]
        self.reg = [fake(i, True) for i in range(30)]
        self.old = [dict(id=k, prompt_hash=k, limit=512, score=True, finish="stop") for k in sorted(HISTORY)]
        ids = [f"{g}-{i}" for g in ("short", "long") for i in range(5)]
        self.speed = [dict(id=k, prompt_hash=k, limit=128, tokens=128, decode=100) for k in ids * 2]

    def test_approval_and_boundaries(self):
        speed = [dict(r, decode=75) for r in self.speed]
        reg = [dict(r) for r in self.reg]
        reg[0].update(correct=False, strict=False)
        before = [dict(r) for r in self.old]
        after = [dict(r) for r in self.old]
        args = (self.base, self.edit[::-1], self.reg, reg, before, after, self.speed, speed)
        report = verdict(*args)
        self.assertTrue(report["approved"])
        self.assertEqual(report["final"]["gain_pp"], 25)
        self.assertEqual(report["final"]["candidate_pairs_correct"], 60)
        json.dumps(report, allow_nan=False)

        speed[0]["decode"] = 1000
        for r in speed[1:]:
            r["decode"] = 74
        reg[1].update(correct=False, strict=False)
        before[0].update(score=False, answer="43 kits completos.\n\n**43**")
        after[0].update(score=False, answer="42 kits.\n\n**43**")
        failed = verdict(*args)
        self.assertFalse(failed["approved"])
        self.assertEqual({k for k, v in failed["checks"].items() if not v}, {"regression", "speed", "history"})
        self.assertEqual(failed["history"]["lost"]["correct"], ["caixas"])

    def test_pairs_are_resampled_together(self):
        a = [fake(i, i % 2 == 0) for i in range(240)]
        b = [fake(i, i % 2 == 1) for i in range(240)]
        report = compare(a, b)
        self.assertEqual(report["ci95_pp"], [0, 0])
        self.assertEqual(report["recovered"], report["lost"])

    def test_terminating_more_answers_alone_does_not_pass(self):
        for row in self.base:
            if not row["correct"]:
                row.update(parseable=False, incomplete=True)
        report = verdict(self.base, self.edit, self.reg, self.reg, self.old, self.old, self.speed, self.speed)
        self.assertFalse(report["checks"]["comparable"])
        self.assertEqual(report["final"]["comparable_n"], 60)

    def test_large_overall_gain_cannot_mask_family_loss_or_format(self):
        self.edit[:80] = [fake(i, i >= 63) for i in range(80)]
        for row in self.edit:
            row["strict"] = False
        report = verdict(self.base, self.edit, self.reg, self.reg, self.old, self.old, self.speed, self.speed)
        self.assertTrue(report["checks"]["gain"])
        self.assertTrue(report["checks"]["generalization"])
        self.assertFalse(report["checks"]["worst_family"])
        self.assertFalse(report["checks"]["format"])

    def test_reject_mismatched_or_incomplete_data(self):
        self.edit[0]["prompt_hash"] = "with hint"
        with self.assertRaises(ValueError):
            compare(self.base, self.edit)
        compare(self.base, self.edit, same_prompts=False)
        for edit in [self.edit[:-1], self.edit[1:] + self.edit[1:2]]:
            with self.assertRaises(ValueError):
                compare(self.base, edit, same_prompts=False)
        for rows in [self.base, self.edit]:
            rows[0]["pair"] = "missing twin"
        with self.assertRaises(ValueError):
            compare(self.base, self.edit, same_prompts=False)

    def test_history_distinguishes_format_from_semantics(self):
        lookup = {r["id"]: r for r in self.old}
        lookup["ordem"].update(score=False, answer="DABEC, corrigindo para DBEAC")
        lookup["consulta"].update(score=False, answer='```json\n{"name":"consultar_pedido","arguments":{"id":418,"historico":false}}\n```')
        lookup["registros"].update(score=False, answer='{"total":0,"total":99,"ids":["P08","P02","P06"]}')
        result = history(self.old)
        self.assertEqual(set(result["correct"]) - set(result["strict"]), {"consulta"})
        self.assertNotIn("ordem", result["correct"])
        self.assertNotIn("registros", result["correct"])


if __name__ == "__main__":
    unittest.main()
