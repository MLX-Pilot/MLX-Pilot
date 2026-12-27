"""Serial orchestration only. Rust clients time, score and sample the private lab.

Run in an isolated directory outside Git, with the files from the report.
Example: caffeinate -i python3 /path/to/mac/replay.py iq:trace iq:probe iq:main:a
"""
import argparse
from contextlib import ExitStack
import hashlib
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess as sp
import sys
import tempfile
import time
from datetime import datetime

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = HERE.parent / "runner/target/debug"
LAB = Path.cwd()
MUSE = "Muse-Glimmer-1.5-30B-"
QWEN = "Qwen4-35B-A3B-"
WEIGHTS = {
    "iq": MUSE + "UD-IQ2_XXS.gguf",
    "student": "moe/trial/pair-stable.gguf",
    "q3": MUSE + "UD-Q3_K_XL.gguf",
    "q4": MUSE + "UD-Q4_K_XL.gguf",
    "meta": MUSE + "INT4-Q4_K.gguf",
    "gsq": QWEN + "GSQ-RCO-Q3_K-00001-of-00002.gguf",
    "xxs": QWEN + "GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf",
    "qwen": QWEN + "Q2_K-00001-of-00003.gguf",
}
MODELS = {"mt": "mtp-" + QWEN + "Q4_0.gguf",
          "meta": "dflash-" + MUSE + "INT4-Q4_K.gguf",
          "ud": "dflash-" + MUSE + "Q4_K_M.gguf"}
RUNTIMES = {"14": "ll14", "19": "ll19", "patch": "moe/build/bin", "rows": "probes/rows2/bin"}
HOST = "127.0.0.1"


def state():
    def out(*args):
        return sp.check_output(args, text=True, timeout=5).strip()
    # Bytes read from all macOS block drivers. This includes other applications.
    disk = out("/usr/sbin/ioreg", "-r", "-c", "IOBlockStorageDriver", "-l", "-d", "1")
    reads = re.findall(r'"Bytes \(Read\)"=(\d+)', disk)
    return dict(block_read_bytes=sum(map(int, reads)) if reads else None, time=datetime.now().astimezone().isoformat(timespec="seconds"),
                disk_free=shutil.disk_usage(".").free,
                available_pct=int(re.search(r"(\d+)%", out("memory_pressure", "-Q"))[1]),
                pressure=int(out("sysctl", "-n", "kern.memorystatus_vm_pressure_level")),
                swap_mib=float(re.search(r"used =\s*([.\d]+)M", out("sysctl", "-n", "vm.swapusage"))[1]))


def llama(key, flags, port, trace):
    q = key == "qwen"
    rt = "patch" if "patch" in flags else ("19" if "19" in flags or q else "14")
    if "rows" in flags:
        rt = "rows"
    exe = RUNTIMES[rt] + "/llama-server"
    kv = "q8_0" if "kv8" in flags else "f16"
    threads = "4" if "t4" in flags else "6"
    layers = "99" if q else "48" if "partial" in flags else "53"
    batch, micro = ("512", "256") if "wide" in flags else ("256", "128")
    if "b1024" in flags:
        batch, micro = "1024", "256"
    gsq = next((f for f in ("gsq", "xxs") if f in flags), None)
    if gsq and (not q or ("xxs" in flags and "gsq" in flags)):
        raise ValueError("choose a single GSQ Qwen4 model")
    args = [exe, "--host", HOST, "--port", port, "--alias", "qwen" if q else "muse",
            "--no-agent", "--no-ui", "--jinja", "--no-mmproj",
            "-c", "4096", "-np", "1", "-fa", "off" if "nofa" in flags else "on",
            "-t", threads, "-tb", threads, "--cache-ram", "0", "--no-cache-prompt",
            "--fit", "off", "-ngl", layers, "--load-mode", "none" if "copy" in flags else "mmap",
            "-ctk", kv, "-ctv", kv, "--perf", "-b", batch, "-ub", micro,
            "-lv", "5" if trace else "4", "-m", WEIGHTS[gsq or key]]
    if q:
        args += ["--lazy-mode", "on"]
    else:
        # Keep the original system text across midnight on long Mac replays.
        args += ["--chat-template-kwargs", '{"current_date":"2026-12-19"}']
    if q and "low" not in flags:
        args += ["--reasoning", "off"]
    else:
        args += ["--reasoning-effort", "low"]
    if "emb" in flags:
        args += ["-ot", "^token_embd[.]weight$=MTL0"]
    if trace:
        args += ["--no-warmup"]
    for f in flags:
        if re.fullmatch(r"d[1-9][0-9]?", f):
            args += ["--spec-type", "draft-mtp" if q else "draft-dflash2"]
            if not gsq:
                draft = MODELS["mt" if q else ("meta" if key == "meta" else "ud")]
                args += ["-ngld", "all", "-md", draft]
            args += ["--spec-draft-n-max", f[1:], "--spec-draft-p-min",
                     "0.5" if "p5" in flags else "0.4" if "p4" in flags else "0"]
        elif f in {"gsq", "xxs", "b1024", "p5"} and q:
            continue
        elif f not in {"low", "emb", "copy", "19", "kv8", "t4", "wide", "nofa",
                       "partial", "p4", "serial", "noopt", "patch", "rows"}:
            raise ValueError(f)
    return args


