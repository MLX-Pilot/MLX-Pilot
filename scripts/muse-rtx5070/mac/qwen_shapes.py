"""Compare GGUF tensor names and shapes on the two pinned Qwen4 revisions."""
from collections import Counter, defaultdict
import hashlib
import json
import re

from compare_weights import offsets


def inspect(files):
    tensors = {}
    types = Counter()
    details = defaultdict(Counter)
    for path in files:
        with path.open("rb") as f:
            data, base = offsets(f, layout_only=True)
            for k, (shape, dtype, _, where) in data.items():
                if k in tensors or base + where >= path.stat().st_size:
                    raise ValueError(k)
                tensors[k] = shape
                types[dtype] += 1
                details[re.sub(r"^blk\.\d+\.", "", k)][str(shape), dtype] += 1
    inventory = {k: [dict(count=n, shape=json.loads(shape), type_id=t)
                     for (shape, t), n in sorted(group.items())] for k, group in details.items()}
    summary = dict(count=len(tensors), types=types, inventory=inventory,
                   layout_sha256=hashlib.sha256(json.dumps(tensors, sort_keys=True).encode()).hexdigest())
    return summary, tensors
