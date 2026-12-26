"""Aggregate the allowlisted Rust metrics. No chat/log text in the output."""
import argparse
import hashlib
import json
import math
import re
import statistics as st
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parents[2] / "docs/benchmarks/muse-qwen-m4"
OUT = PREVIOUS / "2026-12-19-replay"
PUBLIC = set("""
id prompt_hash limit model effort ttft visible_ms reason_chars answer_hash answer_chars finish
score total_ms tokens decode prefill e2e prompt_tokens cache_n draft_n draft_n_accepted
reasoning_tokens visible_tokens retokenized_visible_tokens
""".split())
OLD = set("""
accepted answer_sha256 cached decode_tps drafts e2e_tps finish group id max_tokens
messages_sha256 ok prefill_tps prompt_sha256 prompt_tokens rss_bytes run started swap_mib
tokens total_s ttft_s
""".split())
MEASURES = ("decode", "prefill", "ttft", "visible_ms", "total_ms", "tokens", "e2e",
            "reason_chars", "answer_chars", "prompt_tokens", "retokenized_visible_tokens")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def weights(lab, family):
    for name, desc in json.loads((OUT / "manifest.json").read_text())["models"].items():
        folders = {"MLX": {"mmlx", "assist"}, "BF16": {"bf16"}, "QMLX": {"qmlx", "qdraft"}}
        if family in folders and desc["folder"] not in folders[family]:
            continue
        if family in {"Muse", "Qwen4"} and (family not in name or desc["folder"] != "."):
            continue
        for file, info in desc["files"].items():
            path = lab / desc["folder"] / file
            if path.stat().st_size != info["bytes"]:
                raise ValueError(file)
            if "git_blob" in info:
                content = path.read_bytes()
                header = f"blob {len(content)}".encode() + bytes([0])
                valid = hashlib.sha1(header + content).hexdigest() == info["git_blob"]
            else:
                valid = digest(path) == info["sha256"]
            if not valid:
                raise ValueError(file)
            print(file, "OK", flush=True)


def read(path):
    with path.open() as stream:
        return [json.loads(row) for row in stream]


def write(path, data):
    if path.suffix == ".jsonl":
        raw = "".join(json.dumps(row, sort_keys=True, allow_nan=False) + "\n" for row in data)
    else:
        raw = json.dumps(data, indent=2, sort_keys=True, allow_nan=False) + "\n"
    if re.search(r"/Users/|/private/|/var/folders/|Bearer |hf_[A-Za-z0-9]{16}", raw):
        raise ValueError("private path or credential")
    path.write_text(raw)


def historical(row):
    if set(row) != OLD:
        raise ValueError("unknown historical key")
    return dict(id=row["id"], group=row["group"], ttft=row["ttft_s"] * 1000,
                visible_ms=row["ttft_s"] * 1000, total_ms=row["total_s"] * 1000,
                score=row["ok"], tokens=row["tokens"], prompt_tokens=row["prompt_tokens"],
                draft_n=row["drafts"], draft_n_accepted=row["accepted"], cache_n=row["cached"],
                finish=row["finish"], decode=row["decode_tps"], prefill=row["prefill_tps"],
                e2e=row["e2e_tps"])


def distribution(values):
    if not values:
        return None
    median = st.median(values)
    return dict(median=round(median, 5), mad=round(st.median(abs(x - median) for x in values), 5),
                lo=round(min(values), 5), hi=round(max(values), 5), n=len(values))


def group(row):
    if "group" in row:
        return row["group"] if row["group"] not in ("json", "loja", "tools") else "list60"
    prefix = row["id"].split("-")[0]
    return prefix if "-" in row["id"] else "quality"


def aggregate(rows):
    sums = {k: sum(r.get(k) or 0 for r in rows) if any(r.get(k) is not None for r in rows)
            else None for k in ["draft_n", "draft_n_accepted", "cache_n", "tokens", "total_ms"]}
    if sums["draft_n"]:
        sums["acceptance"] = round(sums["draft_n_accepted"] / sums["draft_n"], 6)
    return dict(n=len(rows), visible=sum(r["visible_ms"] is not None for r in rows),
                scored=sum(r["score"] is not None for r in rows),
                correct=sum(r["score"] is True for r in rows),
                finish=dict(Counter(r["finish"] for r in rows)), sums=sums,
                stats={k: distribution([r[k] for r in rows if r.get(k) is not None]) for k in MEASURES})


def groups(rows):
    measured = [r for r in rows if group(r) != "warmup"]
    return {g: aggregate([r for r in measured if group(r) == g or g == "all"])
            for g in {group(r) for r in measured} | {"all"}}


def memory(samples, meta):
    during = [s for s in samples if meta.get("begin_ms", 0) <= s["unix_ms"] <= meta.get("end_ms", math.inf)]
    def values(key, seq=samples):
        return [s[key] for s in seq if s.get(key) is not None]
    if not samples:
        return None
    return dict(samples=len(samples), peak_rss_kib=max(values("rss_kib")),
                pressure_counts=dict(Counter(values("pressure"))),
                swap_delta_mib=round(meta["after"]["swap_mib"] - meta["before"]["swap_mib"], 2),
                peak_swap_mib=max(values("swap_used_mib")), page_size=samples[0]["page_size_bytes"],
                swapout_pages=samples[-1]["swapouts"] - samples[0]["swapouts"],
                swapin_pages=samples[-1]["swapins"] - samples[0]["swapins"],
                system={k: distribution(values(k)) for k in ("free_pages", "inactive_pages", "wired_pages",
                                                             "compressor_pages", "gpu_used_bytes")},
                during={k: distribution(values(k, during)) for k in ("cpu_pct", "gpu_pct", "rss_kib")})


