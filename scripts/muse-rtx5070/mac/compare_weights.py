"""Compare matched Q4 tensor payloads byte by byte, regardless of physical order."""
import collections
import json
from pathlib import Path
from replay import WEIGHTS


def offsets(f, *, layout_only=False):
    def num(n):
        raw = f.read(n)
        if len(raw) != n:
            raise ValueError("truncated GGUF header")
        return int.from_bytes(raw, "little")

    def string():
        length = num(8)
        if length > 65536:
            raise ValueError("oversized GGUF name")
        return f.read(length).decode()

    def skip(t, count=1):
        if t == 8:
            for _ in range(count):
                f.seek(num(8), 1)
        elif t == 9:
            skip(num(4), num(8))
        else:
            f.seek(count * [1, 1, 2, 2, 4, 4, 4, 1, 0, 0, 8, 8, 8][t], 1)

    if f.read(4) != b"GGUF" or num(4) != 3:
        raise ValueError("expected GGUF v3")
    n, fields = num(8), num(8)
    alignment = 32
    for _ in range(fields):
        key, kind = string(), num(4)
        if key == "general.alignment" and kind == 4:
            alignment = num(4)
        else:
            skip(kind)
    data = {}
    for _ in range(n):
        label = string()
        shape = [num(8) for _ in range(num(4))]
        dtype, offset = num(4), num(8)
        if layout_only:
            length = None
        elif dtype == 0:
            length = shape[0] * 4
        elif dtype == 12 and len(shape) == 2 and shape[0] % 256 == 0:
            length = shape[0] // 256 * shape[1] * 144
        else:
            raise ValueError("only F32 vectors and Q4_K matrices")
        data[label] = (shape, dtype, length, offset)
    if n != len(data) or (not layout_only and n != 731):
        raise ValueError("unexpected tensor inventory")
    return data, (f.tell() + alignment - 1) // alignment * alignment


def compare():
    groups = collections.defaultdict(collections.Counter)
    with Path(WEIGHTS["q4"]).open("rb") as a, Path(WEIGHTS["meta"]).open("rb") as b:
        left, x = offsets(a)
        right, y = offsets(b)
        for label, item in sorted(left.items(), key=lambda kv: kv[1][-1]):
            if item[:3] != right[label][:3]:
                raise ValueError(label)
            a.seek(x + item[3])
            b.seek(y + right[label][3])
            remain = item[2]
            identical = True
            while remain:
                n = min(remain, 2**20)
                first, second = a.read(n), b.read(n)
                if min(len(first), len(second)) != n:
                    raise ValueError("truncated")
                identical &= first == second
                remain -= n
            stats = groups[label.split(".")[-2]]
            stats["total"] += 1
            stats["identical"] += int(identical)
    return groups


if __name__ == "__main__":
    print(json.dumps(compare(), indent=2, sort_keys=True))
