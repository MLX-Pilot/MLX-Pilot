"""Offline Metal parity test with two artificial, four-layer Muse towers.

The assistant has two layers, nonzero dynamic convolutions and a top-16
conditional selector. The production checkpoint is never opened here.
"""
import argparse
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

from reference import digest, fixture, require

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "mlx-lab"))

import mlx.core as mx
from mlx.utils import tree_flatten
from mlx_vlm.speculative.drafters.dflash2 import Model, ModelConfig

from assistant import quantize, speculate


def build_pair(dest, constant):
    target, jobs = fixture(dest, "4")
    mx.random.seed(123)
    config = ModelConfig(
        hidden_size=256, intermediate_size=512, head_dim=128,
        num_attention_heads=4, num_key_value_heads=2, vocab_size=256,
        num_target_layers=4, target_layer_ids=[0, 2], num_hidden_layers=2,
        layer_types=["sliding_attention"] * 2, sliding_window=8, block_size=16,
        mask_token_id=238, conv_group_size=16, conv_kernel_size=2,
        selector_rank=64, selector_top_k=16, rms_norm_eps=1e-5, rope_theta=500000,
    )
    draft = Model(config)
    for layer in draft.layers:
        for conv in (layer.attention_conv, layer.mlp_conv):
            conv.base_kernel = mx.random.normal(conv.base_kernel.shape) * 0.25
    draft.set_dtype(mx.bfloat16)
    quantize(draft)
    draft.eval()
    if constant:
        # Construct an unambiguous, fully accepted path. The teacher and
        # assistant both predict index 3, with or without the draft cutoff.
        def fill(matrix, number):
            matrix.scales = mx.zeros_like(matrix.scales)
            matrix.biases = mx.full(matrix.biases.shape, number, dtype=matrix.biases.dtype)

        fill(target.model.embed_tokens, 1)
        for block in target.layers:
            for norm in (block.post_attention_layernorm, block.post_feedforward_layernorm):
                norm.weight = -mx.ones_like(norm.weight)
        for block in draft.layers:
            fill(block.self_attn.o_proj, 0)
            fill(block.mlp.down_proj, 0)
        table = draft.candidate_selector.predecessor_codebook
        table.weight = mx.zeros_like(table.weight)
        fill(target.lm_head, 0)
        target.lm_head.biases[3, :] = 1
        # Only this newly created synthetic directory is ever written.
        tensors = {"language_model." + key: value for key, value in tree_flatten(target.parameters())}
        mx.save_safetensors(str(dest / "model.safetensors"), tensors)
        jobs = [dict(id=f"full-{n}", input_ids=[1] * 7, max_tokens=n, eos=[]) for n in (3, 8, 10, 17)]
    else:
        jobs += [dict(id=f"tail-{n}", input_ids=[5, 9], max_tokens=n, eos=[]) for n in (1, 2)]
    mx.eval(target.parameters(), draft.parameters())
    (dest / "draft").mkdir()
    mx.save_safetensors(str(dest / "draft" / "model.safetensors"), dict(tree_flatten(draft.parameters())))
    return target, draft, jobs


class Recorder:
    def __init__(self, model):
        self.config = model.config
        self.reset = model.reset
        self.model = model
        self.parts = []

    def draft_block(self, *args):
        block = self.model.draft_block(*args)
        self.parts.append(block)
        return block

    def digest(self):
        sha = hashlib.sha256()
        for part in self.parts:
            ids = part[0].tolist()
            for x in [len(ids), *ids]:
                sha.update(x.to_bytes(4, "little"))
        return sha.hexdigest()


def reference(target, draft, job, window, cutoff):
    recorder = Recorder(draft)
    stats = {}
    predictions = list(speculate(target, recorder, job["input_ids"], target.make_cache(),
                                 job["max_tokens"], 5, stats, window, cutoff))
    return dict(input_sha256=digest(job["input_ids"]), output_sha256=digest(predictions),
                draft_sha256=recorder.digest(), tokens=len(predictions), draft_n=stats["draft_n"],
                draft_n_accepted=stats["draft_n_accepted"], draft_n_raw=sum(p.shape[-1] for p in recorder.parts),
                n_verifications=len(predictions) - stats["draft_n_accepted"] - 1)


