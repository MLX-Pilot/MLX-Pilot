"""Exercise the Qwen4 loading hooks with byte counts only, without MLX or weights."""
from contextlib import ExitStack, redirect_stdout
import io
import json
import sys
from types import SimpleNamespace as NS
import unittest
from unittest.mock import Mock, patch

import staged


def plan(**changes):
    return dict(chunk_bytes=8, largest_tensor_bytes=12, resident_slots=256,
                budget_bytes=1024, estimated_peak_bytes=800, manual_chunk=False) | changes


class Model(NS):
    """Support weak references like an MLX module."""


class StagedTests(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.log = stack.enter_context(redirect_stdout(io.StringIO()))
        self.pressure = stack.enter_context(patch.object(staged, "_pressure", return_value=1))
        self.sleep = stack.enter_context(patch.object(staged.time, "sleep"))
        self.mx = NS(eval=Mock(), get_peak_memory=Mock(return_value=400))
        self.loader = NS(materialize_lazy_state=Mock(return_value="loaded"))
        self.offload = NS(materialize_offload_state=Mock(return_value=40),
                          moe_offload_caches=lambda model: model.caches)
        stack.enter_context(patch.dict(sys.modules, {
            "mlx": NS(core=self.mx), "mlx.core": self.mx,
            "mlx.utils": NS(tree_flatten=enumerate),
            "omlx.utils": NS(model_loading=self.loader),
            "omlx.patches": NS(moe_expert_offload=self.offload),
        }))

    def sizes(self):
        return [sum(a.nbytes for a in call.args) for call in self.mx.eval.call_args_list]

    def test_unplanned_load_keeps_original_behavior(self):
        staged.materialize([NS(nbytes=4)] * 6)
        self.assertEqual(self.sizes(), [24])
        self.pressure.assert_not_called()
        self.assertEqual(json.loads(self.log.getvalue().split(" ", 1)[1]),
                         dict(batches=1, weight_bytes=24, peak_bytes=400))

    def test_warning_halves_only_auto_batches_and_recovers_after_three_normal_samples(self):
        self.pressure.side_effect = [2, 1, 1, 1, 1, 1]
        staged.materialize([NS(nbytes=2)] * 12, plan())
        self.assertEqual(self.sizes(), [4, 4, 4, 4, 8])
        self.mx.eval.reset_mock()
        self.pressure.side_effect = [2, 1, 1, 1]
        staged.materialize([NS(nbytes=2)] * 12, plan(manual_chunk=True))
        self.assertEqual(self.sizes(), [8, 8, 8])

    def test_critical_unknown_or_sustained_warning_stop_even_manual_loads(self):
        for readings, message, submitted in [([4], "critical", []), ([0], "unknown", []),
                                              ([2] * 11, "sustained", [8, 8])]:
            self.mx.eval.reset_mock()
            self.pressure.side_effect = readings
            with self.assertRaisesRegex(RuntimeError, message):
                staged.materialize([NS(nbytes=8)] * 4, plan(manual_chunk=True))
            self.assertEqual(self.sizes(), submitted)
        self.assertEqual(self.sleep.call_count, 10)

    def test_warning_pause_recovers_or_aborts_before_further_submission(self):
        self.pressure.side_effect = [2] * 7 + [1, 1]
        staged.materialize([NS(nbytes=8)] * 3, plan(manual_chunk=True))
        self.assertEqual(self.sizes(), [8, 8, 8])
        self.mx.eval.reset_mock()
        self.pressure.side_effect = [2, 2, 2, 4]
        with self.assertRaisesRegex(RuntimeError, "critical"):
            staged.materialize([NS(nbytes=8)] * 3, plan(manual_chunk=True))
        self.assertEqual(self.sizes(), [8, 8])

    def test_atomic_tensor_and_peak_limits(self):
        staged.materialize([NS(nbytes=n) for n in [4, 12, 2]], plan())
        self.assertEqual(self.sizes(), [4, 12, 2])
        self.mx.eval.reset_mock()
        with self.assertRaisesRegex(RuntimeError, "tensors exceed"):
            staged.materialize([NS(nbytes=13)], plan())
        with self.assertRaises(ValueError):
            staged.materialize([], plan(budget_bytes=799))
        self.mx.eval.assert_not_called()
        self.mx.get_peak_memory.side_effect = [400, 1025]
        with self.assertRaisesRegex(RuntimeError, "peak"):
            staged.materialize([NS(nbytes=8)] * 2, plan())
        self.assertEqual(self.sizes(), [8])

    def offloaded(self):
        model = Model(parameters=lambda: [NS(nbytes=8)], caches=[
            NS(capacity=192, full_capacity=192, n_experts=256, map=NS(nbytes=1),
               resident={"up": (NS(nbytes=4), NS(nbytes=1), None)}) for _ in range(40)
        ])
        with patch.object(staged, "_verify") as verify:
            staged.register(plan(resident_slots=192))
        self.assertEqual(verify.call_count, 2)
        return model

    def test_full_residency_calls_original_and_checks_its_peak(self):
        load = self.loader.materialize_lazy_state
        with patch.object(staged, "_verify"):
            staged.register(plan())
        model = Model(parameters=lambda: [NS(nbytes=4)] * 3)
        self.assertEqual(self.loader.materialize_lazy_state(model), "loaded")
        self.assertEqual(self.sizes(), [8, 4])
        load.assert_called_once_with(model)
        load.side_effect = lambda _: setattr(self.mx.get_peak_memory, "return_value", 1025)
        with self.assertRaisesRegex(RuntimeError, "peak"):
            self.loader.materialize_lazy_state(model)

    def test_offload_is_bounded_before_original_loader_walks(self):
        offload = self.offload.materialize_offload_state
        load = self.loader.materialize_lazy_state
        model = self.offloaded()
        self.assertEqual(self.offload.materialize_offload_state(model), 40)
        self.assertEqual(sum(self.sizes()), 240)
        self.assertLessEqual(max(self.sizes()), 8)
        offload.assert_called_once_with(model)
        self.assertEqual(self.loader.materialize_lazy_state(model), "loaded")
        load.assert_called_once_with(model)
        self.assertEqual(sum(self.sizes()), 248)
        with self.assertRaisesRegex(RuntimeError, "missing"):
            self.loader.materialize_lazy_state(model)

    def test_missing_partial_or_mismatched_offload_never_falls_back_to_full(self):
        model = self.offloaded()
        with self.assertRaisesRegex(RuntimeError, "missing"):
            self.loader.materialize_lazy_state(model)
        model.caches[0].capacity = 256
        with self.assertRaisesRegex(RuntimeError, "caches"):
            self.offload.materialize_offload_state(model)
        model.caches.pop(0)
        with self.assertRaisesRegex(RuntimeError, "caches"):
            self.offload.materialize_offload_state(model)
        self.mx.eval.assert_not_called()

    def test_offload_obeys_the_same_critical_cutoff(self):
        model = self.offloaded()
        self.pressure.return_value = 4
        with self.assertRaisesRegex(RuntimeError, "critical"):
            self.offload.materialize_offload_state(model)
        self.mx.eval.assert_not_called()

    def test_incomplete_offload_or_different_model_blocks_remaining_load(self):
        original = self.offload.materialize_offload_state
        model = self.offloaded()
        self.offload.materialize_offload_state(model)
        with self.assertRaisesRegex(RuntimeError, "missing"):
            self.loader.materialize_lazy_state(Model())
        original.return_value = 39
        with self.assertRaisesRegex(RuntimeError, "incomplete"):
            self.offload.materialize_offload_state(model)
        with self.assertRaisesRegex(RuntimeError, "missing"):
            self.loader.materialize_lazy_state(model)

    def test_unrecognized_loader_is_not_installed(self):
        self.loader.__file__, self.loader.__name__ = __file__, "foreign"
        original = self.loader.materialize_lazy_state
        with self.assertRaisesRegex(ValueError, "unrecognized oMLX loader"):
            staged.register(plan())
        self.assertIs(self.loader.materialize_lazy_state, original)


if __name__ == "__main__":
    unittest.main()