def template(port, qwen, low, trace):
    user = json.loads((HERE / "suite.json").read_text())["main"][0]["prompt"]
    payload = dict(messages=[dict(role="user", content=user)], reasoning_effort=low)
    if qwen:
        payload["chat_template_kwargs"] = dict(enable_thinking=low == "low", reasoning_effort=low)
    c = http.client.HTTPConnection(HOST, int(port), timeout=120)
    c.request("POST", "/apply-template", json.dumps(payload), {"Content-Type": "application/json"})
    reply = json.loads(c.getresponse().read())
    c.close()
    text = reply.get("prompt", "")
    res = dict(render_sha256=hashlib.sha256(text.encode()).hexdigest() if text else None,
               strength=re.findall(r"Reasoning strength: (\d+)", text),
               effort=re.findall(r"Reasoning effort is set to (\w+)", text))
    if trace:
        for n in (1, 8):
            body = dict(payload, max_tokens=3, cache_prompt=False, temperature=0, seed=42)
            body["messages"] = [dict(role="user", content=(user + " ") * n)]
            c = http.client.HTTPConnection(HOST, int(port), timeout=180)
            c.request("POST", "/v1/chat/completions", json.dumps(body), {"Content-Type": "application/json"})
            reply = json.loads(c.getresponse().read())
            c.close()
            res[f"trace{n}"] = reply["usage"]["prompt_tokens"]
    return res


def stop(p):
    if p.poll() is None:
        p.terminate()
        try:
            p.wait(12)
        except sp.TimeoutExpired:
            p.kill()
            p.wait()


def stop_worker(server):
    """Reap an isolated oMLX worker and its planner, even after a guard exit."""
    if server.pid <= 1 or server.pid == os.getpgrp():
        raise RuntimeError("expected a private worker session")

    def signal_group(sig):
        try:
            group = os.getpgid(server.pid)
        except ProcessLookupError:
            # The leader is gone. The planner can still occupy the session.
            pass
        else:
            if group != server.pid or server.returncode is not None:
                return  # A reaped PID now names an unrelated process.
        os.killpg(server.pid, sig)

    try:
        signal_group(signal.SIGTERM)
        try:
            server.wait(timeout=12)
        except sp.TimeoutExpired:
            pass
        # A cancelled admission can leave a subprocess after the leader exits.
        # Only this session was created with start_new_session for this run.
        signal_group(signal.SIGKILL)
    except ProcessLookupError:
        pass
    finally:
        stop(server)


def finish_watch(watch, meta):
    try:
        code = watch.wait(timeout=10)
    except sp.TimeoutExpired:
        stop(watch)
        code = watch.returncode
        meta["watch_timeout"] = True
    meta["watch_exit"] = code
    if code == 42:
        meta["status"] = "critical"
    elif (code != 0 or meta.get("watch_timeout")) and meta["status"] != "cancelled":
        meta["status"] = "no guard"


