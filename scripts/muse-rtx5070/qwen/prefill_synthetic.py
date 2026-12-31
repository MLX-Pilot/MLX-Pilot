"""Independent Qwen4 4K workload for the Windows Strata CUDA GEN interface."""
import argparse
import csv
import ctypes
import hashlib
from itertools import permutations
import json
import math
import os
from pathlib import Path
import re
import struct
from statistics import mean, median
import subprocess
import threading
import time

PROTOCOL = "strata-qwen4-synthetic-v5"
ORDER = ("short", "reference", "adaptive", "adaptive", "reference", "short")
ORDERS = tuple(p + p[::-1] for p in permutations(ORDER[:3]))
MODEL = Path("strata/data/models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K")
PACK = Path("strata/data/packs/qwen4-35b-a3b-gsq-rco-q3_k")
PLE = Path("models/qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-ngram-Q8_0.gguf")
TRUNK = MODEL / "trunk40-GSQ-RCO-Q3_K.gguf"
ENV = dict(STRATA_RAM_KEEP_GIB="6", STRATA_ARENA_RAM_WAIT_S="0",
           STRATA_PREFILL_CPU_SHARE_MAX="1024", STRATA_PREFILL_LAYER_MAJOR="0",
           STRATA_ADAPT_FETCH="2", STRATA_QWEN4_STRP_PROFILE="0", STRATA_PF_GEMM_W8A8="1")
FLAGS = "--expert-cache auto --kv int8 --max-context 4096 --prefill 4096 --vram-reserve-mib 1024 " \
        "--conversation-cache-mib 0 --conversation-cache-min-free-mib 7168 " \
        "--spec 4 --spec-min-p 0.65 --pcie-frac 0.55 --serve"
WORDS = {"Blue": 8432, "Box": 8003, "Green": 7592, "Return": 3301, "The": 561, "about": 883,
         "and": 321, "at": 506, "black": 3565, "blue": 6105, "box": 3618, "cheapest": 40659,
         "code": 1970, "day": 1834, "for": 364, "green": 5983, "has": 682, "least": 3140,
         "log": 1433, "north": 9897, "number": 1324, "on": 383, "only": 1132, "parts": 5306,
         "red": 2438, "row": 2713, "sent": 3106, "single": 3074, "station": 7803, "team": 2015,
         "the": 279, "this": 411, "to": 310, "with": 440, "words": 4105,
         "three": 2250, "digits": 17955, "$": 393, "is": 369, "larger": 7875, "or": 466}
# Qwen4's reasoning-off system turn, then "Output exactly one integer. Use digits only. No words, punctuation or Markdown."
QUALITY_SYSTEM = [248045, 8678, 198, 24342, 286, 4879, 369, 716, 310, 974, 13, 248046, 198,
                  248045, 8678, 198, 4935, 6681, 799, 7308, 13, 5272, 17955, 1132, 13, 2233,
                  4105, 11, 59429, 466, 70703, 13, 248046, 198]
INITIAL = {"Choose": 23298, "Add": 2143, "Red": 5844, "Double": 7144, "Which": 22365}
EXAMPLES = (("Double 13. Return only the number.", "26"),
            ("Which is larger, 147 or 368? Return only the number.", "368"))
QUALITY = {
    "purchase": ("Choose the cheapest single box with at least 12 parts. Box 101 has 14 for $30. "
                 "Box 202 has 12 for $20. Box 303 has 11 for $10. Return only the three digits.", "202"),
    "sum": ("Add 37 and 48. Return only the number.", "85"),
    "lookup": ("Red code 719. Blue code 852. Green code 416. Return only the blue code.", "852"),
}


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def tokens(text):
    # Deliberate token-level construction. Each space-prefixed word is a single Qwen4 token.
    return [WORDS[t[1:]] if t.startswith(" ") and len(t) > 1 else
            220 if t == " " else 198 if t == "\n" else ord(t) - 33
            for t in re.findall(r" [A-Za-z]+| \$|\n|.", text)]


