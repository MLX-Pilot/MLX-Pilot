"""Cross-check Windows and Mac cases. Do not combine performance across runtimes."""
from collections import defaultdict
import json

from protocol import verify
from report import groups, OUT, HERE, PREVIOUS, read, write


def summarize(rows):
    g = groups(rows)
    out = {}
    for group in ("all", "short", "long", "quality", "produtos"):
        stats = g[group]["stats"]
        small = {key: g[group][key] for key in ("n", "correct", "scored", "visible", "sums")}
        small["median"] = {k: v["median"] if v else None for k, v in stats.items()}
        out[group] = small
    return out


def match(controls, measurements):
    counts = hashes = missing = 0
    for a, b in zip(controls, measurements, strict=True):
        if any(a[k] != b[k] for k in ("id", "limit", "prompt_hash")):
            raise ValueError("different case")
        if a["id"].startswith("warmup-"):
            continue
        original = a.get("prompt_tokens") or a.get("usage", {}).get("prompt_tokens")
        if not original or not b.get("prompt_tokens"):
            missing += 1
        elif original == b["prompt_tokens"]:
            counts += 1
        if a["visible_ms"] is not None and a.get("answer_sha256", a.get("answer_hash")) == b["answer_hash"]:
            hashes += 1
    return dict(equal_input_counts=counts, input_count_unavailable=missing, equal_visible_hashes=hashes)


def compare():
    if verify() != json.loads((OUT / "protocol.json").read_text()):
        raise ValueError("changed protocol")
    windows = {}
    for test in ("windows-muse-main", "windows-qwen-main", "windows-qwen-low"):
        windows[test] = read(HERE / (test + ".jsonl"))
    for test in ("dense-main", "pair-stable-main"):
        windows[test] = read(PREVIOUS.parent / "muse-moe-rtx5070" / test / "results.jsonl")
    mac = defaultdict(list)
    for r in read(OUT / "resultados.jsonl"):
        if r["plan"] == "main":
            mac[r["run"]].append(r)
    for rows in mac.values():
        match(windows["dense-main"], rows)
    result = {"rtx5070": {k: summarize(t) for k, t in windows.items()}, "m4": {}}
    for label, rows in mac.items():
        data = summarize(rows)
        if rows[0]["effort"] == "low":
            data["vs_windows_dense"] = match(windows["dense-main"], rows)
        if "native" in label and "dflash2" in label:
            counterpart = label.replace("native-", "")
            if counterpart in mac:
                data["vs_mlx_lm"] = match(mac[counterpart], rows)
        result["m4"][label] = data
    write(OUT / "comparacao.json", result)
    for label, data in result["rtx5070"].items():
        print(label, *(data[g]["median"]["decode"] for g in ["short", "long"]),
              data["quality"]["correct"], data["produtos"]["correct"], data["all"]["visible"])


if __name__ == "__main__":
    compare()
