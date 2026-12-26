"""One isolated Qwen4 lab profile per process. Compatible with the Rust runner."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(SCRIPTS / "mlx-comparison"))
from omlx_text import prepare
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from q53 import residency

WATCH = SCRIPTS / "muse-rtx5070/runner/target/debug/watch-mac"

MODEL = "Qwen4-35B-A3B-3bit-text"
MLX_LM = ("heads", "grouped", "staged", "staged-heads")
OMLX = ("base", "low", "experts", "kv4", "kv8", "mtp", "dflash", "hc3", "hc3-high", "hc3-dflash")
MTP_PREFIXES = (
    "mtp.", "language_model.mtp.", "model.mtp.",
    "model.language_model.mtp.", "language_model.model.mtp.",
)


def inventory(weights):
    """Inspect the actual weight map, not just config.mtp_num_hidden_layers."""
    cfg = json.loads((weights / "config.json").read_text())
    if cfg["model_type"] != "qwen4_moe" or cfg["quantization"]["bits"] not in (3, 4):
        raise ValueError("expected Qwen4 3- or 4-bit text")
    idx = json.loads((weights / "model.safetensors.index.json").read_text())
    names = idx["weight_map"]
    text = cfg.get("text_config", cfg)
    return {
        "tensors": len(names),
        "mtp_tensors": sum(k.startswith(MTP_PREFIXES) for k in names),
        "ngram_tensors": sum(".ple.ple_embedding.ngram_embedding." in k for k in names),
        "layers": text.get("num_hidden_layers"),
        "experts": text.get("num_experts"),
        "top_k": text.get("num_experts_per_tok"),
        "bits": cfg["quantization"]["bits"],
        "group_size": cfg["quantization"]["group_size"],
    }


def validate(args, info):
    if getattr(args, "expected_bits", None) not in (None, info["bits"]):
        raise ValueError("checkpoint quantization differs from selected profile")
    if not (1 <= args.port <= 65535):
        raise ValueError("invalid port")
    if (args.draft is not None) != args.profile.endswith("dflash"):
        raise ValueError("use --draft only for DFlash2")
    if info["bits"] == 4 and args.profile in {"hc3", "hc3-high", "hc3-dflash", "mtp"}:
        raise ValueError("this extension is pinned to the 3-bit model")
    if args.profile == "mtp" and not info["mtp_tensors"]:
        raise ValueError("no embedded MTP tensors in this revision")
    if args.profile == "experts":
        if not 0 < args.resident < 1 or info["experts"] * args.resident < info["top_k"]:
            raise ValueError("select a fraction below 1 with enough slots for top-k")


def memory_plan(args, prior=None):
    """Plan before importing oMLX, creating a profile or opening any model payload."""
    if args.profile not in ("base", "low", "experts", "kv4", "kv8", "hc3", "hc3-high"):
        raise ValueError("adaptive loading only supports single-model Qwen4 oMLX profiles")
    if args.resident is not None and not 8 / 256 <= args.resident <= 1:
        raise ValueError("invalid resident fraction")
    slots = None if args.resident is None else round(256 * args.resident)
    kv = int(args.profile[-1]) if args.profile in ("kv4", "kv8") else None
    if kv and args.allow_kv8:
        raise ValueError("choose either a fixed KV profile or --allow-kv8")
    chunk = 256 if args.chunked_load else args.chunk_mib
    request = residency.inspect(args.weights, for_plan=True)
    if getattr(args, "expected_bits", None) not in (None, request["bits"]):
        raise ValueError("unexpected checkpoint quantization")
    if prior:
        # oMLX can wait for a first request after /health. Settings and the
        # slot count are already bound, so re-admit the exact initial choice.
        slots, kv = prior["resident_slots"], prior["kv_bits"]
        chunk = prior["chunk_bytes"] >> 20 if prior["manual_chunk"] else None
    request.update(resident_slots=slots, context=args.context, kv_bits=kv,
                   allow_kv8=args.allow_kv8 and not prior, chunk_bytes=chunk * 2**20 if chunk else None)
    result = subprocess.run([WATCH, "--plan"], input=json.dumps(request), text=True,
                            stdout=subprocess.PIPE, check=True, timeout=10)
    decision = json.loads(result.stdout)
    if decision["action"] == "load":
        allowed_kv = (kv,) if kv else (16, 8) if args.allow_kv8 and args.context > 4096 else (16,)
        numeric = ("estimated_peak_bytes", "budget_bytes", "resident_bytes", "context",
                   "largest_tensor_bytes", "chunk_bytes", "resident_slots", "kv_bits")
        if any(type(decision.get(k)) is not int or decision[k] <= 0 for k in numeric):
            raise ValueError("invalid Qwen4 memory quantities")
        resident = request["other_bytes"] + request["expert_bytes"] // 256 * decision["resident_slots"]
        if (decision["resident_bytes"] != resident
                or not resident < decision["estimated_peak_bytes"] <= decision["budget_bytes"]
                or decision["context"] != args.context
                or decision["largest_tensor_bytes"] != request["largest_tensor_bytes"]
                or decision["manual_chunk"] is not (chunk is not None)
                or decision["chunk_bytes"] not in (64 << 20, 128 << 20, 256 << 20)
                or not 8 <= decision["resident_slots"] <= 256
                or slots is not None and decision["resident_slots"] != slots
                or chunk and decision["chunk_bytes"] != request["chunk_bytes"]
                or decision["kv_bits"] not in allowed_kv):
            raise ValueError("incompatible memory plan")
    elif decision["action"] != "defer":
        raise ValueError("unknown memory decision")
    return decision


def refresh_plan(args, plan):
    """Always repeat admission before the first MLX submission, even on fast starts."""
    fresh = memory_plan(args, plan)
    fixed = ("resident_slots", "resident_bytes", "largest_tensor_bytes", "kv_bits", "context")
    if (fresh["action"] != "load" or any(fresh[k] != plan[k] for k in fixed)
            or plan["manual_chunk"] and fresh["chunk_bytes"] != plan["chunk_bytes"]
            or fresh["estimated_peak_bytes"] > plan["budget_bytes"]):
        raise RuntimeError("Qwen4 load no longer fits the original plan")
    # Never increase a block after admission. Keep the conservative peak
    # estimate even if a recovery would now permit larger transfers.
    return dict(fresh, manual_chunk=plan["manual_chunk"],
                chunk_bytes=min(plan["chunk_bytes"], fresh["chunk_bytes"]),
                budget_bytes=min(plan["budget_bytes"], fresh["budget_bytes"]))


def settings(base, args, plan=None):
    prepare(base, args.weights, args.draft)
    file = base / "model_settings.json"
    data = json.loads(file.read_text())
    entry = data["models"][MODEL.replace("3bit", str(inventory(args.weights)["bits"]) + "bit")]
    if plan:
        entry.update(max_context_window=plan["context"])
        if plan["resident_slots"] < 256:
            entry.update(moe_expert_offload_enabled=True,
                         moe_expert_offload_resident_fraction=plan["resident_slots"] / 256)
    elif args.profile == "experts":
        entry.update(moe_expert_offload_enabled=True,
                     moe_expert_offload_resident_fraction=args.resident)
    bits = plan["kv_bits"] if plan else int(args.profile[-1]) if args.profile in ("kv4", "kv8") else 16
    if bits in (4, 8):
        entry.update(turboquant_kv_enabled=True, turboquant_kv_scheme=f"affine{bits}",
                     turboquant_kv_bits=bits, turboquant_skip_last=True)
    if args.profile == "mtp":
        entry.update(mtp_enabled=True, mtp_fixed_depth=3)
    elif args.profile in ("low", "hc3-high"):
        entry.update(enable_thinking=True, chat_template_kwargs={"reasoning_effort": "low" if args.profile == "low" else "high"})
    file.write_text(json.dumps(data))
    return entry


def launch(base, args, plan=None):
    settings(base, args, plan)
    sys.argv = [
        "omlx", "serve", "--headless", "--host", "127.0.0.1", "--port", str(args.port),
        "--model-dir", str(base / "models"), "--base-path", str(base),
        "--no-hf-cache", "--no-cache", "--max-concurrent-requests", "1",
        "--memory-guard-gb", "18", "--sse-keepalive-mode", "off",
    ]
    if plan:
        import qwen_window
        qwen_window.verify_release()
    from omlx.cli import main
    if args.profile.startswith("hc3"):
        from hc3 import register
        register()
        if args.profile in ("hc3", "hc3-high"):
            from effort import register as audit_effort
            audit_effort("high" if args.profile == "hc3-high" else "off")
    elif args.profile == "mtp":
        from mtp import register
        register(args.weights)
    if args.chunked_load or plan:
        from staged import register
        if plan:
            model_id = MODEL.replace("3bit", str(inventory(args.weights)["bits"]) + "bit")
            cancelled = qwen_window.register(plan["context"], model_id, plan["kv_bits"])
            register(plan, refresh=lambda: refresh_plan(args, plan), cancelled=cancelled)
        else:
            register()
    main()


def run():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--weights", type=Path, required=True)
    cli.add_argument("--port", type=int, default=18487)
    cli.add_argument("--profile", choices=MLX_LM + OMLX, required=True)
    cli.add_argument("--draft", type=Path)
    cli.add_argument("--expected-bits", type=int, choices=(3, 4))
    cli.add_argument("--resident", type=float)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument("--inspect", action="store_true")
    mode.add_argument("--adaptive-memory", action="store_true")
    mode.add_argument("--plan-only", action="store_true", help="live probe, no model load")
    chunks = cli.add_mutually_exclusive_group()
    chunks.add_argument("--chunked-load", action="store_true", help="explicit 256 MiB batches")
    chunks.add_argument("--chunk-mib", type=int, choices=(64, 128, 256))
    cli.add_argument("--context", type=int, default=4096)
    cli.add_argument("--allow-kv8", action="store_true", help="allow affine8 for longer contexts")

    args = cli.parse_args()
    if args.profile == "experts" and args.resident is None:
        args.resident = 0.75
    if not (args.adaptive_memory or args.plan_only) and (
            args.chunk_mib or args.context != 4096 or args.allow_kv8):
        cli.error("memory options require --adaptive-memory or --plan-only")
    os.umask(0o077)
    args.weights = args.weights.resolve(strict=True)
    info = inventory(args.weights)
    print("Q4_METADATA", json.dumps(info), flush=True)
    validate(args, info)
    if args.inspect:
        return
    plan = None
    if args.adaptive_memory or args.plan_only:
        plan = memory_plan(args)
        print("Q4_MEMORY", json.dumps(plan), flush=True)
        if plan["action"] == "defer":
            raise SystemExit(75)
        if args.plan_only:
            return
    with tempfile.TemporaryDirectory(prefix="pilot-qwen4-") as tmp:
        base = Path(tmp)
        os.environ.update(
            HOME=tmp, HF_HOME=str(base / "huggingface"), HF_HUB_OFFLINE="1",
            TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false", PYTHONNOUSERSITE="1",
        )
        if args.profile in MLX_LM:
            from local import serve
            serve(args.weights, args.port, MODEL.replace("3bit", str(info["bits"]) + "bit"), grouped=args.profile in ("grouped", "staged"),
                  staged=args.profile.startswith("staged"))
        else:
            launch(base, args, plan)


if __name__ == "__main__":
    run()
