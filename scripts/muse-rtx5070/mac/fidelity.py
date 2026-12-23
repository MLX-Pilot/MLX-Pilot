"""Paired comparisons with the same corpus as small/fidelity.ps1. Private logits."""
import fcntl
import hashlib
import json
import os
import subprocess as sp
import time
from replay import HERE, BIN, WEIGHTS, state, stop

CORPUS_SHA = "de091ec6459e8754e13925d4399df9ab6da107e5f72ff25da4486c3ad6b0db34"


def evaluate():
    folder = HERE.parent / "moe" / "eval"
    corpus = folder / "corpus.txt"
    if hashlib.sha256(corpus.read_bytes()).hexdigest() != CORPUS_SHA:
        raise ValueError("wrong corpus")
    for key in ["q4", "iq", "q3", "meta"]:
        before = state()
        if before["pressure"] >= 4 or before["disk_free"] < 10 * 2**30:
            raise RuntimeError("insufficient resources")
        cmd = ["ll14/llama-perplexity", "-m", WEIGHTS[key], "--fit", "off", "-ngl", "53",
               "--load-mode", "mmap", "-fa", "on", "-b", "512", "-ub", "128",
               "-c", "512", "-np", "1", "-t", "6", "-tb", "6", "--chunks", "8",
               "--no-escape", "--kl-divergence-base", "fidelity/base.bin"]
        cmd += ["-f", corpus] if key == "q4" else ["--kl-divergence"]
        print(key, before["time"], flush=True)
        prefix = "fidelity/" + key
        with open(prefix + ".log", "x") as out:
            proc = sp.Popen(cmd, stdout=out, stderr=sp.STDOUT)
            try:
                watch = sp.Popen([BIN / "watch-mac", str(proc.pid), prefix + ".jsonl"])
                while proc.poll() is None:
                    if watch.poll() is not None:
                        raise RuntimeError("guard stopped")
                    time.sleep(0.5)
            finally:
                stop(proc)
            status = watch.wait(timeout=10)
            time.sleep(2)
            with open(prefix + ".json", "x") as f:
                json.dump(dict(before=before, after=state(), exit=proc.returncode, guard=status), f)
            if proc.returncode or status:
                raise RuntimeError("failed: " + key)


if __name__ == "__main__":
    os.umask(0o077)
    with open(".replay.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        os.mkdir("fidelity")
        evaluate()
