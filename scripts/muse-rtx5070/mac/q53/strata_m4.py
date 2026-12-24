"""Offline Strata 0.2.32 lab for macOS. Run from the scratch weights directory.

Extract the verified Control and q4-lite Metal archives to strata-q/control
and strata-q/q4-lite first. No installer, downloads or desktop integration.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from strata_log import CACHE_MARKER, cache_plan

LAB = Path.cwd()
ROOT = LAB / "strata-q"
CONTROL = ROOT / "control"
PY = CONTROL / "python/bin/python3.12"
EXE = ROOT / "q4-lite/strata"
PLANNER = Path(__file__).resolve().parents[2] / "runner/target/debug/strata-cache-plan"
BUILDS = {"gsq": "GSQ-RCO-Q3_K", "xxs": "GSQ-RCO-Q3_K_XXS"}
PLE = LAB / "ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf"
SIDECAR = ROOT / "Qwen4-35B-A3B-MTP.strata"
TRUNK_SHA = "d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538"


def environment():
    home = ROOT / "home"
    paths = {"HOME": home, "CFFIXED_USER_HOME": home, "TMPDIR": ROOT / "tmp",
             "XDG_CACHE_HOME": home / "cache", "XDG_CONFIG_HOME": home / "config",
             "XDG_DATA_HOME": home / "data", "XDG_STATE_HOME": home / "state"}
    for path in paths.values():
        path.mkdir(parents=True, exist_ok=True)
    return {**{k: str(v) for k, v in paths.items()}, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
            "LANG": "en_US.UTF-8", "PYTHONNOUSERSITE": "1", "PYTHONDONTWRITEBYTECODE": "1",
            "STRATA_KEEP_LEFTOVERS": "1", "STRATA_START_RETRIES": "0"}


def identity(path):
    s = path.stat()
    return [s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns]


def sha(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


def verify(path, size, expected):
    # Avoid a full sequential read of the 21.8 GB table before every measurement.
    stamp = ROOT / (path.name + ".checked")
    before = [expected, *identity(path)]
    if path.stat().st_size != size:
        raise ValueError("incomplete " + path.name)
    if not stamp.exists() or json.loads(stamp.read_text()) != before:
        if sha(path) != expected or before[1:] != identity(path):
            raise ValueError("changed or invalid " + path.name)
        stamp.write_text(json.dumps(before))
    print(path.name, "sha256", expected, flush=True)


def tool(name, *args):
    subprocess.run([PY, CONTROL / "tools" / name, *args], cwd=CONTROL, check=True)


def prepare(q, build, dest, shard):
    name = q.gguf_trunk_view(build)
    if not dest.exists():
        if shutil.disk_usage(ROOT).free < (q.GGUF_QUANTS[build]["extra_gb"] + 10) * 1e9:
            raise OSError("insufficient free disk space for " + build)
        with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
            stage = Path(tmp) / "model"
            stage.mkdir()
            trunk = stage / name
            tool("qwen4_split_gguf.py", "--gguf", shard, "--out", trunk, *q.gguf_split_args(build))
            digest = sha(trunk)
            print(name, trunk.stat().st_size, digest, flush=True)
            if build == BUILDS["gsq"] and digest != TRUNK_SHA:
                raise ValueError("prepared Q3_K trunk differs from Windows")
            tool("iq_pack.py", "--gguf", trunk, "--out", stage / "pack", "--compat-bf16")
            q.write_uniform_profile(stage / q.GGUF_PROFILE_FILE, backend="metal")
            (stage / "trunk.sha256").write_text(digest)
            stage.rename(dest)
    if SIDECAR.exists() and not (dest / "mtp").exists():
        verify(SIDECAR, *q.FILES[q.MTP_FILE])
        with tempfile.TemporaryDirectory(dir=ROOT) as tmp:
            stage = Path(tmp) / "mtp"
            (stage / "rt").mkdir(parents=True)
            tool("qwen4_mtp_strata_to_gguf.py", "--strata", SIDECAR, "--out", stage / q.METAL_MTP_GGUF)
            shutil.copyfile(CONTROL / "data/draft_vocab.bin", stage / "rt/draft_vocab.bin")
            (stage / q.METAL_MTP_SOURCE_FILE).write_text(str(SIDECAR.resolve()))
            stage.rename(dest / "mtp")


def cache_option(value):
    if value in ("auto", "guarded") or (value.isascii() and value.isdecimal() and int(value) < 2**31):
        return value
    raise argparse.ArgumentTypeError("expected auto, guarded or a nonnegative integer")


def configure_cache(cfg, choice):
    flags = cfg["args"]
    index = flags.index("--expert-cache") + 1
    if choice != "guarded":
        flags[index] = choice
        return
    # No fallback to the original auto on a missing helper, unsupported host or failed plan.
    result = subprocess.run([PLANNER], input=json.dumps(cfg), text=True,
                            stdout=subprocess.PIPE, check=True, timeout=15)
    plan = json.loads(result.stdout)
    flags[index] = str(cache_plan(plan)["requested_slots"])
    if (keep := plan.get("arena_keep_free_gb")) is not None:
        if type(keep) is not int or keep < 1:
            raise ValueError("invalid Metal memory reserve")
        cfg.setdefault("env", {})["STRATA_METAL_KEEP_FREE_GB"] = str(keep)
    print(CACHE_MARKER + json.dumps(plan), flush=True)


def serve(q, build, dest, args):
    mode = "mtp" if args.mtp else "plain"
    pack = dest / "pack"
    trunk = dest / q.gguf_trunk_view(build)
    profile = dest / q.GGUF_PROFILE_FILE
    for path in (profile, pack / "native_experts.txt", pack / "tokenizer/vocab.json", trunk):
        if not path.is_file():
            raise FileNotFoundError(f"run prepare first (missing {path.name})")
    flags = q.gguf_engine_args(trunk, PLE, pack=pack, profile=profile, ctx=4096,
                               backend="metal", unified=True)
    flags[flags.index("--prefill") + 1] = args.prefill
    flags += ["--conversation-cache-mib", "0"]
    if args.ple_io:
        flags += ["--ple-io", args.ple_io]
    cfg = {"exe": str(EXE), "cwd": str(CONTROL), "args": flags, "backend": "metal",
           "tokenizer": str(pack / "tokenizer"), "model_name": q.model_key(build), "arch": q.ARCH,
           "log": str(dest / f"engine-{mode}.log"), "lib_dirs": [], "port": args.port,
           "env": q.gguf_run_env(build), "drafting": "off", "mtp": args.mtp,
           "open_browser": False, "sampling": {"temperature": 0}, **q.effort_keys("off")}
    if args.mtp:
        verify(SIDECAR, *q.FILES[q.MTP_FILE])
        rt = dest / "mtp/rt"
        if q.mtp_files_missing(rt, metal=True) or not (rt / "draft_vocab.bin").is_file():
            raise ValueError("run prepare with the MTP sidecar present")
        # Control adds the backend-specific flags at launch (serve/qwen4_kind.py).
        cfg.update({q.MTP_CONFIG_KEY: str(rt), q.MTP_MODE_KEY: "on", q.MTP_SPEC_CONFIG_KEY: 3})
        # Metal drops --spec-min-p during launch. Control sends the threshold
        # through its documented per-request tuning channel instead.
        cfg["sampling"]["strata_tune"] = {"spec_min_p": 0.5}
    configure_cache(cfg, args.expert_cache)
    if args.keep_free_gb is not None:
        # Matched experiment only. Set the same minimum system reserve on both
        # arms after planning the startup cache. Metal still sizes the arena.
        cfg["env"] = dict(cfg["env"], STRATA_METAL_KEEP_FREE_GB=str(args.keep_free_gb))
        print("MLX Pilot benchmark Metal keep GB", args.keep_free_gb, flush=True)
    path = dest / f"config-{mode}.json"
    path.write_text(json.dumps(cfg, indent=2))
    os.chdir(CONTROL)
    os.execv(PY, [str(PY), "-m", "serve.server", "--engine", "strata", "--config", str(path),
                  "--host", "127.0.0.1", "--port", str(args.port), "--parallel", "1",
                  "--no-fit-max-tokens"])


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(dest="command", required=True)
    for command in ("prepare", "serve"):
        sub = commands.add_parser(command)
        sub.add_argument("variant", choices=BUILDS)
        if command == "serve":
            sub.add_argument("--port", type=int, required=True)
            sub.add_argument("--mtp", action="store_true")
            sub.add_argument("--ple-io", choices=("direct", "mmap"))
            sub.add_argument("--keep-free-gb", type=int, choices=range(1, 513), metavar="GB",
                             help="matched Metal reserve in decimal GB for both benchmark arms")
            sub.add_argument("--expert-cache", type=cache_option, default="auto", metavar="auto|guarded|N",
                             help="historical engine auto (default), MLX Pilot guard or an explicit budget")
            sub.add_argument("--prefill", choices=("auto", "1024"), default="1024")
    args = cli.parse_args()
    os.umask(0o077)
    if ROOT.is_symlink() or not PY.is_file() or not EXE.is_file():
        cli.error("expected isolated Strata components under ./strata-q")
    env = environment()
    if not PY.samefile(sys.executable) or os.environ.get("HOME") != env["HOME"]:
        os.execve(PY, [str(PY), str(Path(__file__).resolve()), *sys.argv[1:]], env)
    if (CONTROL / "COMMIT").read_text().strip() != "99c01cf004ee0a05b36e8a26722b5b5bb1c3888c":
        cli.error("unexpected Control version")
    verify(EXE, 5908448, "02677fb43f0a332140316610b1854226f928f8e7b36ecc2f1ef36848754b0838")
    sys.path.insert(0, str(CONTROL))
    from strata_control import qwen4_family as q
    build = BUILDS[args.variant]
    dest = ROOT / args.variant
    name, size, expected = q.GGUF_QUANTS[build]["shard1"]
    shard = LAB / name
    verify(shard, size, expected)
    if args.command == "serve" or PLE.is_file():
        verify(PLE, 21760487616, "537fac733dd303202d4d13e517fd27eb0726b4e6452a45ae6540fa5db067ba0e")
    if args.command == "prepare":
        prepare(q, build, dest, shard)
    else:
        serve(q, build, dest, args)


if __name__ == "__main__":
    main()
