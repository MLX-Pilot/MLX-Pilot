"""One isolated Qwen4 lab profile per process. Compatible with the Rust runner."""
import argparse
import json
import os
from pathlib import Path
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(SCRIPTS / "mlx-comparison"))
from omlx_text import prepare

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


def settings(base, args):
    prepare(base, args.weights, args.draft)
    file = base / "model_settings.json"
    data = json.loads(file.read_text())
    entry = data["models"][MODEL.replace("3bit", str(inventory(args.weights)["bits"]) + "bit")]
    if args.profile == "experts":
        entry.update(moe_expert_offload_enabled=True,
                     moe_expert_offload_resident_fraction=args.resident)
    elif args.profile in ("kv4", "kv8"):
        bits = int(args.profile[-1])
        entry.update(turboquant_kv_enabled=True, turboquant_kv_scheme=f"affine{bits}",
                     turboquant_kv_bits=bits, turboquant_skip_last=True)
    elif args.profile == "mtp":
        entry.update(mtp_enabled=True, mtp_fixed_depth=3)
    elif args.profile in ("low", "hc3-high"):
        entry.update(enable_thinking=True, chat_template_kwargs={"reasoning_effort": "low" if args.profile == "low" else "high"})
    file.write_text(json.dumps(data))
    return entry


def launch(base, args):
    settings(base, args)
    sys.argv = [
        "omlx", "serve", "--headless", "--host", "127.0.0.1", "--port", str(args.port),
        "--model-dir", str(base / "models"), "--base-path", str(base),
        "--no-hf-cache", "--no-cache", "--max-concurrent-requests", "1",
        "--memory-guard-gb", "18", "--sse-keepalive-mode", "off",
    ]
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
    if args.chunked_load:
        from staged import register
        register()
    main()


def run():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--weights", type=Path, required=True)
    cli.add_argument("--port", type=int, default=18487)
    cli.add_argument("--profile", choices=MLX_LM + OMLX, required=True)
    cli.add_argument("--draft", type=Path)
    cli.add_argument("--resident", type=float, default=0.75)
    cli.add_argument("--inspect", action="store_true")
    cli.add_argument("--chunked-load", action="store_true")

    args = cli.parse_args()
    os.umask(0o077)
    args.weights = args.weights.resolve(strict=True)
    info = inventory(args.weights)
    print("Q4_METADATA", json.dumps(info), flush=True)
    validate(args, info)
    if args.inspect:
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
            launch(base, args)


if __name__ == "__main__":
    run()
