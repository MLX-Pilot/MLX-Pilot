"""Compare the installed Qwen across efforts without changing the frozen WSP runs."""
import argparse
import hashlib
import itertools
import subprocess
from pathlib import Path

import lab


MODEL = "qwen4-35b-a3b-gsq-rco-q3_k"
LEVELS = ("off", "high", "xhigh")
BATCHES = {"core": ("final", "regression", "history"),
           "extra": ("diagnostic", "cued", "validation", "prompt"),
           "speed": ("speed1", "speed2")}
MAC = lab.read(lab.HERE.parent / "muse-rtx5070/mac/suite.json")["main"]


def inputs(task):
    if task in ("history", "speed1", "speed2", "warmup"):
        def group(name):
            if name == "warmup-0":
                return "warmup"
            return "history" if name in lab.evaluate.HISTORY else "speed"

        return [[j["id"], j["prompt"], j["max_tokens"]] for j in MAC if task.startswith(group(j["id"]))]
    return lab.jobs(task, low=True)[1]


def validate_jobs(rows, jobs, level):
    effort = "qwen" if level == "off" else "qwen-" + level
    for row, (name, prompt, _) in zip(rows, jobs, strict=True):
        if (row["id"] != name or hashlib.sha256(prompt.encode()).hexdigest() != row["prompt_hash"]
                or row["limit"] != -1 or row["effort"] != effort
                or row["model"] != MODEL
                or row["finish"] not in ("length", "stop")):
            raise ValueError(f"Unexpected response to {level} {name}")


def verify(dest, ctx):
    session = dest / "strata"
    cfg = lab.read(session / "profile.json")
    first = lab.read(session / "session.json")["engine"]
    after = lab.read(session / "after.json")
    if (first["gen"] != after["gen"] or first["context"] != ctx or first["mtp_max"] != 3
            or first["drafting"] != "mtp" or first["kv"] != "int8" or first["version"] != "0.1.81"
            or cfg["answer_room"] is not False or cfg["reasoning_budget_tokens"] != 0):
        raise ValueError(f"Unexpected profile in {session}")
    for name in ("stderr.log", "stdout.log", "engine.log"):
        with (session / name).open(encoding="utf8", errors="replace") as log:
            if any("thinking limited to" in line or "thinking capped at" in line for line in log):
                raise ValueError("Unexpected reasoning cap")


def batch(root, name):
    todo = {f"{i:02d}-{level}-{task}": inputs(task)
            for i, (level, task) in enumerate(itertools.product(LEVELS, BATCHES[name]), 1)}
    todo["00-off-warmup"] = inputs("warmup")
    ctx = 8192 if name == "speed" else 4096
    while todo:
        dest = root / f"{name}-{ctx}"
        dest.mkdir(parents=True)
        for label, jobs in todo.items():
            lab.save(dest / (label + ".json"), jobs)
        subprocess.run(["pwsh", "-NoProfile", "-File", lab.HERE / "levels.ps1",
                        "-Dest", dest, "-ContextLength", str(ctx)], check=True)
        verify(dest, ctx)
        retries = {}
        for label, jobs in todo.items():
            rows = lab.rows(dest / (label + ".jsonl"))
            validate_jobs(rows, jobs, label.split("-")[1])
            remaining = [job for r, job in zip(rows, jobs) if r["finish"] == "length"]
            if remaining:
                retries[label] = remaining
        if retries and ctx >= 65536:
            raise RuntimeError(f"Context exhausted for {list(retries)}")
        todo = retries
        ctx *= 2


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dest", type=Path)
    parser.add_argument("batch", choices=[*BATCHES, "all"])
    args = parser.parse_args()
    for name in (BATCHES if args.batch == "all" else [args.batch]):
        batch(args.dest.resolve(), name)