def job(name, family, limit, size=None, variant=0):
    start = [248045, 846, 198]
    end = [248046, 198, 248045, 74455, 198, 248068, 248069]
    if family == "quality":
        ids = QUALITY_SYSTEM.copy()
        for prompt, example in (*EXAMPLES, (QUALITY[name][0], None)):
            first, rest = prompt.split(" ", 1)
            ids += start + [INITIAL[first]] + tokens(" " + rest) + end
            if example is not None:
                ids += tokens(example) + [248046, 198]
    else:
        body = tokens(f"Log {variant}.\n")
        goal = tokens("\nWrite 500 words about this log.") + end
        i = 0
        while len(start) + len(body) + len(goal) < size:
            number = (7919 * (i + 1) + variant * 101) % 10000
            color = ("red", "blue", "green", "black")[(number + i // 5) % 4]
            if family == "records":
                line = f" row {i:03} | {color} | {number:04}\n"
            else:
                line = f" The {color} team sent {number:04} parts to the north station on day {i}.\n"
            body.extend(tokens(line))
            i += 1
        ids = start + body[:size - len(start) - len(goal)] + goal
    if not ids or len(ids) + limit > 4096:
        raise ValueError("Invalid context budget")
    return dict(id=name, family=family, limit=limit, input=len(ids), input_digest=digest(ids), ids=ids)


def workload():
    warm = [job("initial", "short", 48, 41)]
    for i in range(3):
        warm += [job(f"warm-{i}-{family}", family, 128, size, i + 1)
                 for family, size in (("short", 58), ("prose", 2774), ("records", 3760))]
    warm += [job(f"tail-{i}", "short", 128, 96, 10 + i) for i in range(3)]
    measured = []
    for block in (1, 2):
        for i in ((0, 1, 2) if block == 1 else (1, 2, 0)):
            for family, size in (("short", 58), ("prose", (2774, 2774, 2868)[i]), ("records", 3760)):
                measured.append(dict(job(f"b{block}-{family}-{i}", family, 128, size, 20 + i), block=block))
    return warm, measured, [job(name, "quality", 32) for name in QUALITY]


def stable(rows):
    if len(rows) not in (7, 10):
        return False
    for family, a, b in zip(("prose", "records"), rows[-5:-3], rows[-2:], strict=True):
        lo, hi = sorted((a["prefill"], b["prefill"]))
        if not (a["family"] == b["family"] == family and math.isfinite(hi)
                and 0 < lo <= hi <= lo * 1.05):
            return False
    return True


def done(fields, case, output):
    if len(fields) < 16 or fields[0] != "DONE" or any(not re.fullmatch(r"\w+=\d+", f) for f in fields[16:]):
        raise ValueError("Incomplete native counters")
    n, count = map(int, fields[1:3])
    pp, tg = map(float, fields[3:5])
    finish = fields[5]
    accepted, offered, cache, hits, lookups, ram, files = map(int, fields[6:13])
    read, offloaded = map(int, fields[14:16])
    if (count != case["input"] or read != count or cache or files or float(fields[13]) != 0
            or not (0 <= accepted <= offered and 0 <= hits <= lookups and min(ram, offloaded) >= 0)
            or not (0 < pp < math.inf and 0 < tg < math.inf)):
        raise ValueError("Invalid timings, reuse, file I/O or inconsistent counters")
    quality = case["family"] == "quality"
    # DONE counts the Qwen4 stop token even when it is absent from the T stream.
    if finish == "stop" and output and output[-1] in (248044, 248046):
        output = output[:-1]
    if (not output or any(t in (248044, 248046) for t in output)
            or n != len(output) + (finish == "stop") or n > case["limit"]
            or not (finish == "length" and n == case["limit"] or quality and finish == "stop")):
        raise ValueError("Incomplete or abnormal generation")
    row = {k: v for k, v in case.items() if k != "ids"}
    row.update(n=n, finish=finish, output_digest=digest(output), pp_ms=pp, tg_ms=tg,
               prefill=1000 * (count - cache) / pp, decode=1000 * n / tg,
               accepted=accepted, offered=offered, reused=cache, hits=hits, lookups=lookups,
               ram_blobs=ram, file_blobs=files, offloaded=offloaded, raw=" ".join(fields))
    if quality:
        whitespace = {198, 220, 256, 257, 262, 271, 695, 987, 1358, 2228, 4558, 5690, 13488, 14305, 18050, 25952, 30858}
        answer = "".join(chr(t + 33) if 15 <= t <= 24 else " " if t in whitespace else "?"
                         for t in output).strip()
        row["passed"] = finish == "stop" and answer == QUALITY[case["id"]][1]
        row["answer_ids"] = output
    return row


def receive(proc):
    fields = proc.stdout.readline(65536).split()
    if not fields or fields[0] == "ERR":
        raise ValueError("Engine error or unexpected EOF")
    return fields


def request(proc, case):
    line = f"GEN {case['limit']} temperature=0 top_k=20 top_p=0.95 seed=42 " + ",".join(map(str, case["ids"]))
    output = []
    start = time.perf_counter()
    print(line, file=proc.stdin, flush=True)
    while True:
        fields = receive(proc)
        elapsed = 1000 * (time.perf_counter() - start)
        if fields[0] == "PP" or fields in (["RESUME", "0"], ["REUSED", "0"]):
            continue
        if fields[0] == "T" and len(fields) == 2:
            if not output:
                ttft = elapsed
            if not 0 <= int(fields[1]) < 248320 or len(output) >= case["limit"]:
                raise ValueError("Invalid token stream")
            output.append(int(fields[1]))
        elif fields[0] == "DONE":
            row = done(fields, case, output)
            return dict(row, ttft_ms=ttft, total_ms=elapsed)
        else:
            raise ValueError("Unexpected engine response")


def summary(rows):
    return dict(n=len(rows), first=rows[0]["id"], min_prefill=min(r["prefill"] for r in rows),
                median={k: median(r[k] for r in rows) for k in
                        ("prefill", "decode", "pp_ms", "tg_ms", "ttft_ms", "total_ms")})


def session(policy, plan, send, stream):
    warm, measured, checks = plan
    rows = []

    def run(case, phase):
        row = dict(send(case), phase=phase)
        print(json.dumps(row, allow_nan=False), file=stream, flush=True)
        rows.append(row)

    stop = "cap" if policy == "adaptive" else "fixed"
    for case in warm:
        run(case, "warmup")
        if policy == "short":
            break
        if policy == "adaptive" and stable(rows):
            stop = "stable"
            break
    count = len(rows)
    for case in measured:
        run(case, "measurement")
    for case in checks:
        run(case, "quality")
    longs = [r for r in rows if r["family"] in ("prose", "records")]
    timed = [r for r in longs if r["phase"] == "measurement"]
    return dict(warmup=count, stop=stop, warmup_ms=sum(r["total_ms"] for r in rows[:count]),
                first_long_in_process=longs[0], first_measured=timed[0],
                blocks=[summary(timed[:6]), summary(timed[6:])], **summary(timed),
                quality={r["id"]: r["passed"] for r in rows if r["phase"] == "quality"}), rows


def sample():
    if os.name != "nt":
        raise ValueError("Physical mode requires Windows x64")
    # MEMORYSTATUSEX includes available physical memory and remaining commit.
    mem = (ctypes.c_uint64 * 8)()
    mem[0] = ctypes.sizeof(mem)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(mem)):
        raise ctypes.WinError()
    fields = "name,uuid,driver_version,memory.free,memory.used,temperature.gpu,power.draw,pcie.link.width.current"
    output = subprocess.check_output(["nvidia-smi", "--query-gpu=" + fields, "--format=csv,noheader,nounits"],
                                     timeout=4, text=True, creationflags=subprocess.CREATE_NO_WINDOW)
    line, = csv.reader(output.splitlines(), skipinitialspace=True)
    name, uuid, driver, free, used, temp, power, width = line
    if name != "NVIDIA GeForce RTX 5070" or not uuid.startswith("GPU-") or not re.fullmatch(r"[\d.]+", driver):
        raise ValueError("Expected exactly one RTX 5070 with driver information")
    values = dict(ram_mib=mem[2] >> 20, commit_mib=mem[4] >> 20, vram_mib=int(free),
                  used_vram_mib=int(used), temp_c=float(temp), power_w=float(power), pcie_width=int(width))
    if any(not math.isfinite(x) or x < 0 for x in values.values()) or not 0 < values["temp_c"] <= 150:
        raise ValueError("Invalid system telemetry")
    return dict(timestamp=time.time(), gpu=name, device=digest(uuid), driver=driver, **values)


def guard(data, device, startup):
    if (data["device"], data["driver"]) != device:
        raise ValueError("GPU or driver changed")
    if (data["ram_mib"] < (21600 if startup else 3072)
            or data["commit_mib"] < (27000 if startup else 3072)
            or data["temp_c"] >= (75 if startup else 85)
            or startup and data["vram_mib"] < 10500):
        raise ValueError("Unsafe memory or temperature: " + json.dumps(data))
    if startup:
        processes = subprocess.check_output([
            "powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
            "(Get-Process -ErrorAction Stop).ProcessName"], timeout=8, creationflags=subprocess.CREATE_NO_WINDOW)
        busy = {"cargo.exe", "rustc.exe", "cl.exe", "nvcc.exe", "ninja.exe", "msbuild.exe", "cmake.exe",
                "strata.exe", "llama-server.exe", "ollama_llama_server.exe", "llama-cli.exe"}
        names = {name.lower() + ".exe" for name in processes.decode(errors="replace").splitlines() if name}
        if not names or names & busy:
            raise ValueError(f"Cannot obtain exclusive access: {sorted(names & busy)}")


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inventory(engine, weights):
    if weights.resolve() != weights or (weights / "engines").exists() or (weights / "profiles").exists():
        raise ValueError("Use an isolated, unlinked weights directory")
    live = os.getenv("MLX_PILOT_DATA_DIR")
    if live and weights.is_relative_to(Path(live).resolve()):
        raise ValueError("Do not use live application data")
    pins = json.loads(Path(__file__).with_name("prefill_assets.json").read_text())
    if len(pins) != 16 or not {"strata.exe", PLE.as_posix(), TRUNK.as_posix()} <= pins.keys():
        raise ValueError("Invalid asset manifest")
    assets = {}
    for name in pins:
        path = engine if name == "strata.exe" else weights / name
        if name != "strata.exe" and not path.resolve().is_relative_to(weights):
            raise ValueError("Asset outside weights directory")
        if not path.is_file() or path.resolve() != path or path.stat().st_nlink != 1:
            raise ValueError(f"Missing asset or linked file: {name}")
        assets[path] = (path.stat().st_size, path.stat().st_mtime_ns)
    for path, (name, expected) in zip(assets, pins.items(), strict=True):
        if sha(path) != expected:
            raise ValueError(f"SHA-256 mismatch: {name}")
    return assets, pins


def identity(log):
    required = ("GPU 0: NVIDIA GeForce RTX 5070, compute capability 12.0", "session is up (engine 0.1.89)",
                "expert arena: cudaHostRegister PORTABLE ok", "loaded 11.77 GiB at ",
                "strata mtp: draft layer loaded", "pcie_frac=0.55,", "STRATA_ADAPT_FETCH=2:",
                "chunks of 1024 tokens or more run 40 of 40 layers on the fused kernels")
    if any(log.count(marker) != 1 for marker in required) or log.count("strata generate: loaded ") > 1:
        raise ValueError("Missing or ambiguous profile C identity or full RAM residency")
    slots, = re.findall(r"expert cache (\d+) slots,", log)
    borrowed, = re.findall(r"prompt path borrows (\d+) CUDA0 cache slots", log)
    if not 0 < int(borrowed) <= int(slots) <= 10240:
        raise ValueError("Invalid expert cache allocation")
    return dict(slots=int(slots), borrowed=int(borrowed), resident_gib=11.77)


def validate_log(log, rows):
    if "W8A8 INT8 Tensor Core path active" not in log or "prompt experts on the fused int8 kernels" not in log:
        raise ValueError("Missing W8A8 or fused INT8 activation")
    prompts = re.findall(r"^strata serve: prompt (\d+) tokens = 0 reused \+ (\d+) read in .*?, "
                         r"(\d+) generated in .*?, drafts accepted (\d+) of (\d+),", log, re.M)
    if log.count("strata serve: prompt ") != len(rows):
        raise ValueError("Incomplete engine log")
    for match, row in zip(prompts, rows, strict=True):
        if tuple(map(int, match)) != (row["input"], row["input"], row["n"], row["accepted"], row["offered"]):
            raise ValueError("GEN and stderr disagree")
    other = re.findall(r"(\d+) of (\d+) (?:chained )?drafts accepted", log)
    offered = sum(r["offered"] for r in rows) - sum(int(b) for _, b in other)
    accepted = sum(r["accepted"] for r in rows) - sum(int(a) for a, _ in other)
    if not 0 <= accepted <= offered or not offered:
        raise ValueError("Missing MTP activity")
    if any(int(n) or float(mb) for n, mb in re.findall(r"files (\d+) blobs ([\d.]+) MB read", log)):
        raise ValueError("Expert file reads")
    return dict(mtp_offered=offered, mtp_accepted=accepted, offloaded=sum(r["offloaded"] for r in rows))


def execute(folder, command, env, policy, plan, device):
    log = folder / "engine.log"
    before = sample()
    guard(before, device, True)
    samples = [before]
    stopped = threading.Event()
    errors = []
    start = time.monotonic()
    deadline = start + 180

    def check_deadline():
        if time.monotonic() >= deadline:
            raise ValueError("Engine deadline exceeded")

    def watch():
        try:
            with (folder / "telemetry.jsonl").open("x") as stream:
                print(json.dumps(before), file=stream, flush=True)
                while not stopped.is_set():
                    data = sample()
                    samples.append(data)
                    print(json.dumps(data), file=stream, flush=True)
                    guard(data, device, False)
                    check_deadline()
                    stopped.wait(0.5)
        except Exception as error:
            errors.append(error)
            proc.kill()

    def send(case):
        nonlocal deadline
        deadline = time.monotonic() + 90
        row = request(proc, case)
        check_deadline()
        return row

    with log.open("xb") as stderr, (folder / "results.jsonl").open("x") as stream:
        proc = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr,
                                text=True, encoding="ascii", env=env, cwd=folder,
                                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        monitor = threading.Thread(target=watch)
        try:
            monitor.start()
            line = receive(proc)
            while line[0] == "INFO":
                line = receive(proc)
            if line[:2] != ["READY", "4096"]:
                raise ValueError("Expected READY 4096")
            check_deadline()
            load_s = time.monotonic() - start
            actual = identity(log.read_text(encoding="utf-8", errors="replace"))
            report, rows = session(policy, plan, send, stream)
            print("QUIT", file=proc.stdin, flush=True)
            if proc.wait(timeout=30):
                raise ValueError("Engine failed at shutdown")
        finally:
            stopped.set()
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=10)
            proc.stdin.close()
            proc.stdout.close()
            if monitor.ident is not None:
                monitor.join()
            if errors:
                raise errors[0]
    transcript = log.read_text(encoding="utf-8", errors="replace")
    if len(samples) < 2 or actual != identity(transcript):
        raise ValueError("No runtime telemetry or profile changed")
    return dict(report, before=before, actual=actual, load_s=load_s, counters=validate_log(transcript, rows),
                peak_c=max(s["temp_c"] for s in samples), peak_w=max(s["power_w"] for s in samples),
                min_free_mib={k: min(s[k] for s in samples) for k in ("ram_mib", "commit_mib", "vram_mib")}), rows


