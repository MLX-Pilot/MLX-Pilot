"""Compare tokenizer counts with Windows without opening model weights."""
import argparse
import hashlib
import json
from pathlib import Path

from routing import Messages
from server import HERE, Prompts, TEMPLATE_SHA


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def check(path):
    prompts = Prompts(path)
    plan = json.loads((HERE.parent / "suite.json").read_text())["main"]
    reference = HERE.parents[3] / "docs/benchmarks/muse-moe-rtx5070/dense-main/results.jsonl"
    rows = []
    for case, line in zip(plan, reference.read_text().splitlines(), strict=True):
        ref = json.loads(line)
        rendered = prompts.render([{"role": "user", "content": case["prompt"]}])
        n = len(prompts.encode(rendered))
        if (case["id"] != ref["id"] or digest(case["prompt"]) != ref["prompt_hash"]
                or n != ref["timings"]["prompt_n"] or case["max_tokens"] != ref["limit"]):
            raise ValueError(f"Mismatch for {case['id']}, MLX {n}, Windows {ref['timings']['prompt_n']}")
        if not rendered.startswith("<|begin_of_text|>"):
            raise ValueError("Missing BOS")
        rows.append(dict(id=case["id"], rendered_sha256=digest(rendered),
                         without_bos_sha256=digest(rendered.removeprefix("<|begin_of_text|>")),
                         prompt_n=n))
    if rows[0]["without_bos_sha256"] != "44f68b8d07169eee44ffa7301c806d44132c396ed3db6ddee3a39cf1eb3e6bd6":
        raise ValueError("Renderer diverged from the llama.cpp warmup prompt")
    if prompts.plain("<|eom|>") == prompts.encode("<|eom|>"):
        raise ValueError("Special control token was parsed in plain text")
    for prefix in (" to=self<|message|>synthetic<|eom|><|start|>assistant", ""):
        parser = Messages(prompts.tok)
        example = "Olá 🌌, português e العربية"
        tokens = prompts.encode(prefix + " to=user<|message|>" + example + "<|eot|>")
        events = [parser.push(token) for token in tokens]
        if ("".join(r.get("content", "") for r in events) != example
                or any("synthetic" in str(r) for r in events)):
            raise ValueError("Recipient boundary or unicode decoding")
    return dict(template_sha256=TEMPLATE_SHA, context=4096, cases=rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    print(json.dumps(check(parser.parse_args().path), indent=2))