def cleanup_worker(server, client, watch, sandbox, meta):
    # A failed stop must not skip the remaining children or the private files.
    with ExitStack() as cleanup:
        cleanup.callback(sandbox.cleanup)
        if watch:
            cleanup.callback(finish_watch, watch, meta)
        cleanup.callback(stop_worker, server)
        if client:
            cleanup.callback(stop, client)


def mlx_server(key, flags, port):
    if key == "mxq":
        adaptive = "auto" in flags
        if adaptive:
            if flags.count("auto") != 1:
                raise ValueError("duplicate memory policy")
            flags = [f for f in flags if f != "auto"]
        bits = 4 if "bit4" in flags else 3
        profile = "-".join(f for f in flags if f not in {"bit4", "chunks", "r160", "r204", "r232"}) or "base"
        interpreter = "qenv" if profile in {"grouped", "heads", "staged", "staged-heads"} else "oenv"
        cmd = [interpreter + "/bin/python", str(HERE / "apple-qwen/serve.py"), "--weights", "qmtp" if profile == "mtp" else "qmlx4" if bits == 4 else "qmlx",
               "--port", port, "--profile", profile]
        if adaptive:
            if interpreter != "oenv" or profile == "mtp" or "dflash" in flags:
                raise ValueError("adaptive memory requires single-model oMLX")
            cmd += ["--adaptive-memory", "--expected-bits", str(bits)]
        slots = [int(f[1:]) for f in flags if f in {"r160", "r204", "r232"}]
        if slots:
            if profile != "experts" or len(slots) != 1:
                raise ValueError("pick one expert budget")
            resident = slots[0]
            if bits == 4 and resident > 204:
                raise ValueError("outside 4-bit memory budget on this M4")
            cmd += ["--resident", str(resident / 256)]
        if "chunks" in flags:
            if interpreter != "oenv":
                raise ValueError("chunks is only for oMLX")
            cmd += ["--chunked-load"]
        if "dflash" in flags:
            cmd += ["--draft", "qdraft"]
        return cmd
    source = {"mx4": "mmlx", "mx3": "m3", "mx2": "m2", "mxmix": "mmix"}[key]
    if "omlx" in flags:
        cmd = ["oenv/bin/python", str(HERE / "omlx_muse.py"), "--port", port, "--model", source]
        if len(flags) > 1:
            block = next(f[1:] for f in flags if f.startswith("d"))
            cmd += ["--draft", "assist", "--block", block]
        return cmd
    step = next((f[1:] for f in flags if re.fullmatch("s[0-9]+", f)), "128")
    interpreter = "qenv" if "latest" in flags else "oenv"
    window = next((f[1:] for f in flags if re.fullmatch("w[0-9]+", f)), "7")
    profile = "-".join(f for f in flags if f not in {"v33", "latest", "normalized", "s" + step, "w" + window}) or "baseline"
    cmd = [interpreter + "/bin/python", str(HERE / "mlx-lab/server.py"), "--port", port,
           "--model", source, "--profile", profile, "--step", step]
    if "dflash2" in flags:
        cmd += ["--draft", "draft4", "--window", window, "--p-min", "0.4"]
    if "native" in flags:
        binary = "native-dflash/muse-dflash" if "dflash2" in flags else "native/muse-native"
        if "normalized" in flags:
            if "dflash2" not in flags:
                raise ValueError("normalization ablation requires DFlash2")
            binary = "normalized/muse-dflash"
        cmd += ["--binary", str(LAB / binary)]
    return cmd


def resident_process(server, path):
    # Guard the Rust worker directly, never a PID supplied by another user.
    for _ in range(150):
        if path.exists() and path.stat().st_size:
            pid = int(path.read_text().strip())
            if pid < 2 or int(sp.check_output(["/bin/ps", "-p", str(pid), "-o", "ppid="])) != server.pid:
                raise RuntimeError("unexpected worker")
            return pid
        if server.poll() is not None:
            break
        time.sleep(0.1)
    raise RuntimeError("no native worker")