def buffers(path):
    log = path.read_text(errors="replace")
    # Numeric fields only. Split buffers can overlap in physical memory.
    return dict(
        layers=re.findall(r"offloaded (\d+/\d+) layers to GPU", log),
        flash=re.findall(r"flash_attn\s+= (enabled|disabled)", log),
        fusion=re.findall(r"use fusion\s+= (true|false)", log),
        optimize=re.findall(r"use graph optimize\s+= (true|false)", log),
        fusions={key: int(n) for key, n in re.findall(r"ggml_metal_free: - ([A-Z_+]+): (\d+)", log)},
        buffers=[dict(device=d, kind=k, mib=float(n)) for d, k, n in re.findall(
            r"(\w+) (model|compute|KV) buffer size =\s*([\d.]+) MiB", log)],
        kv=[dict(cells=int(c), layers=int(l), k=k, v=v) for c, l, k, v in re.findall(
            r"\(\s*(\d+) cells,\s*(\d+) layers, [^\n]*?K \((\w+)\):.*?V \((\w+)\):", log)])


def graph(path):
    graphs = []
    for line in path.open(errors="replace"):
        if "## SPLIT #0:" in line:
            graphs.append({})
        node = re.search(r"node #\s*\d+ \(\s*([^)]*)\): .*?\[\s*(\w+)\s+.*?\] use=\d+,c=1:", line)
        if node and graphs:
            backend = graphs[-1].setdefault(node[2], Counter())
            backend[node[1].strip()] += 1
    return graphs


def old_plan(rows):
    plan = json.loads((PREVIOUS / "plan.json").read_text())
    for r, case in zip(rows, plan, strict=True):
        if any(r[k] != case[k] for k in ("id", "group", "max_tokens", "prompt_sha256")):
            raise ValueError("changed historical case")
    return [historical(r) for r in rows]


def attempts(lab):
    # Include failed or interrupted processes, even without an HTTP request.
    results = {}
    for base in ("jobs", "native/parity", "native/parity2", "native/parity3"):
        for path in sorted((lab / base).glob("*/meta.json")):
            meta = json.loads(path.read_text())
            samples = read(path.parent / "mem.jsonl")
            meta["memory"] = memory(samples, meta)
            if any(s["critical"] for s in samples):
                meta["pressure_trace"] = [
                    {k: s[k] for k in ("pressure", "rss_kib", "wired_pages", "compressor_pages",
                                       "gpu_used_bytes", "swap_used_mib", "sigterm_sent")} for s in samples]
            results[str(path.parent.relative_to(lab))] = meta
    # A transport interruption can leave a directory without final process metadata.
    for path in sorted((lab / "runs").glob("*-interrupted")):
        samples = read(path / "mem.jsonl")
        rows = read(path / "raw.jsonl")
        results[path.name] = dict(status="interrupted", excluded_rows=len(rows),
                                  samples=len(samples), last_ms=samples[-1]["unix_ms"],
                                  peak_rss_kib=max(s["rss_kib"] for s in samples),
                                  max_pressure=max(s["pressure"] for s in samples))
    write(OUT / "processos.json", results)


def summarize(lab):
    attempts(lab)
    published, historical_rows, runs, traces = [], [], {}, {}
    for p in sorted((lab / "runs").glob("*/meta.json")):
        meta = json.loads(p.read_text())
        name = meta["label"]
        run = p.parent
        if name == "mx4-native-ssd-probe" and (lab / "native/prestage").is_file():
            meta["binary"] = digest(lab / "native/prestage")
            meta["loading"] = "prestage"
        mem = run / "mem.jsonl"
        if mem.exists():
            meta["memory"] = memory(read(mem), meta)
        if not name.startswith(("omlx", "mx")):
            meta["backend"] = buffers(run / "server.log")
        runs[name] = meta
        if meta["status"] != "ok":
            continue
        if meta["plan"] == "trace":
            traces[name] = graph(run / "server.log")
            continue
        rows = read(run / "raw.jsonl")
        if meta["plan"] == "historical":
            actual = old_plan(rows)
            historical_rows.extend(rows)
        else:
            actual = [{k: r[k] for k in PUBLIC} for r in rows]
            if name.startswith("mx"):
                meta["allocations"] = {
                    k: distribution([r["usage"][k] for r in rows if isinstance(r.get("usage", {}).get(k), int)])
                    for k in ("peak_mlx_bytes", "load_mlx_bytes", "kv_bytes", "peak_memory_bytes",
                              "draft_kv_bytes", "active_bytes", "cache_bytes", "offloaded_bytes",
                              "requested_bytes", "projections_per_decode", "affine_matrices") }
                if "native" in name and "dflash2" in name:
                    fields = ("draft_ms", "verify_ms", "draft_n_raw", "n_verifications")
                    meta["verification"] = {
                        k: distribution([r["usage"][k] for r in rows[1:]]) for k in fields}
            published.extend(dict(r, run=name, plan=meta["plan"]) for r in actual)
        meta["groups"] = groups(actual)
    write(OUT / "resultados.jsonl", published)
    if historical_rows:
        write(OUT / "historico.jsonl", historical_rows)
    write(OUT / "resumo.json", runs)
    write(OUT / "grafos.json", traces)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("lab", type=Path)
    ap.add_argument("--verify", choices=["Muse", "Qwen4", "MLX", "BF16", "QMLX", "all"])
    args = ap.parse_args()
    if args.verify:
        weights(args.lab, "" if args.verify == "all" else args.verify)
    else:
        summarize(args.lab)
