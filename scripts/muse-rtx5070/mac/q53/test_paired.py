"""Synthetic campaigns and public, sanitized q53 captures. No server or model required."""
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import high
import paired
import paired_lab
import results


def synthetic():
    sample = dict(ttft=100, visible_ms=120, total_ms=1000, decode=50, prefill=150, wall_ms=5000, final_tps=35)
    memory = dict(ready_s=5, rss_kib=100, agx_bytes=150, swapout_bytes=0, swap_peak_mib=0,
                  pressure=1, warning_fraction=0, longest_warning=0)
    records = []
    for arm in "ABBA":
        metric = {k: sample.copy() for k in ("cold", "repeat", "short", "long", "new")}
        metric.update(content=14, strict=8, json_valid=5, memory=memory.copy(), total_ms=50000)
        if arm == "B":
            metric["new"]["wall_ms"] *= 0.95
        records.append(dict(arm=arm, status="ok", metrics=metric, signature=[(40, 0)] * 53,
                            answers=["same"] * 53, passed={k: {1, 2} for k in
                                                          ("strict", "content", "json_valid", "visible", "stopped")}))
    return records


class Selection(unittest.TestCase):
    def test_independent_arms(self):
        for kind in paired.ARMS:
            plan = paired.campaign(kind, "m4")
            self.assertEqual([r["arm"] for r in plan["runs"]], list("ABBA"))
            self.assertEqual(len({r["run"] for r in plan["runs"]}), 4)
            self.assertTrue(all(":q53:" in r["spec"] for r in plan["runs"]))
            self.assertFalse(set(paired.ARMS[kind]) & set(plan["separate_controls"]))
        with self.assertRaises(ValueError):
            paired.campaign("hc3", "../bad")
        with patch.object(paired, "digest", return_value="wrong"), self.assertRaises(ValueError):
            paired.protocol()

    def test_eligible_keeps_separate_winners_and_never_writes_a_profile(self):
        records = synthetic()
        before = copy.deepcopy(records)
        report = paired.decide(records)
        self.assertEqual(report["decision"], "eligible-for-review")
        self.assertEqual(report["winners"], dict(content="B", strict="A", speed="B"))
        self.assertEqual(before, records)
        records[0]["metrics"]["new"]["wall_ms"] *= .90
        self.assertEqual(paired.decide(records)["decision"], "retain")

    def test_failures_and_defer_in_denominator(self):
        for state in ("critical", "failed", "deferred", "missing"):
            records = synthetic()
            records[1]["status"] = state
            report = paired.decide(records)
            self.assertFalse(report["verified"])
            self.assertEqual(report["arms"]["B"]["attempts"], 2)
            self.assertEqual(report["arms"]["B"]["completed"], 1)
            self.assertNotIn("started", report["arms"]["B"])
            self.assertEqual(report["arms"]["B"]["recorded"], 1 if state == "missing" else 2)
            self.assertEqual(report["arms"]["B"]["planned_including_warmup"], 106)
            self.assertEqual(report["arms"]["B"]["planned_measured"], 104)
            self.assertEqual(report["arms"]["B"]["measured"], 52)
            self.assertEqual(report["decision"], "retain")

    def test_one_bad_leg_cannot_be_averaged_away(self):
        for k, m, v in (("short", "ttft", 111), ("long", "decode", 48), ("new", "final_tps", 33),
                        ("repeat", "prefill", 125), ("cold", "visible_ms", None),
                        ("new", "wall_ms", float("nan")), ("memory", "swapout_bytes", 16384),
                        ("memory", "ready_s", 5.51), ("memory", "pressure", 2),
                        ("memory", "agx_bytes", 160)):
            with self.subTest(k=k, m=m):
                records = synthetic()
                records[2]["metrics"][k][m] = v
                self.assertEqual(paired.decide(records)["decision"], "retain")
        for key in ("strict", "content", "json_valid", "visible", "stopped"):
            records = synthetic()
            records[1]["passed"][key] = {2, 3}
            self.assertIn(key, paired.decide(records)["blockers"])

    def test_absolute_degradation_veto_even_when_both_arms_match(self):
        for key, value in (("swap_peak_mib", 512), ("longest_warning", 3), ("pressure", 4)):
            records = synthetic()
            for trial in records:
                trial["metrics"]["memory"][key] = value
            result = paired.decide(records)
            self.assertEqual(result["decision"], "retain")
            self.assertIn("degraded-run-4", result["blockers"])
        records = synthetic()
        del records[0]["metrics"]["memory"]["longest_warning"]
        self.assertFalse(paired.decide(records)["verified"])

    def test_matched_metal_admission(self):
        admission = dict(action="load", reason="matched_reserve", pressure=1, requested_slots=64,
                         initial_budget_bytes=64 * 1_785_856, available_bytes=17_769_803_776,
                         window_limit_bytes=15_769_803_776,
                         matched_keep_free_gb=10, automatic_keep_free_gb=10, arena_floor_bytes=3_010_461_696,
                         estimated_kv_bytes=41_943_040)
        log = paired_lab.ADMISSION_MARKER + json.dumps(admission)
        self.assertEqual(paired_lab.admission(log, dict(requested=64))["requested_slots"], 64)
        for change in (dict(pressure=2), dict(automatic_keep_free_gb=11),
                       dict(available_bytes=17_769_803_775), dict(window_limit_bytes=15_769_803_777),
                       dict(action="defer"), dict(requested_slots=41), dict(available_bytes=10 << 30)):
            with self.assertRaises(ValueError):
                paired_lab.admission(paired_lab.ADMISSION_MARKER + json.dumps(admission | change), dict(requested=64))

    def test_cache_or_order_change(self):
        records = synthetic()
        records[1]["signature"][0] = (40, 10)
        self.assertFalse(paired.decide(records)["verified"])
        self.assertFalse(paired.decide(synthetic()[1:])["verified"])

    def test_no_pending_case_receives_credit(self):
        case = dict(id="quality-x", score=False, answer_hash="f" * 64, visible_ms=None)
        self.assertEqual(paired_lab.review([case], None)[1], [dict(id="quality-x", answer_hash="f" * 64)])
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "judgments.json"
            path.write_text(json.dumps([dict(id="quality-x", answer_hash="f" * 64, content=True, reason="x")]))
            with self.assertRaises(ValueError):
                paired_lab.review([case], path)

    def test_raw_json_is_distinct_from_strict_markdown_and_semantics(self):
        self.assertEqual(len(paired_lab.JSON_CASES), 7)
        self.assertTrue(paired_lab.valid_json('{"x":[1,2]}'))
        for invalid in ('{"x":0,"x":1}', '[NaN]', 'null', '', '***{}***', '```json\n{}\n```', '[] extra'):
            self.assertFalse(paired_lab.valid_json(invalid))

    def test_stamp_and_order(self):
        plan = paired.campaign("hc3", "mock")
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            with patch.object(paired_lab, "fingerprint", return_value={"weights": "pre"}):
                saved = paired_lab.stamp(root, plan)
            self.assertFalse(paired_lab.evaluate(root, plan, saved, None)["verified"])
            saved["before"] = 0
            for i, run in enumerate(plan["runs"]):
                path = root / "q-runs" / run["run"]
                path.mkdir(parents=True)
                meta = dict(status="ok", label=run["run"], before=dict(time=f"2026-01-01T0{i}:00:00+00:00"),
                            after=dict(time=f"2026-01-01T0{i}:01:00+00:00"))
                (path / "meta.json").write_text(json.dumps(meta))
            with self.assertRaises(ValueError):
                paired_lab.stamp(root, plan)
            with patch.object(paired_lab, "fingerprint", return_value={"weights": "post"}):
                with self.assertRaisesRegex(ValueError, "changed environment"):
                    paired_lab.evaluate(root, plan, saved, None)
            meta["before"]["time"] = "2026-01-01T00:00:00+00:00"
            (path / "meta.json").write_text(json.dumps(meta))
            with self.assertRaisesRegex(ValueError, "order"):
                paired_lab.evaluate(root, plan, saved, None)