def strata_metrics(port, dest):
    c = http.client.HTTPConnection(HOST, int(port), timeout=5)
    c.request("GET", "/metrics?requests=all", headers={"Accept": "application/json"})
    stats = json.loads(c.getresponse().read())
    c.close()
    fields = ("drafts_offered", "drafts_accepted", "reused", "prompt_read", "first_engine_token_s",
              "prompt_ms", "decode_ms", "engine_generated", "file_mb", "hit_rate", "prompt_total",
              "output_tokens", "reasoning_recoveries")
    records = [{k: record.get(k) for k in fields} for record in reversed(stats["requests"])]
    if any(v is not None and type(v) not in (int, float) for rec in records for v in rec.values()):
        raise ValueError("non-numeric engine data")
    (dest / "metrics.json").write_text(json.dumps(records, allow_nan=False))


def record_strata_admission(meta, log, code):
    if code != 75 or meta["status"] != "failed":
        return
    prefix = "MLX Pilot Metal admission "
    try:
        with log.open(errors="replace") as lines:
            decision, = [json.loads(line[len(prefix):]) for line in lines if line.startswith(prefix)]
        if isinstance(decision, dict) and decision.get("action") == "defer" and decision.get("reason"):
            meta.update(status="deferred", metal_admission=decision)
    except (OSError, ValueError):
        pass  # Preserve the failed attempt when evidence is incomplete.


def strata_child(server):
    # The Python control process owns the API, its Metal worker owns the weights.
    for _ in range(2400):
        if server.poll() is not None:
            break
        candidates = sp.run(["pgrep", "-P", str(server.pid), "-x", "strata"],
                            capture_output=True, text=True).stdout.split()
        if len(candidates) == 1:
            pid = int(candidates[0])
            expected = LAB / "strata-q/q4-lite/strata"
            try:
                group = os.getpgid(pid)
            except ProcessLookupError:
                continue
            if (pid > 1 and group in {server.pid, pid}
                    and sp.run(["ps", "-p", str(pid), "-o", "comm="], capture_output=True,
                               text=True).stdout.strip() == str(expected)
                    and " --serve " in sp.run(["ps", "-p", str(pid), "-o", "command="],
                                               capture_output=True, text=True).stdout):
                return pid
        if state()["pressure"] >= 4:
            raise RuntimeError("critical pressure before Metal worker")
        time.sleep(0.1)
    raise RuntimeError("no Strata Metal worker")


def qwen_series(key):
    return key in {"mxq", "omlx", "qwen", "strata"}


def strata_args(flags, port):
    if not flags or flags[0] not in ("gsq", "xxs"):
        raise ValueError("unexpected Strata variant")
    args = ["python3", str(HERE / "q53/strata_m4.py"), "serve", flags[0], "--port", port]
    if "mtp" in flags:
        args += ["--mtp"]
    if "mmap" in flags:
        args += ["--ple-io", "mmap"]
    keep = [v for v in flags[1:] if re.fullmatch(r"keep[1-9][0-9]*", v)]
    if keep:
        if len(keep) != 1:
            raise ValueError("expected a single Metal memory reserve")
        args += ["--keep-free-gb", keep[0][4:]]
    cache = [v for v in flags[1:] if v not in {"mtp", "mmap", "adaptive"} and v not in keep]
    if cache:
        if len(cache) != 1 or not re.fullmatch(r"auto|guarded|c[0-9]+", cache[0]):
            raise ValueError("expected one Strata cache profile (auto, guarded or cN)")
        args += ["--expert-cache", cache[0].removeprefix("c")]
    if "adaptive" in flags:
        args += ["--prefill", "auto"]
    return args


