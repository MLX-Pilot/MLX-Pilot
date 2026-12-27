"""Extract the pinned protocol or check one checkpoint at a time. No model imports."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from report import PREVIOUS, digest, write
from qwen_shapes import inspect
from replay import WEIGHTS

OUT = PREVIOUS / "2026-12-20-qwen4"
MANIFEST = json.loads((OUT / "manifest.json").read_text())
MODELS = MANIFEST["models"]
BY_NAME = {"ista": "ISTA-DASLab/", "mlx3": "mlx-community/Qwen4-35B-A3B-3bit-text",
           "mlx4": "mlx-community/Qwen4-35B-A3B-4bit-text", "q2": "ggml-org/", "draft": "incoai/"}


def protocol(path):
    if digest(path) != MANIFEST["protocol_sha256"]:
        raise ValueError("unexpected plan")
    blocks = re.findall(r"^```json\n(.*?)^```", path.read_text(), re.S | re.M)
    for name, raw in zip(["prompts", "gabarito"], blocks, strict=True):
        dest = OUT / (name + ".json")
        if raw.encode() != (HERE / dest.name).read_bytes():
            raise ValueError("Rust input differs from GitHub")
        dest.write_bytes(raw.encode())
    cases, key = map(json.loads, blocks)
    ids = [(c["category"], c["key"]) for c in cases]
    if (len(ids) != len(set(ids)) or len(ids) != 53 or len(key) != 36 or
            ids[14:50] != [(s["category"], s["key"]) for s in key]):
        raise ValueError("unmatched key")
    print("53 requests, 36 scored")


def verify(path, description):
    if not path.is_file() or path.stat().st_size != description["bytes"]:
        raise ValueError("missing or incomplete " + path.name)
    if "sha256" in description:
        good = digest(path) == description["sha256"]
    else:
        data = path.read_bytes()
        tag = f"blob {len(data)}".encode() + bytes([0])
        good = hashlib.sha1(tag + data).hexdigest() == description["git_blob"]
    if not good:
        raise ValueError("wrong digest " + path.name)


def weights(group, download=False):
    repo, = [r for r in MODELS if r.startswith(BY_NAME[group])]
    model = MODELS[repo]
    paths = []
    for name, info in model["files"].items():
        path = Path(model["folder"]) / name
        if download and not path.exists():
            if shutil.disk_usage(".").free < info["bytes"] + 12 * 2**30:
                raise OSError("low disk space")
            path.parent.mkdir(parents=True, exist_ok=True)
            url = f"https://huggingface.co/{repo}/resolve/{model['revision']}/{name}"
            tmp = path.with_suffix(path.suffix + ".part")
            with tmp.open("xb") as f:
                subprocess.run(["curl", "-fsSL", "--retry", "4", url], stdout=f, check=True)
            verify(tmp, info)
            tmp.rename(path)
        else:
            verify(path, info)
        paths.append(path)
        print(path.name, "OK", flush=True)
    if group == "ista":
        table, = [p for p in paths if p.parent.name == "ngram"]
        tables = {}
        for label in ("gsq", "xxs"):
            first = Path(WEIGHTS[label])
            second = first.with_name(first.name.replace("00001-", "00002-"))
            if not second.exists():
                second.symlink_to(table)
            if not second.samefile(table):
                raise ValueError("wrong PLE")
            tables[label] = inspect([first, table])[0]
        write(OUT / "ista-layouts.json", tables)
    if group == "q2":
        write(OUT / "q2-layout.json", inspect([p for p in paths if not p.name.startswith("mtp-")])[0])


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--protocol", type=Path)
    cli.add_argument("--download", action="store_true")
    cli.add_argument("groups", nargs="*")
    args = cli.parse_args()
    os.umask(0o077)
    with open(".replay.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if args.protocol:
            protocol(args.protocol)
        for group in args.groups:
            if group not in BY_NAME:
                cli.error("unknown model group")
            weights(group, args.download)
