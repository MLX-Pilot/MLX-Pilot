import io
import json
import unittest
from pathlib import Path
from unittest.mock import patch as mock

import numpy as np
import patch


class PatchTest(unittest.TestCase):
    def test_projection_and_overflow(self):
        blocks = np.zeros(2, patch.Q8)
        blocks["scale"] = [0.5, 0.25]
        blocks["code"][:, :5] = [[20, -20, 126, -127, -128], [40, -40, 80, -80, 127]]
        raw = blocks.tobytes()
        v = np.array([1, 1]) / np.sqrt(2)
        zero, _ = patch.project(raw, v, 0)
        self.assertEqual(patch.reconstruct(raw, zero), raw)
        step, skipped = patch.project(raw, v, 0.25)
        after = np.frombuffer(patch.reconstruct(raw, step), patch.Q8)
        np.testing.assert_array_equal(after["scale"], blocks["scale"])
        np.testing.assert_array_equal(after["code"][:, :2], [[25, -25], [50, -50]])
        np.testing.assert_array_equal(after["code"][0, 2:5], [126, -127, -128])
        self.assertGreaterEqual(skipped, 2)
        step[0, 2] = 100
        with self.assertRaises(ValueError):
            patch.reconstruct(raw, step)

    def test_replay_restore_and_byte_boundaries(self):
        blocks = np.zeros(2048, patch.Q8)
        blocks["scale"] = 0.25
        blocks["code"][:] = 64
        data = b"header" + blocks.tobytes() + b"other" + blocks.tobytes() + b"tail"
        offsets = {3: 6, 7: 11 + blocks.nbytes}
        src = io.BytesIO(data)
        dst = io.BytesIO(data)
        dst.fileno = lambda: 0

        def prepare(action, archive, edits=None):
            return patch.prepare(src, dst, 6, offsets, action, archive, edits)

        with mock.object(patch, "SIZE", blocks.nbytes), mock.object(patch.os, "fsync"):
            report, changes, steps = prepare("apply", {"L3": np.eye(1, 2048)[0]}, {3: 0.25})
            self.assertAlmostEqual(report["layers"][0]["delta_l2"], 4 * np.sqrt(32))
            patch.commit(dst, changes)
            edited = dst.getvalue()
            self.assertNotEqual(edited, data)
            self.assertEqual(edited[:6], data[:6])
            self.assertEqual(edited[6 + blocks.nbytes:], data[6 + blocks.nbytes:])
            buf = io.BytesIO()
            np.savez_compressed(buf, manifest=json.dumps(report), **steps)
            buf.seek(0)
            with mock.object(patch, "layout", return_value=(6, offsets)), \
                    mock.object(Path, "open", return_value=io.BytesIO(data)):
                matched = patch.match_control(Path("base"), buf, {"L3": np.eye(1, 2048, k=1)[0]})
                self.assertEqual(matched, [(3, 0.25)])
            buf.seek(0)
            with np.load(buf, allow_pickle=False) as archive:
                with self.assertRaises(ValueError):
                    prepare("apply", archive)
                patch.commit(dst, prepare("restore", archive)[1])
                self.assertEqual(dst.getvalue(), data)
                with mock.object(patch.os, "fsync", side_effect=[OSError("disk"), None]):
                    with self.assertRaises(OSError):
                        patch.commit(dst, prepare("apply", archive)[1])
                self.assertEqual(dst.getvalue(), data)
                steps["L3"][0, 1] -= 1
                with self.assertRaises(ValueError):
                    prepare("apply", dict(manifest=np.array(json.dumps(report)), **steps))
                patch.commit(dst, prepare("apply", archive)[1])
                self.assertEqual(dst.getvalue(), edited)

    def test_invalid_inputs(self):
        for edits in ([], [(39, 0.1)], [(3, 1), (3, 0)], [(3, float("nan"))]):
            with self.assertRaises(ValueError):
                patch.validate_edits(edits)
        for vector in ([0, 0], [np.nan, 1], [1, 1]):
            with self.assertRaises(ValueError):
                patch.project(bytes(68), vector, 0.1)
        outside = Path(__file__).resolve()
        with self.assertRaises(ValueError):
            patch.targets(outside, outside.with_name(patch.TRUNK), outside.with_suffix(".npz"))


if __name__ == "__main__":
    unittest.main()
