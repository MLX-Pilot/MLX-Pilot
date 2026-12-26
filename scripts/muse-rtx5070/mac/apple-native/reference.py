"""Generate private pretokenized test jobs and sanitized metrics with MLX-LM.

Run from a new, private lab directory. Never commit *.private.jsonl.
"""
import argparse
import hashlib
import json
import os
import time
import sys
from pathlib import Path

os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false")
SUITE = Path(__file__).resolve().parents[1] / "suite.json"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(ids):
    return hashlib.sha256(b"".join(int(i).to_bytes(4, "little") for i in ids)).hexdigest()


def reference(model, jobs, step, dest):
    import mlx.core as mx
    from mlx_lm.generate import generate_step
    with (dest / "jobs.private.jsonl").open("x") as private, (dest / "reference.jsonl").open("x") as public:
        for job in jobs:
            sent = job["input_ids"]
            require(sent and len(sent) + job["max_tokens"] <= 4096, "bad context")
            mx.reset_peak_memory()
            ids = []
            start = time.perf_counter()
            first = None
            stream = generate_step(mx.array(sent), model, max_tokens=job["max_tokens"],
                                   prefill_step_size=step)
            for token, _ in stream:
                ids.append(token)
                first = first or time.perf_counter()
                if token in job["eos"] or len(ids) == job["max_tokens"]:
                    break
            stop = time.perf_counter()
            stream.close()
            ms = 1000 * (stop - start)
            ttft = 1000 * (first - start)
            row = dict(id=job["id"], prompt_tokens=len(sent), tokens=len(ids),
                       input_sha256=digest(sent), output_sha256=digest(ids),
                       ttft_ms=ttft, total_ms=ms, prefill=len(sent) * 1000 / ttft,
                       decode=(len(ids)-1) * 1000 / (ms-ttft) if len(ids) > 1 else None,
                       e2e=len(ids) * 1000 / ms, batch=step,
                       peak_bytes=mx.get_peak_memory(), finish="stop" if ids[-1] in job["eos"] else "length")
            print(json.dumps(dict(job, expected_ids=ids)), file=private, flush=True)
            print(json.dumps(row, allow_nan=False), file=public, flush=True)
            print(job["id"], len(sent), len(ids), round(ms, 1), flush=True)


def fixture(dest, settings):
    """Small random quantized model. Same equations, fewer layers and short local window."""
    import mlx.core as mx
    import mlx.nn as nn
    from mlx.utils import tree_flatten
    from mlx_lm.models.muse_glimmer import Model, ModelArgs
    from dataclasses import asdict
    mx.random.seed(42)
    args = ModelArgs(hidden_size=256, intermediate_size=512, num_hidden_layers=4,
                     num_attention_heads=4, head_dim=128, num_key_value_heads=2,
                     vocab_size=256, sliding_window=8)
    model = Model(args)
    model.set_dtype(mx.bfloat16)
    bits = 4 if settings == "mixed" else int(settings)
    config = dict(bits=bits, mode="affine", group_size=64)

    def quantized(path, layer):
        if not hasattr(layer, "to_quantized"):
            return False
        if settings == "mixed" and ".mlp." in path:
            return dict(bits=2 if ".up_proj" in path else 3, mode="affine", group_size=64)
        return True

    nn.quantize(model, **config, class_predicate=quantized)
    model.eval()
    mx.eval(model.parameters())
    (dest / "config.json").write_text(json.dumps(dict(**asdict(args), quantization=config)))
    keys = {"language_model." + k: v for k, v in tree_flatten(model.parameters())}
    mx.save_safetensors(str(dest / "model.safetensors"), keys)
    jobs = [dict(id=f"window-{n}", input_ids=[(i * 7 + 3) % 241 for i in range(n)],
                 max_tokens=12, eos=[]) for n in (1, 7, 8, 9, 10, 14, 24, 42)]
    return model, jobs


def actual(path, plan):
    import gc
    sys.path.insert(0, str(SUITE.parent))
    from mlx_residency import materialize
    from mlx_lm.utils import load_model
    from transformers import AutoTokenizer
    tokenizer = AutoTokenizer.from_pretrained(path, local_files_only=True, trust_remote_code=False)
    template = (path / "chat_template.jinja").read_text()
    suite = json.loads(SUITE.read_text())
    if plan == "smoke":
        cases = [dict(c, max_tokens=8 if idx == 0 else 16) for idx, c in enumerate(suite["probe"][:2])]
    elif plan == "window":
        cases = [dict(c, max_tokens=16) for c in suite["main"][:3]]
    else:
        cases = suite[plan]
    jobs = []
    for c in cases:
        rendered = tokenizer.apply_chat_template(
            [dict(role="user", content=c["prompt"])], reasoning_effort="low", current_date="2026-12-19",
            add_generation_prompt=True, tokenize=False, chat_template=template)
        require("Reasoning strength: 8." in rendered, "wrong reasoning level")
        ids = tokenizer.encode(rendered, add_special_tokens=False)
        jobs.append(dict(id=c["id"], input_ids=ids, max_tokens=c["max_tokens"], eos=[200001, 200008]))
    del tokenizer
    gc.collect()
    print("tokenized", len(jobs), flush=True)
    model, _ = load_model(path, lazy=True)
    print("created lazy tower", flush=True)
    materialize(model)
    return model, jobs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dest", type=Path)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--model", type=Path)
    source.add_argument("--fixture", choices=["2", "3", "4", "mixed"])
    parser.add_argument("--plan", choices=["smoke", "window", "probe", "main"], default="window")
    parser.add_argument("--batch", type=int, default=256)
    args = parser.parse_args()
    require(1 <= args.batch <= 1024, "invalid batch")
    args.dest.mkdir()
    import mlx.core as mx
    mx.set_cache_limit(256 * 1024**2)
    pair = fixture(args.dest, args.fixture) if args.fixture else actual(args.model.resolve(), args.plan)
    if args.fixture:
        reference(*pair, args.batch, args.dest)
    else:
        from mlx_lm.generate import generation_stream, wired_limit
        with wired_limit(pair[0], [generation_stream]):
            reference(*pair, args.batch, args.dest)


if __name__ == "__main__":
    os.umask(0o077)
    main()
