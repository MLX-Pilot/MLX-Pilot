"""Count only final answers for the paired HC3 replay. No prompt or completion text exported."""
import argparse
import json
from pathlib import Path
import re
import subprocess

from results import BIN, OUT as PRIOR, attempt, read, review_key, reviewed, summary, write
from report import group, distribution

OUT = PRIOR.parent / "2026-12-20-hc3-high"


def audit(log, rows, expected):
    modes = re.findall(r"^Q4_EFFORT (high|off) (\d+)$", log, re.M)
    budgets = re.findall(r"Chat completion: model=Qwen4-35B-A3B-3bit-text, .*?"
                         r"finish_reason=(\w+), max_tokens=(\d+), request_max_tokens=(\d+)", log)
    for row, (mode, count), (stop, used, requested) in zip(rows, modes, budgets, strict=True):
        if (mode != expected or row["prompt_tokens"] != int(count)
                or row["finish"] != stop or int(used) != int(requested)
                or row["limit"] != int(used) or int(used) + int(count) > 4096
                or row["model"] != "Qwen4-35B-A3B-3bit-text" or row["cache_n"] != 0
                or row["effort"] != ("qwen-omlx-high" if mode == "high" else "qwen-omlx")):
            raise ValueError("unexpected effective prompt, budget, cache or finish")
    return dict(mode=expected, audited=len(modes), blocked=log.count("Q4_RECOVERY_BLOCKED"),
                max_context=max(r["limit"] + r["prompt_tokens"] for r in rows))


def collect(lab):
    from tokenizers import Tokenizer
    tok = Tokenizer.from_file(str(lab / "qmlx/tokenizer.json"))
    attempts, engines, data = {}, {}, []
    for meta in sorted((lab / "q-runs").glob("mxq-*/meta.json")):
        path = meta.parent
        if not re.fullmatch(r"mxq-(?:chunks-)?hc3(?:-high)?-q53(?:-room|-wide)?-[a-z0-9-]+", path.name):
            raise ValueError("unexpected replay")
        item, rows, details = attempt(path)
        attempts[path.name] = item
        if details is None:
            continue
        info = details["metadata"]
        if (info["ple_mode"] != "mmap" or info["checkpoint"]["bits"] != 3
                or any(info[k] != dict(down_bits=3, up_bits=3, down_group=64, up_group=64)
                       for k in ("fused_forward", "prefill_forward"))):
            raise ValueError("missing 3-bit HC3 or PLE evidence")
        info["effort"] = audit((path / "server.log").read_text(errors="replace"), rows,
                               "high" if item["profile"].endswith("-high") else "off")
        for request, raw in zip(details["requests"], read(path / "raw.jsonl"), strict=True):
            request["answer_reencoded"] = len(tok.encode(raw["answer"], add_special_tokens=False).ids)
        engines[path.name] = details
        data.extend(rows)
    OUT.mkdir(exist_ok=True)
    write(OUT / "resultados.jsonl", data)
    write(OUT / "execucoes.json", attempts)
    write(OUT / "motores.json", engines)


def analyze(rows, decisions, engines):
    verdicts = reviewed(rows, decisions)
    for row in rows:
        if (row["score"] is False and row["visible_ms"] is None
                and verdicts[review_key(row)]["content"]):
            raise ValueError("cannot credit a missing final answer")
    result = summary(rows, verdicts)
    if set(result) != set(engines):
        raise ValueError("trial names differ")
    for name, report in result.items():
        trial = [r for r in rows if r["run"] == name]
        engine = engines[name]
        if engine["metadata"]["effort"]["audited"] != len(trial):
            raise ValueError("missing effort checks")
        pairs = list(zip(trial, engine["requests"], strict=True))
        for row, evidence in pairs:
            if (row["id"], row["prompt_tokens"], row["tokens"]) != (
                    evidence["id"], evidence["prompt"], evidence["tokens"]):
                raise ValueError("request mismatch")
        for label, stats in report.items():
            sample = pairs[4:] if label == "new" else [
                (r, e) for r, e in pairs[1:] if label == "all" or group(r) == label]
            if len(sample) != stats["n"]:
                raise ValueError("wrong subset")
            final = sum(e["answer_reencoded"] for r, e in sample if r["visible_ms"] is not None)
            stats["scored_visible"] = sum(r["score"] is not None and r["visible_ms"] is not None
                                          for r, e in sample)
            stats["answer_reencoded"] = final
            stats["answer_tps_wall"] = round(1000 * final / stats["sums"]["total_ms"], 5)
            stats["reasoning_reported"] = sum(r["reasoning_tokens"] is not None for r, e in sample)
            stats["reasoning_estimate"] = sum((r["reasoning_tokens"] or 0) for r, e in sample)
            stats["stopped_visible"] = sum(r["finish"] == "stop" and r["visible_ms"] is not None
                                           for r, e in sample)
            stats["thinking_requests"] = sum(r["reason_chars"] > 0 for r, e in sample)
            stats["wait_after_first_ms"] = distribution(
                [r["visible_ms"] - r["ttft"] for r, e in sample if r["visible_ms"] is not None])
    return result


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--lab", type=Path)
    cli.add_argument("--collect-only", action="store_true")
    args = cli.parse_args()
    if args.lab:
        collect(args.lab)
    data = OUT / "resultados.jsonl"
    subprocess.run([BIN / "compare-muse", "--validate-replay", data], check=True)
    if not args.collect_only:
        report = analyze(read(data), json.loads((OUT / "revisao.json").read_text()),
                         json.loads((OUT / "motores.json").read_text()))
        write(OUT / "resumo.json", report)


if __name__ == "__main__":
    main()
