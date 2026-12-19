"""Three matched rounds of local MLX text generation. No generated code runs."""
import argparse
import hashlib
import json
import os
import platform
import subprocess
from datetime import datetime, timezone
from importlib.metadata import version
from pathlib import Path
from time import perf_counter

CASES = Path(__file__).with_name("cases.mjs")
SEEDS = (101, 202, 303)
CAP = 4096
SAMPLING = dict(temp=0.6, top_p=0.95, top_k=20)


def node(*args, text=""):
    return json.loads(subprocess.check_output(
        ["node", str(CASES), *args], input=text, text=True, encoding="utf-8"
    ))


def digest(value):
    return hashlib.sha256(value.encode("utf-8")).hexdigest()


def plan(direct):
    tasks = node()
    return [t for t in tasks if t["id"] == "code-1"] if direct else tasks


def schema(direct):
    return "mlx-pilot/mlx-direct-code-v1" if direct else "mlx-pilot/mlx-thinking-v1"


def final_span(tokens, start, end, opened):
    # A template may already have opened <think>. Never grade a cut-off thought.
    offset = 0
    for i, token in enumerate(tokens):
        if token == start:
            opened = True
        elif token == end:
            offset, opened = i + 1, False
    return len(tokens) if opened else offset


def sample(mx, mlx_lm, model, tokenizer, sampler, messages, template, limit, seed):
    mx.random.seed(seed)
    mx.reset_peak_memory()
    start, end = tokenizer.think_start_id, tokenizer.think_end_id
    begin = perf_counter()
    prompt = tokenizer.apply_chat_template(messages, add_generation_prompt=True, **template)
    effort = template.get("reasoning_effort")
    if effort and f"Reasoning effort is set to {effort}." not in tokenizer.decode(prompt):
        raise ValueError(f"Chat template did not select {effort}")
    opened = tokenizer.rfind_think_start(prompt) > tokenizer.rfind_think_end(prompt)
    if not template["enable_thinking"] and (opened or tokenizer.rfind_think_end(prompt) < 0):
        raise ValueError("Template did not close thinking for direct generation")
    tokens, times = [], []
    for part in mlx_lm.stream_generate(
        model, tokenizer, prompt, max_tokens=limit, sampler=sampler, prefill_step_size=512
    ):
        times.append(perf_counter() - begin)
        if part.token not in tokenizer.eos_token_ids:
            tokens.append(part.token)
    elapsed = perf_counter() - begin
    offset = final_span(tokens, start, end, opened)
    if not template["enable_thinking"] and offset:
        raise ValueError("Unexpected thinking in direct generation")
    answer = tokenizer.decode(tokens[offset:]).strip()
    visible = next((times[i] for i in range(offset, len(tokens))
                    if tokenizer.decode(tokens[offset:i+1]).strip()), None)
    n = len(tokens)
    return answer, dict(
        seed=seed, finish=part.finish_reason, prompt_tokens=len(prompt),
        output_tokens=n, before_answer_tokens=offset, answer_tokens=n - offset,
        answer_sha256=digest(answer), first_s=times[0], visible_s=visible, total_s=elapsed,
        decode_tps=(n - 1) / (times[n - 1] - times[0]) if n > 1 else None,
        end_to_end_tps=n / elapsed, prompt_tps=part.prompt_tps, peak_mlx_bytes=mx.get_peak_memory()
    )


def run(args, out):
    import mlx.core as mx
    import mlx_lm
    from mlx_lm.sample_utils import make_sampler

    tasks = plan(args.direct_code)
    config = json.loads((args.model / "config.json").read_text())
    weights = {}
    for file in sorted(args.model.glob("model*.safetensors")):
        with file.open("rb") as stream:
            weights[file.name] = hashlib.file_digest(stream, "sha256").hexdigest()
    if not weights:
        raise ValueError("A local MLX checkpoint is required")
    template = {"enable_thinking": not args.direct_code}
    if config["model_type"] == "qwen4_moe":
        template["reasoning_effort"] = "off" if args.direct_code else "xhigh"
    mx.set_cache_limit(256 * 1024**2)
    model, tokenizer = mlx_lm.load(str(args.model.resolve()), lazy=True)
    mapped = 0
    if args.offload_ngram:
        from ngram import offload
        mapped = offload(model, args.model)
    mx.eval(model.parameters())
    if not tokenizer.has_thinking:
        raise ValueError("Expected a thinking model")
    sampler = make_sampler(**SAMPLING)
    header = dict(
        schema=schema(args.direct_code), label=args.label,
        started=datetime.now(timezone.utc).isoformat(), device=mx.device_info()["device_name"],
        os=platform.mac_ver()[0], python=platform.python_version(),
        packages={p: version(p) for p in ("mlx", "mlx-lm", "transformers", "numpy")},
        weights=weights, quant=config.get("quantization"), mapped_bytes=mapped,
        template=template, sampling=SAMPLING, cap=CAP,
        seeds=SEEDS, tasks_sha256=digest(json.dumps(tasks, ensure_ascii=False)),
    )
    print(json.dumps(header), file=out, flush=True)
    print(args.label, "warmup", flush=True)
    sample(mx, mlx_lm, model, tokenizer, sampler,
           [{"role": "user", "content": "Diga oi."}], template, 16, 0)
    for seed in SEEDS:
        for task in tasks:
            answer, row = sample(mx, mlx_lm, model, tokenizer, sampler, task["messages"],
                                 template, CAP, seed)
            row["id"] = task["id"]
            row["correct"] = row["finish"] == "stop" and node(task["id"], text=answer)
            print(json.dumps(row), file=out, flush=True)
            print(args.label, seed, row["id"], row["correct"], row["output_tokens"],
                  "tokens", round(row["total_s"], 2), "s", row["finish"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("label")
    parser.add_argument("output", type=Path)
    parser.add_argument("--offload-ngram", action="store_true")
    parser.add_argument("--direct-code", action="store_true",
                        help="Separate three-seed Python control with thinking disabled")
    os.umask(0o077)
    args = parser.parse_args()
    with args.output.open("x", encoding="utf-8") as out:
        run(args, out)
