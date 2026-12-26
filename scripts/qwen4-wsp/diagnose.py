"""Estimate one residual contrast per attention block, using diagnostic cases only."""
from pathlib import Path
import numpy as np

LAYERS = tuple(range(3, 36, 4))
TAPS = tuple(x for layer in LAYERS for x in (layer - 1, layer))


def read_states(path, rows, *, low=False):
    # STAP contains speculative window rows too. Use the final *input* token only.
    with Path(path).open("rb") as stream:
        header = np.fromfile(stream, "<i4", 4 + len(TAPS))
        if tuple(header) != (0x50415453, 1, 2048, len(TAPS), *TAPS):
            raise ValueError("Invalid tap file or layer order")
        record = np.dtype([("pos", "<i4"), ("token", "<i4"), ("x", "<f4", (len(TAPS), 2048))])
        data = np.fromfile(stream, record)
    if any(row["tokens"] != 1 for row in rows):
        raise ValueError("Expected exactly one generated token per diagnostic input")
    # The pinned template ends in <think> for low, </think> for off. Merged windows include the
    # previous four tokens, and startup writes synthetic windows of token 1.
    starts = np.flatnonzero(data["token"] == (248068 if low else 248069))
    expected = [row["usage"]["prompt_tokens"] - 1 for row in rows]
    if len(starts) != len(rows) or not np.array_equal(data["pos"][starts], expected):
        raise ValueError(f"Cannot identify prompt positions ({len(data)} records, {len(starts)} starts)")
    x = data["x"][starts].astype(np.float64)
    if not np.isfinite(x).all() or np.any(np.linalg.norm(x, axis=2) == 0):
        raise ValueError("Empty or non-finite tap")
    return x[:, 1::2] - x[:, ::2]


def normalize(x):
    norms = np.linalg.norm(x, axis=-1, keepdims=True)
    if np.any(norms < 1e-10) or not np.isfinite(norms).all():
        raise ValueError("No measurable contrast")
    return x / norms


def contrasts(original, cued, base, hint, repeat=None):
    if len(base) != len(hint) or [r["id"] for r in base] != [r["id"] for r in hint]:
        raise ValueError("Unpaired diagnostic runs")
    fixed = [i for i, (a, b) in enumerate(zip(base, hint)) if not a["correct"] and b["correct"]]
    stable = [i for i, (a, b) in enumerate(zip(base, hint)) if a["correct"] and b["correct"]]
    # A tap after the FFN includes the whole block, so the subsequent W_o edit is a hypothesis.
    change = normalize(cued) - normalize(original)
    info = dict(recovered=len(fixed), stable=len(stable))
    if repeat is not None:
        if [r["id"] for r in base] != [r["id"] for r in repeat]:
            raise ValueError("Unpaired low repetition")
        misses = [i for i, (a, b) in enumerate(zip(base, repeat)) if not (a["correct"] and b["correct"])]
        info.update(missed_either=len(misses), missed_both=sum(
            not base[i]["correct"] and not repeat[i]["correct"] for i in misses))
        if len(fixed) < 4:
            fixed, stable = misses, [i for i in range(len(base)) if i not in misses]
            change = normalize(original)
            info.update(method="matched_input_errors")
        else:
            info.update(method="matched_cue_recoveries")
        families = {base[i]["family"] for i in fixed}
        groups = {f: [i for i in stable if base[i]["family"] == f] for f in sorted(families)}
        if any(len(indices) < 2 for indices in groups.values()):
            raise ValueError("Insufficient within-family controls for independent halves")
        info["controls"] = {f: len(ids) for f, ids in groups.items()}
    if min(len(fixed), len(stable)) < 4:
        raise ValueError("Fewer than four examples in one contrast group")

    def direction(part):
        a, b = fixed[part], stable[part]
        if repeat is None:
            return normalize(change[a].mean(axis=0) - change[b].mean(axis=0))
        # The low cues differ by family. Subtract the same cue's stable effect in each half.
        reference = {f: change[ids[part]].mean(axis=0) for f, ids in groups.items()}
        return normalize(np.mean([change[i] - reference[base[i]["family"]] for i in a], axis=0))

    vectors = direction(slice(None))
    similarity = (direction(slice(0, None, 2)) * direction(slice(1, None, 2))).sum(1)
    order = sorted(range(len(LAYERS)), key=lambda i: (-similarity[i], LAYERS[i]))
    info.update(stability={str(l): float(s) for l, s in zip(LAYERS, similarity)},
                selected=[LAYERS[i] for i in order[:2]])
    return {f"L{l}": v.astype(np.float32) for l, v in zip(LAYERS, vectors)}, info