def uniform_ranking():
    pairs = [expert << 16 | layer for expert in range(256) for layer in range(40)]
    ranks = [expert * 40 + layer for layer in range(40) for expert in range(256)]
    return struct.pack("<4s5I20480I", b"STRP", 1, 40, 256, 10240, 10240, *pairs, *ranks)


def save(path, data):
    path.write_text(json.dumps(data, indent=2, allow_nan=False) + "\n", encoding="utf-8")


def campaign(root, engine, weights, assets, manifest, plan, device, order=ORDER):
    root.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("STRATA_", "CUDA_", "NVIDIA_"))}
    env.update(ENV)
    ranking = uniform_ranking()
    metadata = dict(protocol=PROTOCOL, source_sha256=sha(Path(__file__)), order=order, plan_digest=digest(plan),
                    ranking_sha256=hashlib.sha256(ranking).hexdigest(), assets=manifest, flags=FLAGS, env=ENV)
    save(root / "plan.json", dict(metadata, requests=plan))
    runs = {}
    groups = {p: [] for p in ORDER}
    for i, policy in enumerate(order, 1):
        for path, expected in assets.items():
            stat = path.stat()
            if (stat.st_size, stat.st_mtime_ns) != expected or path.resolve() != path or stat.st_nlink != 1:
                raise ValueError("Asset changed since verification")
        folder = root / f"{i}-{policy}"
        folder.mkdir()
        profile = folder / "uniform.bin"
        profile.write_bytes(ranking)
        command = [engine, "--pack", weights / PACK, "--native", weights / TRUNK, "--native-dense-gguf",
                   weights / TRUNK, "--ple-gguf", weights / PLE, "--expert-profile", profile,
                   "--mtp", weights / MODEL / "mtp-rt-blk40", *FLAGS.split()]
        report, rows = execute(folder, command, env, policy, plan, device)
        if profile.read_bytes() != ranking:
            raise ValueError("Engine modified the uniform ranking")
        runs[folder.name] = dict(report, policy=policy)
        groups[policy].extend(r for r in rows if r["phase"] == "measurement" and r["family"] != "short")
    base = summary(groups["reference"])["median"]["prefill"]
    results = {}
    for policy, rows in groups.items():
        if len(rows) != 24:
            raise ValueError("Incomplete policy")
        stats = summary(rows)
        results[policy] = dict(stats, prefill_vs_reference_pct=100 * (stats["median"]["prefill"] / base - 1),
                               mean_warmup_ms=mean(r["warmup_ms"] for r in runs.values() if r["policy"] == policy))
    passed = all(r["quality"] == dict.fromkeys(QUALITY, True) for r in runs.values())
    evidence = "measured-direct-cuda" if manifest else "simulation"
    save(root / "summary.json", dict(metadata, evidence=evidence, quality_passed=passed,
                                     runs=runs, groups=results))
    if not passed:
        raise ValueError("Quality gate failed. Timings are diagnostic only")
    print(json.dumps(dict(evidence=evidence, groups=results), indent=2), flush=True)
    return results