class Archived(unittest.TestCase):
    def test_history_counts_all_attempts_without_combining_limits(self):
        data = paired.history()
        self.assertEqual(data["all_plans"]["statuses"], {"critical": 3, "ok": 9})
        self.assertEqual(data["q53"]["statuses"], {"critical": 2, "ok": 4})
        self.assertEqual(data["decision"], "retain")
        self.assertFalse(data["verified"])
        off = data["runs"]["mxq-chunks-hc3-q53-a2"]
        high_run = data["runs"]["mxq-chunks-hc3-high-q53-a"]
        self.assertEqual((off["content"], off["strict"], off["empty"], off["truncated"]), (14, 8, 0, 21))
        self.assertEqual((high_run["content"], high_run["strict"], high_run["empty"]), (9, 5, 34))
        self.assertIsNone(high_run["long"]["visible_ms"])
        self.assertIsNone(high_run["json_valid"])
        self.assertEqual((off["new"]["n"], off["repeat"]["n"], off["cold"]["n"]), (49, 3, 1))
        self.assertNotIn("answer_hash", json.dumps(data))

    def test_only_strata_repeats_can_have_cache_hits(self):
        rows = [r for r in results.read(results.OUT / "resultados.jsonl") if r["run"] == "strata-gsq-c64-q53-a"]
        self.assertGreater(sum(r["cache_n"] for r in rows), 0)
        paired.validate(rows, "strata")
        for field, value in (("cache_n", 1), ("effort", "qwen-omlx"), ("limit", 42), ("model", "other"),
                             ("answer", "unexpected"), ("prompt_hash", "0" * 64)):
            with self.assertRaises(ValueError):
                paired.validate([dict(rows[0], **{field: value}), *rows[1:]], "strata")

    def test_hc3_effective_prefill_context_drafting_and_rechecked_budget(self):
        name = "mxq-chunks-hc3-q53-a2"
        engine = json.loads((high.OUT / "motores.json").read_text())[name]
        rows = [r for r in results.read(high.OUT / "resultados.jsonl") if r["run"] == name]
        plan = dict(action="load", resident_slots=256, chunk_bytes=128 << 20, context=4096, kv_bits=16,
                    largest_tensor_bytes=180 << 20, budget_bytes=18 << 30)
        stage = dict(engine["metadata"]["staged"], chunk_bytes=64 << 20, offload_bytes=0, max_group_bytes=128 << 20,
                     budget_bytes=17 << 30, estimated_peak_bytes=16 << 30)
        signals = ["Q4_MEMORY " + json.dumps(plan), "Q4_STAGED " + json.dumps(stage)]
        for r in rows:
            signals.extend([f'Q4_EFFORT off {r["prompt_tokens"]}',
                            "Q4_CONTEXT " + json.dumps(dict(prompt_tokens=r["prompt_tokens"],
                                                            max_tokens=r["limit"], context=4096)),
                            f'Chat completion: model={r["model"]}, finish_reason={r["finish"]}, '
                            f'max_tokens={r["limit"]}, request_max_tokens={r["limit"]}'])
        item = dict(memory_plan=plan, memory_load=stage)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            log = path / "server.log"
            log.write_text("\n".join(signals))
            def check():
                return paired_lab.check_omlx(path, "hc3", "B", item, engine, rows)
            self.assertEqual(check()["budget_bytes"], 17 << 30)
            self.assertEqual(check()["chunk_bytes"], 64 << 20)
            self.assertEqual(check()["planned_chunk_bytes"], 128 << 20)
            info = engine["metadata"]
            with patch.dict(info, draft=dict(kind="mtp")), self.assertRaises(ValueError):
                check()
            with patch.dict(info, prefill_forward={}), self.assertRaises(ValueError):
                check()
            with patch.dict(info, kv=[dict(bits=8)]), self.assertRaises(ValueError):
                check()
            with patch.dict(stage, peak_bytes=18 << 30), self.assertRaises(ValueError):
                check()
            log.write_text("\n".join(signals).replace('"context": 4096', '"context": 4095'))
            with self.assertRaises(ValueError):
                check()

    def test_effort_pair_changes_only_reasoning(self):
        plan = paired.campaign("hc3-effort", "m4")
        self.assertEqual(plan["intervention"], "reasoning")
        self.assertEqual([r["profile"] for r in plan["runs"]], ["mxq-chunks-hc3", "mxq-chunks-hc3-high",
                                                                  "mxq-chunks-hc3-high", "mxq-chunks-hc3"])
        rows = results.read(high.OUT / "resultados.jsonl")
        for arm, name in (("A", "mxq-chunks-hc3-q53-a2"), ("B", "mxq-chunks-hc3-high-q53-b")):
            trial = [r for r in rows if r["run"] == name]
            paired.validate(trial, "hc3-effort", arm)
            with self.assertRaises(ValueError):
                paired.validate(trial, "hc3-effort", "A" if arm == "B" else "B")
            trial[0]["prompt_tokens"] += 1
            with self.assertRaises(ValueError):
                paired.validate(trial, "hc3-effort", arm)

    def test_four_bit_control_is_192_slots_with_native_kernels(self):
        plan = paired.campaign("bit4", "m4")
        self.assertEqual([r["profile"] for r in plan["runs"]][:2], ["mxq-bit4-experts", "mxq-auto-bit4"])
        name = "mxq-bit4-experts-q53-a"
        rows = [r for r in results.read(results.OUT / "resultados.jsonl") if r["run"] == name]
        paired.validate(rows, "bit4")
        engine = json.loads((results.OUT / "motores.json").read_text())[name]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            (path / "server.log").write_text("")
            checked = paired_lab.check_omlx(path, "bit4", "A", {}, engine, rows)
            self.assertEqual(checked["resident_slots"], 192)
            self.assertGreater(checked["misses"], 0)
            with patch.dict(engine["metadata"]["expert_cache"], resident_pct=80), self.assertRaises(ValueError):
                paired_lab.check_omlx(path, "bit4", "A", {}, engine, rows)
            (path / "server.log").write_text("Q4_HC3 fused_forward 3 3 64 64")
            with self.assertRaises(ValueError):
                paired_lab.check_omlx(path, "bit4", "A", {}, engine, rows)

    def test_consecutive_pressure_and_swap_growth(self):
        item = json.loads((high.OUT / "execucoes.json").read_text())["mxq-chunks-hc3-q53-a2"]
        item.update(swap_start_mib=100, swap_end_mib=100, swap_peak_above_start_mib=0)
        samples = [dict(unix_ms=i + 1, pressure=p, swap_used_mib=100) for i, p in
                   enumerate((1, 2, 2, 1, 2, 2, 2, 1))]
        item["memory"].update(samples=8, pressure_counts={"1": 3, "2": 5})
        item["memory"]["system"]["gpu_used_bytes"]["n"] = 8
        samples[5]["swap_used_mib"] = 612
        stats = paired_lab.guard(samples, item)
        self.assertEqual((stats["longest_warning"], stats["swap_peak_mib"]), (3, 512))
        samples[3]["swap_used_mib"] = None
        with self.assertRaises(ValueError):
            paired_lab.guard(samples, item)

    def test_missing_memory_is_not_zero(self):
        runs = json.loads((high.OUT / "execucoes.json").read_text())
        item = next(iter(runs.values()))
        item["memory"]["samples"] += 1
        with self.assertRaises(ValueError):
            paired.memory(item)


if __name__ == "__main__":
    unittest.main()
