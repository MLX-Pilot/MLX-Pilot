"""Launch the lab's isolated oMLX text profiles for Qwen4 and Muse Glimmer 1.5."""
import argparse
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path


def prepare(base, source, draft, muse_template=None):
    config = json.loads((source / "config.json").read_text())
    if muse_template:
        if draft or config["model_type"] != "muse_glimmer" or config["quantization"]["bits"] != 4:
            raise ValueError("Expected Muse Glimmer 4-bit MLX weights without a drafter")
        name = "Muse-Glimmer-1.5-30B"
    else:
        if config["model_type"] != "qwen4_moe" or config["quantization"]["bits"] not in (3, 4):
            raise ValueError("Expected Qwen4 MoE 3- or 4-bit MLX weights")
        name = f"Qwen4-35B-A3B-{config['quantization']['bits']}bit-text"
    model = base / "models" / name
    model.mkdir(parents=True)
    for f in source.iterdir():
        if f.suffix == ".safetensors":
            (model / f.name).symlink_to(f.resolve(strict=True))
        elif f.is_file() and f.suffix in (".json", ".jinja", ".txt", ".model", ".tiktoken"):
            shutil.copyfile(f, model / f.name)
    settings = dict(
        enable_thinking=False, max_context_window=4096, max_tokens=3072, temperature=0,
        repetition_penalty=1.0,
    )
    if muse_template:
        template = muse_template.read_text()
        if "<|start|>assistant to=user<|message|>" not in template:
            raise ValueError("Expected the direct Muse template")
        (model / "chat_template.jinja").write_text(template)
        settings.update(model_type_override="llm", chat_template_kwargs={
            "reasoning_effort": "low", "current_date": "2026-12-19",
        })
    else:
        settings.update(qwen4_ple_ssd_offload=True, chat_template_kwargs={"reasoning_effort": "off"})
    if draft:
        if not (draft / "config.json").is_file() or not any(draft.glob("*.safetensors")):
            raise ValueError("Missing local DFlash2 weights")
        settings.update(dflash_enabled=True, dflash_draft_model=str(draft.resolve()),
                        dflash_draft_quant_enabled=True, dflash_draft_quant_weight_bits=4)
    (base / "model_settings.json").write_text(json.dumps({"version": 4, "models": {name: settings}}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("weights", type=Path)
    parser.add_argument("--draft", type=Path)
    parser.add_argument("--muse-template", type=Path)
    parser.add_argument("--port", type=int, default=18487)
    args = parser.parse_args()
    os.umask(0o077)
    base = Path(tempfile.mkdtemp(prefix="omlx-text-"))
    print("Private state", base, flush=True)
    prepare(base, args.weights, args.draft, args.muse_template)
    os.environ.update(HOME=str(base), HF_HOME=str(base / "huggingface"), HF_HUB_OFFLINE="1",
                      TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false", PYTHONNOUSERSITE="1")
    server = str(Path(sys.executable).with_name("omlx"))
    os.execv(server, [server, "serve", "--headless", "--host", "127.0.0.1", "--port", str(args.port),
                      "--model-dir", str(base / "models"), "--base-path", str(base),
                      "--no-hf-cache", "--no-cache", "--max-concurrent-requests", "1",
                      "--memory-guard-gb", "18", "--sse-keepalive-mode", "off"])