def native(binary, path, jobs, window, cutoff, flags):
    args = [binary, path, "--stdio", "--batch", "5", "--draft", path / "draft",
            "--window", str(window), "--p-min", str(cutoff), *flags]
    proc = subprocess.run(args, env={"PATH": "/usr/bin:/bin"}, check=True, capture_output=True,
                          text=True, timeout=90, input="".join(json.dumps(j) + "\n" for j in jobs))
    data = iter(map(json.loads, proc.stdout.splitlines()))
    require(next(data)["ready"] is True, "missing ready")
    for job in jobs:
        ids = []
        while "token" in (row := next(data)):
            ids.append(row["token"])
        require(row["done"] and row["id"] == job["id"] and row["tokens"] == len(ids)
                and row["output_sha256"] == digest(ids), "invalid stream framing")
        require((row["requested_bytes"] > 0) == ("--ssd-embed" in flags), "unexpected SSD reads")
        require(row["draft_n_accepted"] <= row["draft_n"] <= row["draft_n_raw"]
                and row["tokens"] == 1 + row["draft_n_accepted"] + row["n_verifications"], "bad counters")
        yield row
    require(next(data, None) is None, "unexpected extra stream data")


def compare(binary, path, constant, out):
    path.mkdir()
    target, draft, jobs = build_pair(path, constant)
    variants = [(7, 0., []), (7, 0.4, ["--ssd-embed"]), (3, 0.4, ["--fuse"]),
                (1, 1., ["--ssd-embed", "--fuse"])]
    for window, cutoff, flags in variants:
        expected = [reference(target, draft, j, window, cutoff) for j in jobs]
        actual = list(native(binary, path, jobs, window, cutoff, flags))
        if constant:
            require(all(e["output_sha256"] == digest([3] * e["tokens"])
                        and e["draft_n_accepted"] == e["draft_n"] for e in expected),
                    "synthetic teacher mismatch")
        for job, teacher, row in zip(jobs, expected, actual, strict=True):
            values = {k: row[k] for k in teacher}
            result = dict(case=job["id"], window=window, p_min=cutoff, flags=flags,
                          reference=teacher, native=values, exact=teacher == values)
            print(json.dumps(result, sort_keys=True), file=out, flush=True)
    if constant:
        eos = dict(id="immediate-eos", input_ids=[7], eos=[3], max_tokens=4)
        [row] = list(native(binary, path, [eos], 7, 0.4, []))
        require(row["tokens"] == 1 and row["n_verifications"] == 0 and row["finish"] == "stop",
                "EOS leaked an extra token")


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("dest", type=Path)
    args = parser.parse_args()
    args.dest.mkdir(mode=0o700)
    evidence = args.dest / "dflash-fixture.jsonl"
    with evidence.open("x") as out:
        for constant in (False, True):
            compare(args.binary.resolve(), args.dest / ("fixed" if constant else "random"), constant, out)
    rows = list(map(json.loads, evidence.read_text().splitlines()))
    exact = sum(r["exact"] for r in rows)
    summary = dict(cases=len(rows), exact=exact, eos_checked=True,
                   tokens=sum(r["native"]["tokens"] for r in rows),
                   accepted=sum(r["native"]["draft_n_accepted"] for r in rows),
                   raw_proposals=sum(r["native"]["draft_n_raw"] for r in rows),
                   verified_proposals=sum(r["native"]["draft_n"] for r in rows),
                   fixture_sha256=hashlib.sha256(evidence.read_bytes()).hexdigest(),
                   binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest())
    (args.dest / "dflash-fixture.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))
    require(len(rows) == exact == 56, "check digest and counter differences in dflash-fixture.jsonl")


if __name__ == "__main__":
    main()
