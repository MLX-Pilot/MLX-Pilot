"""Offline Strata 0.2.32 lab for macOS. Run from the scratch weights directory.

Extract the verified Control and q4-lite Metal archives to strata-q/control
and strata-q/q4-lite first. No installer, downloads or desktop integration.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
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
ADMISSION_MARKER = "MLX Pilot Metal admission "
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


class Deferred(Exception):
    pass


def defer(reason, **evidence):
    raise Deferred(dict(action="defer", reason=reason, **evidence))


def window_deferral(record):
    fields = {"available_bytes", "working_set_bytes", "minimum_bytes", "limit_bytes", "arena_floor_bytes"}
    if (not isinstance(record, dict) or record.keys() != fields | {"action", "reason"}
            or record["action"] != "defer" or record["reason"] != "arena_floor"
            or any(type(record[k]) is not int or not 0 <= record[k] < 2**64 for k in fields)
            or record["minimum_bytes"] <= record["limit_bytes"]
            or record["arena_floor_bytes"] > record["minimum_bytes"]
            or record["limit_bytes"] > min(record["available_bytes"], record["working_set_bytes"])):
        raise ValueError("invalid Metal window deferral")
    return record


def unique_object(pairs):
    data = dict(pairs)
    if len(data) != len(pairs):
        raise ValueError("duplicate Metal planner field")
    return data


def normal_pressure():
    try:
        level = int(subprocess.check_output(
            ["/usr/sbin/sysctl", "-n", "kern.memorystatus_vm_pressure_level"],
            text=True, timeout=2))
    except (OSError, ValueError, subprocess.SubprocessError):
        defer("pressure_unavailable")
    if level != 1:
        defer("pressure_not_normal", pressure=level)
    return level


def matched_arm(args):
    # Only the paired GSQ comparison uses this admission check. The historical
    # engine auto, alternate quantizations and drafting experiments stay independent.
    return (args.variant == "gsq" and args.keep_free_gb == 10 and args.expert_cache in ("64", "guarded")
            and args.prefill == "1024" and args.ple_io in (None, "direct") and not args.mtp)


def matched_window_fits(available, limit):
    # KEEP10 must fit alongside the 2 GB transient margin, even with a stale helper.
    return (type(available) is int and type(limit) is int and available <= 24 << 30
            and (24 << 30) - 10_000_000_000 <= limit <= available - 2_000_000_000)


def check_matched_plan(plan, choice):
    # Bind both arms to the 24 GiB M4, Q3_K trunk, direct PLE and 4K window.
    # Reject old planner binaries without the upstream allocation floor.
    expected = dict(physical_bytes=24 << 30, largest_blob_bytes=1_785_856,
                    expert_bytes=12_635_340_800, dense_bytes=3_492_609_344,
                    arena_floor_bytes=3_010_461_696, arena_floor_slots=2304, arena_size_classes=4,
                    estimated_kv_bytes=41_943_040, context_tokens=4096, ple_reserve_bytes=500_000_000)
    if (any(type(plan.get(k)) is not int or plan[k] != n for k, n in expected.items())
            or not 8 <= plan["requested_slots"] <= 1500
            or type(plan.get("available_bytes")) is not int
            or not 0 < plan["available_bytes"] <= plan["physical_bytes"]
            or type(plan.get("window_limit_bytes")) is not int
            or not 0 < plan["window_limit_bytes"] <= plan["available_bytes"]
            or type(plan.get("estimated_arena_bytes")) is not int
            or plan["estimated_arena_bytes"] < plan["arena_floor_bytes"]):
        raise ValueError("unexpected paired Metal memory plan")
    required = plan["arena_keep_free_gb"]
    available = plan["available_bytes"]
    limit = plan["window_limit_bytes"]
    evidence = dict(available_bytes=available, window_limit_bytes=limit,
                    automatic_keep_free_gb=required, matched_keep_free_gb=10)
    # KEEP10 is a decimal GB reserve. Never weaken a stricter automatic
    # reserve to achieve matching conditions. Defer instead of switching arms.
    if (required is not None and required > 10) or not matched_window_fits(available, limit):
        defer("insufficient_matched_reserve", **evidence)
    slots = 64 if choice == "64" else plan["requested_slots"]
    evidence.update(pressure=normal_pressure(), requested_slots=slots,
                    initial_budget_bytes=slots * plan["largest_blob_bytes"],
                    arena_floor_bytes=plan["arena_floor_bytes"], estimated_kv_bytes=plan["estimated_kv_bytes"])
    return dict(action="load", reason="matched_reserve", **evidence)


def probe_cache(cfg, choice, *, paired):
    if paired:
        flags = cfg["args"]
        index = flags.index("--expert-cache") + 1
        if choice not in ("64", "guarded") or flags[index] != "auto":
            raise ValueError("unexpected initial paired profile")
        normal_pressure()
    # Use the same unmodified automatic profile for admission in both arms.
    # No fallback to the engine auto on a missing helper or unsupported host.
    try:
        result = subprocess.run([PLANNER], input=json.dumps(cfg), text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True, timeout=15)
    except subprocess.CalledProcessError as error:
        if error.returncode == 75:
            record = json.loads(error.stdout or "", object_pairs_hook=unique_object)
            raise Deferred(window_deferral(record)) from None
        # The 0.2.0 helper reported the window veto through anyhow on stderr.
        if paired and error.returncode == 1 and not error.stdout and re.fullmatch(
                r"(?:Error: Cannot size the Strata Metal expert cache\s+Caused by:\s+)?"
                r"Strata Metal load deferred: estimated minimum window \d+ bytes exceeds "
                r"\d+ bytes including the arena floor", (error.stderr or "").strip()):
            defer("arena_floor")
        raise
    plan = json.loads(result.stdout, object_pairs_hook=unique_object)
    cache_plan(plan)
    keep = plan.get("arena_keep_free_gb")
    if "action" in plan or (keep is not None and (type(keep) is not int or keep < 1)):
        raise ValueError("invalid Metal memory reserve")
    return plan, check_matched_plan(plan, choice) if paired else None


def configure_cache(cfg, choice, *, paired=False):
    flags = cfg["args"]
    index = flags.index("--expert-cache") + 1
    if choice != "guarded" and not paired:
        flags[index] = choice
        return
    try:
        plan, decision = probe_cache(cfg, choice, paired=paired)
    except Deferred as error:
        print(ADMISSION_MARKER + json.dumps(error.args[0]), flush=True)
        raise SystemExit(75) from None
    if decision:
        print(ADMISSION_MARKER + json.dumps(decision), flush=True)
    if choice == "64":
        # A keeps its manual cache, never emit B's cache marker for this arm.
        flags[index] = choice
        return
    flags[index] = str(plan["requested_slots"])
    keep = plan.get("arena_keep_free_gb")
    if keep is not None:
        cfg.setdefault("env", {})["STRATA_METAL_KEEP_FREE_GB"] = str(keep)
    print(CACHE_MARKER + json.dumps(plan), flush=True)


def launch_profile(q, build, dest, args):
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
    return cfg


def serve(q, build, dest, args):
    cfg = launch_profile(q, build, dest, args)
    configure_cache(cfg, args.expert_cache, paired=matched_arm(args))
    if args.keep_free_gb is not None:
        # Matched experiment only. Set the same minimum system reserve on both
        # arms after planning the startup cache. Metal still sizes the arena.
        cfg["env"] = dict(cfg["env"], STRATA_METAL_KEEP_FREE_GB=str(args.keep_free_gb))
        print("MLX Pilot benchmark Metal keep GB", args.keep_free_gb, flush=True)
    path = dest / ("config-mtp.json" if args.mtp else "config-plain.json")
    path.write_text(json.dumps(cfg, indent=2))
    os.chdir(CONTROL)
    os.execv(PY, [str(PY), "-m", "serve.server", "--engine", "strata", "--config", str(path),
                  "--host", "127.0.0.1", "--port", str(args.port), "--parallel", "1",
                  "--no-fit-max-tokens"])


def parser():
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
    return cli


def main():
    cli = parser()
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
