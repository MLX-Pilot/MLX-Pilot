"""Bound the number of outstanding lazy loads before Metal sees the weights."""
import json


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


def materialize(parameters):
    import mlx.core as mx
    from mlx.utils import tree_flatten
    count = total = 0
    arrays = [array for _, array in tree_flatten(parameters)]
    for group in batches(arrays, 256 * 2**20):
        # A read-only GPU use per array submits the transfer before decoding.
        # No change to the tensors, the allocator limit or the OS wired limit.
        dependencies = [mx.sum(x.reshape(-1)[::1024].astype(mx.float32), stream=mx.gpu)
                        for x in group if x.nbytes >= 2**20]
        mx.eval(*group, *dependencies)
        count += 1
        total += sum(x.nbytes for x in group)
    print("Q4_STAGED", json.dumps(dict(batches=count, weight_bytes=total,
                                      peak_bytes=mx.get_peak_memory())), flush=True)


def register():
    """One private oMLX worker. Leave the original buffer walk and checks intact."""
    import hashlib
    from pathlib import Path
    from omlx.utils import model_loading
    original = model_loading.materialize_lazy_state
    digest = hashlib.sha256(Path(model_loading.__file__).read_bytes()).hexdigest()
    if digest != "4e11537de505423119fb2c57a6b70c7598dd028a4167a7c47f8c203671719c8e":
        raise ValueError("unrecognized oMLX loader")

    def staged(model):
        materialize(model.parameters())
        return original(model)

    model_loading.materialize_lazy_state = staged
