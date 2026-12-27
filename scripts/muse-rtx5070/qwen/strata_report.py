"""Compare the four isolated Strata sessions. Never include generated text or local paths."""
import argparse
import hashlib
import json
import math
from pathlib import Path
from statistics import median


ARMS = ("A1", "B1", "B2", "A2")
METRICS = ("prefill", "decode", "ttft", "visible_ms", "total_ms")
EXPECTED = {"lookup-0": "12748", "lookup-1": "12755", "lookup-2": "12762"}


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def plan():
    suite = read(Path(__file__).parents[1] / "mac" / "suite.json")["main"]
    prompts = {case["id"]: case["prompt"] for case in suite}
    speed = [("warmup-0", prompts["warmup-0"], 48)]
    lookup = []
    for i in range(3):
        for group in ("short", "long"):
            name = f"{group}-{i}"
            speed.append((name, prompts[name], 128))
        # Ask for a short answer so we can time visible text after reasoning.
        records = prompts[f"long-{i}"].rsplit("\n", 1)[0]
        question = "Qual é a quilometragem do veículo 044? Responda somente com o número."
        lookup.append((f"lookup-{i}", f"{records}\n{question}", 512))
    return {"qwen": speed, "qwen-low": lookup}


def validate(row, job, model, mode):
    name, prompt, limit = job
    usage, timings = row["usage"], row["timings"]
    if (row["id"], row["model"], row["effort"], row["limit"], row["prompt_hash"]) != (
        name, model, mode, limit, hashlib.sha256(prompt.encode()).hexdigest()
    ):
        raise ValueError(f"{name}: different request or order")
    if timings["cache_n"] != 0 or usage["prompt_tokens_details"]["cached_tokens"] != 0:
        raise ValueError(f"{name}: cached prompt")
    if row["finish"] not in ("length", "stop"):
        raise ValueError(f"{name}: failed generation")
    if not (0 < usage["prompt_tokens"] == timings["prompt_n"] <= 4096 - limit
            and 0 < row["tokens"] == usage["completion_tokens"] == timings["predicted_n"] <= limit):
        raise ValueError(f"{name}: invalid token counts")
    if mode == "qwen" and (row["reason_chars"] or usage["completion_tokens_details"]["reasoning_tokens"]
                           or row["tokens"] != limit):
        raise ValueError(f"{name}: expected fixed-length generation without thinking")
    if not all(isinstance(row[k], (int, float)) and math.isfinite(row[k]) and row[k] > 0
               for k in METRICS if k != "visible_ms"):
        raise ValueError(f"{name}: missing native timing")
    visible = row["visible_ms"]
    if ((visible is None) != (not row["answer"].strip()) or row["ttft"] > row["total_ms"]
            or (visible is not None and not row["ttft"] <= visible <= row["total_ms"])):
        raise ValueError(f"{name}: inconsistent stream timings")


def summarize(rows):
    # A censored visible response cannot be treated as fast or silently dropped.
    result = {"n": len(rows), "visible": sum(r["visible_ms"] is not None for r in rows)}
    for key in METRICS:
        values = [r[key] for r in rows]
        result[key] = None if None in values else median(values)
    if rows[0]["id"] in EXPECTED:
        result["correct"] = sum(r["finish"] == "stop" and r["answer"].strip() == EXPECTED[r["id"]]
                                for r in rows)
    return result


def compare(folder):
    runs, samples = {}, {}
    reference = None
    jobs = plan()
    previous_start = 0
    for arm in ARMS:
        path = folder / arm
        start = read(path / "ready.json")["created_at"]
        if start <= previous_start:
            raise ValueError(f"{arm}: reused session or wrong ABBA order")
        previous_start = start
        session, after = read(path / "session.json"), read(path / "after.json")
        engine = session["engine"]
        versions = ("0.2.32", "0.1.81") if arm[0] == "A" else ("0.2.37", "0.1.89")
        if ((session["release"], engine["version"]) != versions or after["gen"] != engine["gen"]
                or after["drafting"] != engine["drafting"]):
            raise ValueError(f"{arm}: wrong engine or restart")
        rows = []
        for mode, cases in jobs.items():
            lines = (path / f"{mode}.jsonl").read_text(encoding="utf-8").splitlines()
            for line, job in zip(lines, cases, strict=True):
                row = json.loads(line)
                validate(row, job, engine["model"], mode)
                rows.append(row)
        # Control 0.2.37 spells out the 12-token lookup window implicit in 0.2.32.
        args = session["command"].split(" --serve ", 1)[1]
        if engine["drafting"] == "mtp" and engine["spec"] == 12:
            args = args.removesuffix(" --lookup-max-t 12")
        settings = {k: engine[k] for k in ("model", "context", "kv", "prefill_cap", "drafting",
                                           "mtp_max", "spec", "conversation_cache_mib")}
        env = read(path / "profile.json").get("env", {})
        profile = (args, session["profileSHA256"], session["files"], settings, env,
                   [r["usage"]["prompt_tokens"] for r in rows])
        if reference is not None and reference != profile:
            raise ValueError(f"{arm}: different weights, settings or input token counts")
        reference = profile
        samples[arm] = rows[1:]
        runs[arm] = {"release": session["release"], "arena_mib": engine["arena_mib"],
                     "pcie_frac_start": engine["pcie_frac"], "pcie_frac_end": after["pcie_frac"],
                     "expert_slots": engine["expert_slots"], "startup_ms": session["startupMs"]}
    groups = {}
    for group in ("short", "long", "lookup"):
        values = {arm: [r for r in rows if r["id"].startswith(group + "-")]
                  for arm, rows in samples.items()}
        for arm in ARMS:
            runs[arm][group] = summarize(values[arm])
        a, b = (summarize(values[side + "1"] + values[side + "2"]) for side in "AB")
        change = {k: 100 * (b[k] / a[k] - 1) if a[k] and b[k] else None for k in METRICS}
        groups[group] = {"A": a, "B": b, "change_pct": change}
    return {"settings": settings, "disable_layer_major": env.get("STRATA_PREFILL_LAYER_MAJOR") == "0",
            "groups": groups, "runs": runs}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["plan", "compare"])
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.action == "plan":
        for mode, jobs in plan().items():
            with (args.folder / f"{mode}.json").open("x", encoding="utf-8") as out:
                json.dump(jobs, out)
    else:
        print(json.dumps(compare(args.folder), indent=2, allow_nan=False))