def replicate(root, engine, weights, assets, manifest, plan, device):
    root.mkdir()
    save(root / "design.json", dict(orders=ORDERS, prefill_margin_pct=5, plan_digest=digest(plan)))
    groups = []
    for i, order in enumerate(ORDERS, 1):
        print(f"Campaign {i}/{len(ORDERS)}: {' '.join(order)}", flush=True)
        groups.append(campaign(root / f"campaign-{i}", engine, weights, assets, manifest, plan, device, order))
    deltas = {policy: [g[policy]["prefill_vs_reference_pct"] for g in groups]
              for policy in ("short", "adaptive")}
    consistent = all(abs(x) <= 5 for values in deltas.values() for x in values)
    save(root / "replication.json", dict(protocol=PROTOCOL, evidence="measured-direct-cuda" if manifest else "simulation",
                                         groups=groups, prefill_vs_reference_pct=deltas, consistent=consistent))
    if not consistent:
        raise ValueError("At least one campaign exceeded the 5% prefill margin")


def check_output(root, weights, engine):
    if root.is_relative_to(weights) or root.is_relative_to(engine.parent):
        raise ValueError("Keep results separate from model and engine files")
    for parent in root.parents:
        if (parent / ".git").exists():
            if subprocess.run(["git", "check-ignore", "-q", "--", root.relative_to(parent).as_posix() + "/"],
                              cwd=parent, timeout=5).returncode:
                raise ValueError("Use a private directory outside Git or an ignored directory")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--plan", action="store_true", help="Print deterministic CPU plan without hardware or assets")
    mode.add_argument("--probe", action="store_true", help="Check admission without starting the engine")
    mode.add_argument("--check", action="store_true", help="Verify the engine and isolated weights on CPU")
    mode.add_argument("--output", type=Path, help="Launch six new processes in a fresh private directory")
    mode.add_argument("--replicate", type=Path, help="Run six balanced campaigns in a fresh private directory")
    parser.add_argument("--engine", type=Path, help="Official CUDA 0.1.89 strata.exe")
    parser.add_argument("--weights", type=Path, help="Separate prepared copy containing models/ and strata/")
    args = parser.parse_args()
    try:
        plan = workload()
        if args.plan:
            print(json.dumps(dict(protocol=PROTOCOL, evidence="plan-only", order=ORDER, plan_digest=digest(plan),
                                  requests=[[{k: v for k, v in j.items() if k != "ids"} for j in part]
                                            for part in plan]), indent=2))
            return
        output = args.output or args.replicate
        if args.probe or output:
            data = sample()
            print(json.dumps(data), flush=True)
            device = (data["device"], data["driver"])
            guard(data, device, True)
            if args.probe:
                return
        if not args.engine or not args.weights:
            parser.error("Supply --engine and --weights")
        engine, weights = args.engine.absolute(), args.weights.absolute()
        if output:
            root = output.resolve()
            check_output(root, weights, engine)
        assets, manifest = inventory(engine, weights)
        if args.check:
            print(f"Verified {len(assets)} files. No inference was run.")
            return
        run = replicate if args.replicate else campaign
        run(root, engine, weights, assets, manifest, plan, device)
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
