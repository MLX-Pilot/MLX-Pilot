"""Run a non-server experiment with the same pressure guard. Logs stay private."""
import fcntl
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import time
from replay import BIN, state, stop


def guarded(out, command):
    out.mkdir(parents=True)
    before = state()
    if before["pressure"] >= 4 or before["disk_free"] < 7 * 2**30:
        raise RuntimeError("insufficient resources")
    start = time.monotonic()
    with (out / "log").open("x") as stream:
        p = sp.Popen(command, stdout=stream, stderr=sp.STDOUT)
        try:
            watch = sp.Popen([BIN / "watch-mac", str(p.pid), out / "mem.jsonl"])
            try:
                while p.poll() is None:
                    if watch.poll() is not None:
                        stop(p)
                        break
                    time.sleep(0.5)
                rc = watch.wait(timeout=12)
            finally:
                stop(watch)
        finally:
            stop(p)
    elapsed = time.monotonic() - start
    time.sleep(2)
    meta = dict(before=before, after=state(), exit=p.returncode, watch_exit=rc, elapsed_s=round(elapsed, 3))
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(out.name, meta["exit"], rc, round(elapsed, 1), flush=True)
    if rc or p.returncode:
        raise SystemExit(rc or p.returncode)


if __name__ == "__main__":
    os.umask(0o077)
    os.environ.update(HF_HUB_OFFLINE="1", TOKENIZERS_PARALLELISM="false", TRANSFORMERS_OFFLINE="1")
    with open(".replay.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        guarded(Path("jobs") / sys.argv[1], sys.argv[2:])
