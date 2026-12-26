"""Bound the number of outstanding lazy loads before Metal sees the weights."""
import ctypes
from functools import cache
import hashlib
import json
from pathlib import Path
import time
from weakref import ref


@cache
def _sysctl():
    # Avoid spawning a sysctl process per batch on the MLX loader thread.
    read = ctypes.CDLL(None).sysctlbyname
    read.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.POINTER(ctypes.c_size_t),
                     ctypes.c_void_p, ctypes.c_size_t]
    return read


def _pressure():
    value = ctypes.c_int()
    size = ctypes.c_size_t(ctypes.sizeof(value))
    if (_sysctl()(b"kern.memorystatus_vm_pressure_level", ctypes.byref(value),
                  ctypes.byref(size), None, 0) or size.value != ctypes.sizeof(value)
            or value.value < 0):
        raise RuntimeError("cannot read macOS memory pressure during Qwen4 load")
    return value.value


def batches(arrays, limit):
    if limit < 1:
        raise ValueError("positive byte limit required")
    batch, size = [], 0
    for x in arrays:
        if x.nbytes <= 0:
            continue
        if size and size + x.nbytes > limit:
            yield batch
            batch, size = [], 0
        batch.append(x)
        size += x.nbytes
    if batch:
        yield batch


class _Load:
    """One loading pass, including the expert slots outside model.parameters()."""

    def __init__(self, plan, cancelled=None):
        keys = ("chunk_bytes", "largest_tensor_bytes", "resident_slots",
                "budget_bytes", "estimated_peak_bytes")
        if (any(type(plan.get(k)) is not int or plan[k] <= 0 for k in keys)
                or type(plan.get("manual_chunk")) is not bool
                or not 8 <= plan["resident_slots"] <= 256
                or plan["estimated_peak_bytes"] > plan["budget_bytes"]
                or max(plan["chunk_bytes"], plan["largest_tensor_bytes"]) > plan["estimated_peak_bytes"]):
            raise ValueError("invalid Qwen4 load plan")
        self.plan = plan
        self.cancelled = cancelled
        self.warnings = self.cooldown = self.total = self.largest = 0

    def check_cancelled(self):
        if self.cancelled is not None and self.cancelled.is_set():
            raise RuntimeError("cancelled Qwen4 load")

    def limit(self):
        # Never issue a signal here. The independent watch-mac retains its
        # PID checks, SIGTERM and exit 42 on critical pressure.
        self.check_cancelled()
        if self.warnings:
            time.sleep(0.25)
            self.check_cancelled()
        level = _pressure()
        if level == 2 and self.warnings >= 2:
            # The completed HC3 trials also saw 1–2 warning samples at 1 Hz.
            # Stop submitting work and give macOS a bounded recovery window.
            for _ in range(8):
                time.sleep(0.25)
                self.check_cancelled()
                level = _pressure()
                if level != 2:
                    break
            else:
                raise RuntimeError("sustained memory pressure during Qwen4 load")
        if level >= 4:
            raise RuntimeError("critical memory pressure during Qwen4 load")
        if level not in (1, 2):
            raise RuntimeError("unknown memory pressure during Qwen4 load")
        if level == 2:
            self.warnings += 1
            self.cooldown = 3
        else:
            self.warnings = 0
            self.cooldown = max(0, self.cooldown - 1)
        chunk = self.plan["chunk_bytes"]
        return max(1, chunk // 2) if self.cooldown and not self.plan["manual_chunk"] else chunk

    def groups(self, arrays, mx):
        chunk = self.plan["chunk_bytes"]
        ceiling = max(chunk, self.plan["largest_tensor_bytes"])
        self.total += sum(x.nbytes for x in arrays)
        if self.total > self.plan["estimated_peak_bytes"] or any(x.nbytes > ceiling for x in arrays):
            raise RuntimeError("Qwen4 tensors exceed the approved load plan")
        self.check_peak(mx)
        for batch in batches(arrays, chunk):
            # An indivisible tensor may exceed the target, but only on its own.
            for i, part in enumerate(batches(batch, self.limit())):
                if i:
                    self.limit()
                self.largest = max(self.largest, sum(x.nbytes for x in part))
                yield part
                self.check_peak(mx)

    def check_peak(self, mx):
        self.check_cancelled()
        if mx.get_peak_memory() > self.plan["budget_bytes"]:
            raise RuntimeError("MLX peak exceeded the approved Qwen4 budget")


def materialize(parameters, plan=None):
    data = _materialize(parameters, _Load(plan) if plan is not None else None)
    print("Q4_STAGED", json.dumps(data), flush=True)


def _materialize(parameters, guard):
    import mlx.core as mx
    from mlx.utils import tree_flatten
    count = total = 0
    arrays = [array for _, array in tree_flatten(parameters)]
    groups = batches(arrays, 256 * 2**20) if guard is None else guard.groups(arrays, mx)
    for group in groups:
        # A read-only GPU use per array submits the transfer before decoding.
        # No change to the tensors, the allocator limit or the OS wired limit.
        dependencies = [mx.sum(x.reshape(-1)[::1024].astype(mx.float32), stream=mx.gpu)
                        for x in group if x.nbytes >= 2**20]
        mx.eval(*group, *dependencies)
        count += 1
        total += sum(x.nbytes for x in group)
    data = dict(batches=count, weight_bytes=total, peak_bytes=mx.get_peak_memory())
    if guard is not None:
        guard.limit()
        data.update(offload_bytes=guard.total - total, max_group_bytes=guard.largest,
                    chunk_bytes=guard.plan["chunk_bytes"], budget_bytes=guard.plan["budget_bytes"],
                    estimated_peak_bytes=guard.plan["estimated_peak_bytes"])
    return data


def _verify(module, expected):
    if hashlib.sha256(Path(module.__file__).read_bytes()).hexdigest() != expected:
        raise ValueError(f"unrecognized oMLX loader {module.__name__}")


def register(plan=None, refresh=None, cancelled=None):
    """One private oMLX worker. Leave the original buffer walk and checks intact."""
    from qwen_window import PINNED
    from omlx.utils import model_loading
    _verify(model_loading, PINNED["utils/model_loading.py"])
    original = model_loading.materialize_lazy_state
    pending = None
    if plan is not None:
        from omlx.patches import moe_expert_offload as offload
        _verify(offload, PINNED["patches/moe_expert_offload.py"])
        _Load(plan)  # Validate before installing either hook.
        slots = plan["resident_slots"]
        original_offload = offload.materialize_offload_state

        def admission():
            if cancelled is not None and cancelled.is_set():
                raise RuntimeError("cancelled Qwen4 load")
            return _Load(refresh() if refresh else plan, cancelled)

        def staged_offload(model):
            nonlocal pending
            import mlx.core as mx
            pending = None
            caches = offload.moe_offload_caches(model)
            if (slots == 256 or len({id(c) for c in caches}) != 40 or len(caches) != 40
                    or any(c.capacity != slots or c.full_capacity != slots or c.n_experts != 256
                           for c in caches)):
                raise RuntimeError("Qwen4 expert caches differ from the approved plan")
            arrays = [c.map for c in caches]
            arrays.extend(x for c in caches for triple in c.resident.values()
                          for x in triple if x is not None)
            guard = admission()
            for group in guard.groups(arrays, mx):
                mx.eval(*group)
            guard.limit()
            count = original_offload(model)
            guard.check_peak(mx)
            if count != 40:
                raise RuntimeError("incomplete Qwen4 expert cache materialization")
            # A failed load between the two callbacks must not pin the model.
            pending = (ref(model), guard)
            return count

        offload.materialize_offload_state = staged_offload

    def staged(model):
        nonlocal pending
        if plan is None:
            materialize(model.parameters())
            return original(model)
        import mlx.core as mx
        if slots < 256:
            # oMLX skips the offload pass if its wrapper finds no eligible
            # modules. Do not accidentally materialize the entire checkpoint.
            step, pending = pending, None
            if step is None or step[0]() is not model:
                raise RuntimeError("missing Qwen4 expert offload before model load")
            guard = step[1]
        else:
            guard = admission()
        guard.check_cancelled()
        data = _materialize(model.parameters(), guard)
        result = original(model)
        guard.check_peak(mx)
        data["peak_bytes"] = mx.get_peak_memory()
        print("Q4_STAGED", json.dumps(data), flush=True)
        return result

    model_loading.materialize_lazy_state = staged
