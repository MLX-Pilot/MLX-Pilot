"""Run the native historical corpus on MLX-LM with paged Qwen4 or Muse 1.5 text."""
import argparse
import hashlib
import json
import os
import re
import subprocess
from datetime import datetime, timezone
from pathlib import Path
from time import perf_counter


def memory(pid):
    # Point samples. System swap is not attributable to a single process.
    swap = subprocess.check_output(["sysctl", "-n", "vm.swapusage"], text=True)
    rss = subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)], text=True)
    return dict(swap_mib=float(re.search(r"used =\s*([\d.]+)M", swap)[1]),
                rss_bytes=int(rss) * 1024)


def local(weights, grouped, step, muse_template):
    import mlx.core as mx
    import mlx_lm
    from mlx_lm.sample_utils import make_sampler
    from ngram import offload

    config = json.loads((weights / "config.json").read_text())
    if muse_template:
        if config["model_type"] != "muse_glimmer" or grouped:
            raise ValueError("Expected Muse weights without PLE grouping")
        template = dict(chat_template=muse_template.read_text(), reasoning_effort="low",
                        current_date="2026-12-19")
        marker = "<|start|>assistant to=user<|message|>"
    else:
        if config["model_type"] != "qwen4_moe":
            raise ValueError("Expected Qwen4 or a direct Muse template")
        template = dict(enable_thinking=False, reasoning_effort="off")
        marker = "Reasoning effort is set to off."
    mx.set_cache_limit(256 * 1024**2)
    model, tokenizer = mlx_lm.load(str(weights.resolve()), lazy=True)
    mapped = 0 if muse_template else offload(model, weights, grouped=grouped)
    mx.eval(model.parameters())
    sampler = make_sampler(temp=0)

    def generate(messages, limit):
        mx.reset_peak_memory()
        start = perf_counter()
        prompt = tokenizer.apply_chat_template(messages, add_generation_prompt=True, **template)
        if len(prompt) + limit > 4096 or marker not in tokenizer.decode(prompt):
            raise ValueError("Unexpected context or thinking mode")
        pieces, visible = [], None
        for part in mlx_lm.stream_generate(model, tokenizer, prompt, max_tokens=limit,
                                           sampler=sampler, prefill_step_size=step):
            if part.text.strip() and visible is None:
                visible = perf_counter() - start
            pieces.append(part.text)
        elapsed = perf_counter() - start
        return "".join(pieces), dict(
            tokens=part.generation_tokens, prompt_tokens=part.prompt_tokens,
            decode_tps=part.generation_tps, prefill_tps=part.prompt_tps,
            ttft_s=visible, total_s=elapsed, finish=part.finish_reason,
            peak_mlx_bytes=mx.get_peak_memory(), mapped_bytes=mapped,
        )
    return generate


def run(args, out):
    cases = json.loads(subprocess.check_output([args.corpus, "plan"]))
    if args.suite == "probe":
        cases = cases[:20]
    elif args.suite == "screen":
        cases = [c for c in cases[:20] if c["group"] == "quality" or c["id"].endswith("-0")]
    elif args.suite == "lists":
        cases = [cases[0], *cases[20:]]
    generate = local(args.weights, args.grouped, args.step, args.muse_template)
    for case in cases:
        messages = [dict(role="user", content=case["prompt"])]
        message_bytes = json.dumps(messages, ensure_ascii=False, separators=(",", ":")).encode()
        started = datetime.now(timezone.utc).isoformat()
        answer, row = generate(messages, case["max_tokens"])
        if (row["ttft_s"] is None or "<think>" in answer or not 0 < row["tokens"] <= case["max_tokens"]
                or row["prompt_tokens"] + case["max_tokens"] > 4096):
            raise ValueError(f"Invalid response or prompt length in {case['id']}")
        grade = json.loads(subprocess.check_output(
            [args.corpus, "score"], input=json.dumps(dict(id=case["id"], answer=answer)).encode()
        ))
        row.update(grade, run=args.label, started=started,
                   messages_sha256=hashlib.sha256(message_bytes).hexdigest(),
                   e2e_tps=row["tokens"] / row["total_s"], **memory(os.getpid()))
        print(json.dumps(row, allow_nan=False), file=out, flush=True)
        print(args.label, case["id"], row["ok"], row["tokens"], row["decode_tps"],
              round(row["total_s"], 2), "s", row["swap_mib"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("label")
    parser.add_argument("output", type=Path)
    parser.add_argument("--suite", choices=("historical", "probe", "screen", "lists"), default="probe")
    parser.add_argument("--weights", type=Path, required=True)
    parser.add_argument("--muse-template", type=Path)
    parser.add_argument("--grouped", action="store_true")
    parser.add_argument("--step", type=int, default=512)
    args = parser.parse_args()
    if args.step < 1:
        parser.error("Use a positive prefill step")
    os.umask(0o077)
    with args.output.open("x", encoding="utf-8") as out:
        run(args, out)
