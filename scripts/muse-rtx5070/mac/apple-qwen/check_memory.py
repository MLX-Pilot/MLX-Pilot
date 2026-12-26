"""Run the actual oMLX loading hooks on Metal with small synthetic tensors."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import replay

WATCH = replay.BIN / "watch-mac"
SLOTS = (256, 232, 192)


def worker(slots):
    import staged
    request = dict(bits=4 if slots == 192 else 3, context=4096, resident_slots=slots,
                   expert_bytes=40 * 256 * 128 * 4, other_bytes=96 << 20,
                   largest_tensor_bytes=32 << 20, chunk_bytes=64 << 20)
    plan = json.loads(subprocess.check_output([WATCH, "--plan"], text=True,
                                              input=json.dumps(request), timeout=10))
    print("Q4_MEMORY", json.dumps(plan), flush=True)
    if plan["action"] == "defer":
        raise SystemExit(75)
    if (plan["action"] != "load" or plan["resident_slots"] != slots or not plan["manual_chunk"]
            or plan["kv_bits"] != 16 or plan["chunk_bytes"] != request["chunk_bytes"]):
        raise ValueError("unexpected admission")

    import mlx.core as mx
    import mlx.nn as nn
    if not mx.metal.is_available() or mx.default_device() != mx.gpu:
        raise RuntimeError("Metal is required")
    staged.register(plan)
    from omlx.utils import model_loading
    from omlx.patches import moe_expert_offload as offload
    model = nn.Module()
    model.layers = []
    model.weights = [mx.full((8 * 1024 * 1024,), i, dtype=mx.float32) for i in range(1, 4)]
    if slots < 256:
        # Use small stand-ins for the slot descriptors. The arrays, traversal,
        # both upstream callbacks and the Metal submissions are real.
        for i in range(40):
            layer = nn.Module()
            layer.cache = SimpleNamespace(
                moe_offload_cache=True, capacity=slots, full_capacity=slots, n_experts=256,
                map=mx.full((256,), -1, dtype=mx.int32),
                resident={"test": (mx.full((slots, 128), i, dtype=mx.float32), None, None)})
            model.layers.append(layer)
        if offload.materialize_offload_state(model) != 40:
            raise ValueError("incomplete slot materialization")
    model_loading.materialize_lazy_state(model)
    mx.synchronize()
    if [x[-1].item() for x in model.weights] != [1, 2, 3]:
        raise ValueError("weight contents changed")
    if slots < 256 and any(layer.cache.resident["test"][0][0, 0].item() != i
                           for i, layer in enumerate(model.layers)):
        raise ValueError("slot contents changed")


def check(slots, folder):
    log, mem = folder / "server.log", folder / "mem.jsonl"
    env = dict(os.environ, HOME=str(folder), HF_HOME=str(folder / "hf"),
               HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1")
    with log.open("x") as out:
        child = subprocess.Popen([sys.executable, "-B", __file__, str(slots)], env=env, stdout=out)
        try:
            with subprocess.Popen([WATCH, str(child.pid), mem]) as monitor:
                try:
                    code = child.wait(timeout=60)
                finally:
                    replay.stop(child)
                guard = monitor.wait(timeout=10)
        finally:
            replay.stop(child)
    if guard:
        raise RuntimeError(f"watch-mac exited with {guard}")
    if code == 75:
        print(log.read_text().strip())
        raise SystemExit(75)
    samples = [json.loads(s) for s in mem.read_text().splitlines()]
    if code or not samples or any(row["pressure"] >= 4 for row in samples):
        raise RuntimeError(f"invalid monitored load, exit {code}")
    meta = dict(status="ok")
    replay.record_memory(meta, log, code)
    if meta["status"] != "ok":
        raise ValueError("missing memory evidence")
    load = meta["memory_load"]
    expected = 40 * (slots * 128 + 256) * 4 if slots < 256 else 0
    if (load["batches"] != 2 or load["weight_bytes"] != 96 << 20
            or load["max_group_bytes"] != 64 << 20 or load["offload_bytes"] != expected):
        raise ValueError("unexpected block or slot accounting")
    print(json.dumps(dict(slots=slots, samples=len(samples), watch_exit=guard, **load)), flush=True)


if __name__ == "__main__":
    if len(sys.argv) == 1:
        for count in SLOTS:
            with tempfile.TemporaryDirectory(prefix="pilot-m4-") as tmp:
                check(count, Path(tmp))
    elif len(sys.argv) == 2 and int(sys.argv[1]) in SLOTS:
        worker(int(sys.argv[1]))
    else:
        raise SystemExit("Run check_memory.py without arguments")
