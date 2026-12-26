import json
from contextlib import contextmanager
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import numpy as np

import diagnose
import lab


class LabTest(unittest.TestCase):
    def test_low_campaign_uses_fresh_inputs_and_rejects_off(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            lab.save(run / "low.json", {"effort": "qwen-low", "suite": lab.sha(lab.HERE / "low_suite.py")})
            with self.assertRaises(ValueError):
                lab.prepare(run / "wrong", ["validation"], "qwen")
            folder = run / "candidate"
            lab.prepare(folder, ["validation"], "qwen-low")
            cases, inputs = lab.jobs("validation", True)
            self.assertEqual(lab.read(folder / "validation.json"), inputs)
            self.assertNotEqual(inputs, lab.jobs("validation")[1])
            requests = [dict(id=name, prompt_hash=lab.hashlib.sha256(text.encode()).hexdigest(), limit=limit,
                             effort="qwen-low", answer="", finish="length") for name, text, limit in inputs]
            result = folder / "validation.jsonl"
            result.write_text("\n".join(map(json.dumps, requests)), encoding="utf8")
            self.assertEqual(len(lab.checked(folder, "validation")), len(cases))
            requests[1]["effort"] = "qwen"
            result.write_text("\n".join(map(json.dumps, requests)), encoding="utf8")
            with self.assertRaises(ValueError):
                lab.checked(folder, "validation")
            (run / "low.json").write_text("{}", encoding="utf8")
            with self.assertRaises(ValueError):
                lab.low_profile(run)

    def test_export_checks_copy_and_restoration(self):
        @contextmanager
        def edit(run, label):
            work = run / lab.patch.TRUNK
            work.write_bytes(b"variant")
            try:
                yield
            finally:
                if label != "broken-restore":
                    work.write_bytes(b"original")

        for label in ("ok", "broken-copy", "broken-restore"):
            with self.subTest(label=label), tempfile.TemporaryDirectory() as tmp, patch.object(lab, "edited", edit):
                run = Path(tmp)
                work = run / lab.patch.TRUNK
                work.write_bytes(b"original")
                with patch.object(lab, "ORIGINAL_HASH", lab.sha(work)):
                    if label == "ok":
                        digest = lab.export_variant(run, label)
                        dest = run / "Qwen4-35B-A3B-WSP-v1" / work.name
                        self.assertEqual(dest.read_bytes(), b"variant")
                        self.assertEqual(lab.sha(dest), digest)
                        self.assertEqual(work.read_bytes(), b"original")
                    elif label == "broken-copy":
                        with patch.object(lab.shutil, "copyfile", lambda src, dst: dst.write_bytes(b"bad")):
                            with self.assertRaises(ValueError):
                                lab.export_variant(run, label)
                    else:
                        with self.assertRaises(ValueError):
                            lab.export_variant(run, label)

    def test_control_has_separate_input_and_patch_files(self):
        def simulate(run, label, edits, vectors):
            self.assertTrue((run / f"{vectors}.npz").is_file())
            with (run / f"{label}.npz").open("xb"):
                return {"label": label}

        with tempfile.TemporaryDirectory() as tmp, patch.object(lab, "trial", simulate), \
                patch.object(lab.patch, "match_control", return_value=[(3, .1)]), \
                patch.object(lab, "protocol", return_value={}):
            run = Path(tmp)
            (run / "chosen.npz").write_bytes(b"frozen")
            row = dict(label="chosen", edits=[[3, .1]], correct=25, strict=15, conflict=0, incomplete=0)
            lab.freeze(run, [row])
            self.assertEqual(lab.frozen(run)["winner"], row)
            (run / "chosen.npz").write_bytes(b"changed")
            with self.assertRaises(ValueError):
                lab.frozen(run)

    def test_jobs(self):
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "one"
            lab.prepare(dest, ["check", "diagnostic", "cued"], "qwen")
            a = lab.read(dest / "diagnostic.json")
            b = lab.read(dest / "cued.json")
            self.assertEqual(len(a), 60)
            self.assertTrue(all(len(x) == 3 and y[1] == lab.suite.cued(x[1]) for x, y in zip(a, b)))
            self.assertFalse(lab.read(dest / "requests.json")[0]["external"])
            (dest / "diagnostic.jsonl").write_text(json.dumps(dict(id="invalid")), encoding="utf8")
            with self.assertRaises(ValueError):
                lab.checked(dest, "diagnostic")
            with self.assertRaises(FileExistsError):
                lab.prepare(dest, ["check"], "qwen")

    def test_stap_uses_input_row_not_proposals(self):
        rows = [dict(tokens=1, usage=dict(prompt_tokens=n)) for n in (52, 84)]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "states"
            with path.open("wb") as f:
                np.array([0x50415453, 1, 2048, len(diagnose.TAPS), *diagnose.TAPS], "<i4").tofile(f)
                for pos in (0, 1, 49, 50, 51, 52, 53, 83, 84):
                    np.array([pos, 248069 if pos in (51, 83) else 1], "<i4").tofile(f)
                    a = np.ones((len(diagnose.TAPS), 2048), "<f4")
                    a[1::2] += pos
                    a.tofile(f)
            states = diagnose.read_states(path, rows)
            self.assertEqual(states[:, 0, 0].tolist(), [51, 83])
            with self.assertRaises(ValueError):
                diagnose.read_states(path, rows, low=True)
            path.write_bytes(path.read_bytes().replace(np.int32(248069).tobytes(), np.int32(248068).tobytes()))
            np.testing.assert_equal(diagnose.read_states(path, rows, low=True), states)
            rows[0]["usage"]["prompt_tokens"] = 70
            with self.assertRaises(ValueError):
                diagnose.read_states(path, rows, low=True)

    def test_contrast_and_selection(self):
        base = [dict(id=i, correct=i % 2 == 0) for i in range(10)]
        cue = [dict(id=i, correct=True) for i in range(10)]
        x = np.random.default_rng(42).normal(size=(10, 9, 2048))
        y = x.copy()
        y[1::2] += np.arange(9)[:, None] + 1
        vectors, metadata = diagnose.contrasts(x, y, base, cue)
        self.assertEqual(len(set(metadata["selected"])), 2)
        self.assertEqual(metadata["recovered"], 5)
        for v in vectors.values():
            self.assertAlmostEqual(np.linalg.norm(v), 1, places=5)
        with self.assertRaises(ValueError):
            diagnose.contrasts(x, y, base, base)

    def test_low_contrast_with_few_recoveries(self):
        rows = [dict(id=i, family=i % 2, correct=i >= 3) for i in range(12)]
        copy = [dict(r, correct=r["id"] >= 4) for r in rows]
        x = np.random.default_rng(42).normal(size=(12, 9, 2048))
        _, info = diagnose.contrasts(x, x, rows, rows, copy)
        self.assertEqual(info["method"], "matched_input_errors")
        self.assertEqual((info["missed_either"], info["missed_both"], info["recovered"]), (4, 3, 0))
        cue = [dict(r, correct=True) for r in copy]
        _, info = diagnose.contrasts(x, x + 1, copy, cue, rows)
        self.assertEqual(info["method"], "matched_cue_recoveries")
        self.assertEqual(info["controls"], {0: 4, 1: 4})
        with self.assertRaises(ValueError):
            diagnose.contrasts(x, x, rows, rows, copy[::-1])
        rows[1]["family"] = 2
        with self.assertRaises(ValueError):
            diagnose.contrasts(x, x, rows, rows, copy)