def record_memory(meta, log, code):
    """Keep guard failures authoritative, even if SIGTERM truncated the log."""
    staged = None
    contexts = []
    try:
        with log.open(errors="replace") as lines:
            for line in lines:
                if line.startswith("Q4_MEMORY "):
                    decision = json.loads(line.removeprefix("Q4_MEMORY "))
                    if not isinstance(decision, dict) or "memory_plan" in meta:
                        raise ValueError("invalid or duplicate decision")
                    meta["memory_plan"] = decision
                elif line.startswith("Q4_STAGED "):
                    data = json.loads(line.removeprefix("Q4_STAGED "))
                    if staged is not None:
                        raise ValueError("multiple model loads")
                    staged = {k: data[k] for k in ("batches", "weight_bytes", "peak_bytes",
                                                  "max_group_bytes", "offload_bytes",
                                                  "budget_bytes", "estimated_peak_bytes")}
                    if "chunk_bytes" in data:
                        staged["chunk_bytes"] = data["chunk_bytes"]
                elif line.startswith("Q4_CONTEXT "):
                    data = json.loads(line.removeprefix("Q4_CONTEXT "))
                    row = {k: data[k] for k in ("prompt_tokens", "max_tokens", "context")}
                    if (staged is None or any(type(n) is not int or n <= 0 for n in row.values())
                            or row["prompt_tokens"] + row["max_tokens"] > row["context"]
                            or row["context"] > meta["memory_plan"]["context"]):
                        raise ValueError("invalid token evidence")
                    contexts.append(row)
                elif line.startswith("Q4_LOAD_FAILED "):
                    raise ValueError("failed model load")
        plan = meta["memory_plan"]
        if code == 75 and meta["status"] == "failed" and plan["action"] == "defer":
            meta["status"] = "deferred"
        if meta["status"] != "ok":
            return
        chunk = (staged or {}).get("chunk_bytes", plan["chunk_bytes"])
        if (plan["action"] != "load" or not staged
                or not 0 < chunk <= plan["chunk_bytes"]
                or plan.get("manual_chunk") and chunk != plan["chunk_bytes"] or ("plan" in meta and not contexts)
                or any(type(n) is not int or n < 0 for n in staged.values())
                or not staged["batches"] or not staged["weight_bytes"]
                or not 0 < staged["peak_bytes"] <= staged["budget_bytes"] <= plan["budget_bytes"]
                or staged["weight_bytes"] + staged["offload_bytes"] > staged["estimated_peak_bytes"]
                or staged["estimated_peak_bytes"] > staged["budget_bytes"]
                or not 0 < staged["max_group_bytes"] <= max(chunk, plan["largest_tensor_bytes"])
                or (staged["offload_bytes"] > 0) != (plan["resident_slots"] < 256)):
            raise ValueError("missing or inconsistent staged load")
        meta["memory_load"] = staged
        meta["memory_context"] = contexts
    except (KeyError, OSError, ValueError, TypeError, OverflowError):
        if meta["status"] == "ok":
            meta["status"] = "invalid memory evidence"


def preview_args(name, options):
    """Import only preferences from the desktop. Measure the host and shards again."""
    keys = {"bits", "context", "resident_slots", "kv_bits", "allow_kv8", "chunk_mib"}
    if not isinstance(options, dict) or set(options) != keys:
        raise ValueError("expected Engine Builder memory preferences")
    bits, slots = options["bits"], options["resident_slots"]
    chunk, kv, allow = options["chunk_mib"], options["kv_bits"], options["allow_kv8"]
    if (any(type(options[k]) is not int for k in keys - {"allow_kv8"} if options[k] is not None)
            or bits not in (3, 4) or type(allow) is not bool
            or options["context"] is None or not 4096 <= options["context"] <= 32768
            or slots is not None and not 8 <= slots <= 256
            or chunk not in (None, 64, 128, 256) or kv not in (None, 4, 8, 16)
            or allow and kv is not None):
        raise ValueError("invalid memory preferences")
    expected = "mxq-auto" + ("-bit4" if bits == 4 else "")
    if kv in (4, 8):
        expected += f"-kv{kv}"
    if name != expected:
        raise ValueError("model or KV profile differs from Engine Builder")
    extra = ["--context", str(options["context"])]
    if slots is not None:
        extra += ["--resident", str(slots / 256)]
    if chunk is not None:
        extra += ["--chunk-mib", str(chunk)]
    if allow:
        extra += ["--allow-kv8"]
    return extra


