"""Audit the UTF-8 prompts and limits independently from the Rust client."""
from hashlib import sha256
import json
from report import HERE, PREVIOUS, OUT, digest, read, write


def prompt(case):
    return sha256(case["prompt"].encode()).hexdigest(), case["max_tokens"]


def verify():
    suite = json.loads((HERE / "suite.json").read_text())
    old = json.loads((PREVIOUS / "plan.json").read_text())
    pairs = {prompt(case) for case in old}
    overlap = [c["id"] for c in suite["main"] if prompt(c) in pairs]
    if len(overlap) != 8 or any(not c.startswith(("short-", "long-")) for c in overlap):
        raise ValueError("unexpected historical intersection")
    sources = sorted(HERE.glob("windows-*.jsonl"))
    if len(sources) != 7:
        raise ValueError("missing Windows files")
    for folder in ("dense-main", "pair-stable-main"):
        sources.append(PREVIOUS.parent / "muse-moe-rtx5070" / folder / "results.jsonl")
    out = dict(suite_sha256=digest(HERE / "suite.json"), legacy_plan_sha256=digest(PREVIOUS / "plan.json"),
               common_text_and_limits=overlap, references={})
    for path in sources:
        rows = read(path)
        plan = "main" if len(rows) == 25 else "probe"
        for row, case in zip(rows, suite[plan], strict=True):
            if row["id"] != case["id"] or (row["prompt_hash"], row["limit"]) != prompt(case):
                raise ValueError(path)
        out["references"][path.stem if path.parent == HERE else path.parent.name] = dict(
            plan=plan, count=len(rows), sha256=digest(path))
    return out


if __name__ == "__main__":
    write(OUT / "protocol.json", verify())
