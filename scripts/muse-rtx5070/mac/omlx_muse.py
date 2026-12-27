"""Start a temporary oMLX text engine with the unmodified low Muse template."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile


def prepare(root, source, draft, block):
    name = "Muse-Glimmer-1.5-30B"
    config = json.loads((source / "config.json").read_text())
    if config["model_type"] != "muse_glimmer" or config["quantization"]["bits"] not in {2, 3, 4}:
        raise ValueError("Expected an affine MLX Muse text tower")
    dest = root / "models" / name
    dest.mkdir(parents=True)
    for f in source.iterdir():
        if f.is_file() and f.suffix == ".safetensors":
            (dest / f.name).symlink_to(f.resolve(strict=True))
        elif f.is_file() and f.name in {"config.json", "tokenizer.json", "tokenizer_config.json",
                                       "model.safetensors.index.json", "chat_template.jinja",
                                       "generation_config.json", "processor_config.json"}:
            shutil.copyfile(f, dest / f.name)
    settings = dict(enable_thinking=True, model_type_override="llm", max_context_window=4096,
                    max_tokens=3072, temperature=0, repetition_penalty=1.0,
                    chat_template_kwargs=dict(reasoning_effort="low", current_date="2026-12-19"))
    if draft:
        cfg = json.loads((draft / "config.json").read_text())
        if cfg["dflash_config"]["target_layer_ids"] != [1, 13, 25, 37, 49]:
            raise ValueError("Expected the Muse 1.5 DFlash2 assistant")
        settings.update(dflash_enabled=True, dflash_draft_model=str(draft.resolve()),
                        dflash_block_size=block, dflash_draft_quant_enabled=True,
                        dflash_draft_quant_weight_bits=4, dflash_draft_quant_group_size=64)
    (root / "model_settings.json").write_text(json.dumps(dict(version=4, models={name: settings})))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--draft", type=Path)
    parser.add_argument("--block", type=int, choices=(4, 8, 16), default=8)
    args = parser.parse_args()
    os.umask(0o077)
    root = Path(tempfile.mkdtemp(prefix="omlx-muse-", dir=Path.cwd()))
    prepare(root, args.model, args.draft, args.block)
    os.environ.update(HOME=str(root), HF_HOME=str(root / "hf"), HF_HUB_OFFLINE="1",
                      TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false", PYTHONNOUSERSITE="1")
    server = str(Path(sys.executable).with_name("omlx"))
    # Local process only. The default eager load can fill the compressor
    # before any Metal consumer sees the weights on a 24 GiB system.
    from omlx.cli import main
    from omlx.utils import model_loading
    from mlx_residency import materialize
    load = model_loading.lm_load_compat

    def staged(path, **kwargs):
        if Path(path).name != "Muse-Glimmer-1.5-30B":
            return load(path, **kwargs)
        kwargs["lazy"] = True
        model, tokenizer = load(path, **kwargs)
        materialize(model)
        return model, tokenizer

    model_loading.lm_load_compat = staged
    sys.argv = [server, "serve", "--headless", "--host", "127.0.0.1", "--port", str(args.port),
                      "--model-dir", str(root / "models"), "--base-path", str(root),
                      "--no-hf-cache", "--no-cache", "--max-concurrent-requests", "1",
                      "--memory-guard-gb", "18", "--sse-keepalive-mode", "off"]
    sys.exit(main())