def run(spec, options=None):
    name, plan, *suffix = spec.split(":")
    overrides = preview_args(name, options) if options is not None else []
    key, *flags = name.split("-")
    label = "-".join([name, plan, *suffix])
    if not re.fullmatch("[a-z0-9-]+", label):
        raise ValueError(label)
    before = state()
    if before["pressure"] >= 4 or before["disk_free"] < 8 * 2**30:
        raise RuntimeError("Unsafe to start")
    dest = LAB / ("q-runs" if qwen_series(key) else "runs") / label
    dest.mkdir(parents=True)
    with socket.socket() as sock:
        sock.bind((HOST, 0))
        port = str(sock.getsockname()[1])
    trace = plan == "trace"
    om = key in {"omlx", "mxq"} or "omlx" in flags
    q = qwen_series(key)
    native = key.startswith("mx") and "native" in flags
    model = QWEN + ("4bit-text" if "bit4" in flags else "3bit-text") if om else ("qwen" if q else "muse")
    mode = "low" if not q else ("qwen-omlx" if om else "qwen-llama") + ("-low" if "low" in flags else "")
    if "high" in flags:
        profile_flags = [f for f in flags if f != "auto"]
        if key != "mxq" or profile_flags not in (["hc3", "high"], ["chunks", "hc3", "high"]):
            raise ValueError("high requires 3-bit oMLX HC3")
        mode = "qwen-omlx-high"
    env = {}
    strata = key == "strata"
    if strata:
        args = strata_args(flags, port)
        mode = "qwen-local"
        model = "qwen4-35b-a3b-gsq-rco-q3_k" + ("_xxs" if flags[0] == "xxs" else "")
    elif key.startswith("mx"):
        if not q and om:
            mode = "muse-omlx-low"
        args = mlx_server(key, flags, port) + overrides
        if "v33" in flags:
            env["PYTHONPATH"] = "v33"
        if native:
            args += ["--resident-pid", str(dest / "resident.txt")]
        env.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false")
    elif om:
        args = ["oenv/bin/python", str(ROOT / "scripts/mlx-comparison/omlx_text.py"),
                "qmlx", "--port", port]
    else:
        args = llama(key, flags, port, trace)
        if trace:
            env.update(GGML_SCHED_DEBUG="2", GGML_METAL_GRAPH_DEBUG="1", GGML_METAL_FUSION_DEBUG="1")
        if "serial" in flags:
            env["GGML_METAL_CONCURRENCY_DISABLE"] = "1"
        if "noopt" in flags:
            env["GGML_METAL_GRAPH_OPTIMIZE_DISABLE"] = "1"
    meta = dict(label=label, profile=name, plan=plan, mode=mode, before=before, args=[
        a.replace(str(ROOT), "$REPO").replace(str(LAB), "$LAB") if a != port else "$PORT" for a in args], env=env, status="failed")
    print(label, before["time"], flush=True)
    with (dest / "server.log").open("x") as log, (dest / "client.log").open("x") as out:
        start = time.monotonic()
        environ = dict(os.environ, **env)
        environ.pop("STRATA_API_KEY", None)
        # oMLX may not unwind its own TemporaryDirectory on SIGTERM.
        sandbox = tempfile.TemporaryDirectory(prefix="q4-") if key == "mxq" else None
        if sandbox is not None:
            environ.update(TMPDIR=sandbox.name, HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1")
        try:
            server = sp.Popen(args, env=environ, stdout=log, stderr=sp.STDOUT,
                              start_new_session=strata or key == "mxq")
        except BaseException:
            if sandbox is not None:
                sandbox.cleanup()
            raise
        watch = client = monitored = None
        try:
            if strata:
                monitored = strata_child(server)
            else:
                monitored = resident_process(server, dest / "resident.txt") if native else server.pid
            meta["watch_target"] = "metal-worker" if strata else "rust" if native else "server"
            watch = sp.Popen([BIN / "watch-mac", str(monitored), dest / "mem.jsonl"], stderr=out)
            while True:
                if server.poll() is not None or watch.poll() is not None or time.monotonic() - start > 300:
                    raise RuntimeError("startup")
                try:
                    c = http.client.HTTPConnection(HOST, int(port), timeout=2)
                    try:
                        c.request("GET", "/health")
                        r = c.getresponse()
                        body = r.read()
                    finally:
                        c.close()
                    if r.status == 200 and strata:
                        health = json.loads(body)
                        if not health.get("loaded"):
                            time.sleep(0.2)
                            continue
                        if health.get("model") != model:
                            raise ValueError("wrong model in Strata health check")
                    if r.status == 200:
                        break
                except (OSError, http.client.HTTPException):
                    pass
                time.sleep(0.2)
            meta["ready_s"] = round(time.monotonic() - start, 3)
            if q:
                meta["ready"] = state()
            if not om and not strata:
                meta.update(template(port, q, "low" if mode.endswith("low") else "off", trace))
            if not trace:
                path = dest / "raw.jsonl"
                if plan == "historical":
                    cmd = [ROOT / "target/debug/examples/portable_http", label, path,
                           "--port", port, "--pid", str(server.pid), "--model", model, "--suite", plan]
                    if om:
                        cmd += ["--omlx"]
                else:
                    cmd = [BIN / "compare-muse", port, mode, plan, path]
                    if "bit4" in flags or strata:
                        cmd += ["--model", model]
                    if not om and not strata:
                        cmd += ["--tokenize-visible"]
                meta["begin_ms"] = time.time_ns() // 1000000
                client = sp.Popen(cmd, stdout=out, stderr=sp.STDOUT)
                while client.poll() is None:
                    if watch.poll() is not None or server.poll() is not None:
                        raise RuntimeError("server or guard stopped")
                    time.sleep(0.5)
                meta["end_ms"] = time.time_ns() // 1000000
                if q:
                    meta["finished"] = state()
                if client.returncode:
                    raise RuntimeError("client")
                if watch.poll() is not None or server.poll() is not None:
                    raise RuntimeError("server or guard stopped before completion")
            if strata:
                strata_metrics(port, dest)
            meta["status"] = "ok"
        except (KeyboardInterrupt, SystemExit):
            meta["status"] = "cancelled"
            raise
        except Exception as err:
            meta["error"] = type(err).__name__
            print(label, "failed", err, flush=True)
        finally:
            if sandbox is not None:
                cleanup_worker(server, client, watch, sandbox, meta)
            else:
                if client:
                    stop(client)
                if strata:
                    try:
                        os.killpg(server.pid, signal.SIGTERM)
                    except ProcessLookupError:
                        pass
                stop(server)
            if strata and monitored and watch and watch.poll() is None:
                # Control may launch the engine in a distinct process group.
                try:
                    watch.wait(timeout=3)
                except sp.TimeoutExpired:
                    cmd = sp.run(["ps", "-p", str(monitored), "-o", "comm="],
                                 capture_output=True, text=True)
                    if cmd.stdout.strip() == str(LAB / "strata-q/q4-lite/strata"):
                        os.kill(monitored, signal.SIGTERM)
            if watch and sandbox is None:
                finish_watch(watch, meta)
            if key == "mxq" and "auto" in flags:
                record_memory(meta, dest / "server.log", server.returncode)
            time.sleep(2)
            if strata:
                record_strata_admission(meta, dest / "server.log", server.returncode)
            if strata and monitored:
                variant = "mtp" if "mtp" in flags else "plain"
                engine_log = LAB / "strata-q" / flags[0] / f"engine-{variant}.log"
                if engine_log.exists():
                    engine_log.rename(dest / "engine.log")
            try:
                meta["after"] = state()
            except (OSError, sp.SubprocessError, ValueError, TypeError) as error:
                meta["after"] = {"time": datetime.now().astimezone().isoformat(timespec="seconds")}
                meta["sample_error"] = type(error).__name__
                if meta["status"] == "ok":
                    meta["status"] = "missing telemetry"
            (dest / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(label, meta["after"]["time"], meta["status"], flush=True)
    return meta["status"] == "ok"


def interrupt(signum, frame):
    raise SystemExit(128 + signum)


if __name__ == "__main__":
    import fcntl

    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--omlx-plan", type=json.loads, default=argparse.SUPPRESS, help="Engine Builder preferences only")
    cli.add_argument("spec", nargs="+")
    args = cli.parse_args()
    if hasattr(args, "omlx_plan") and (len(args.spec) != 1 or not isinstance(args.omlx_plan, dict)):
        cli.error("use one Engine Builder plan with one private oMLX replay")
    os.umask(0o077)
    signal.signal(signal.SIGTERM, interrupt)
    with open(".replay.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for spec in args.spec:
            if not run(spec, getattr(args, "omlx_plan", None)):
                sys.exit(1)
