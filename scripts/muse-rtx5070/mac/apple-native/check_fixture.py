"""Exercise 2/3/4-bit and mixed weights, ring wrap, SSD lookup, fusion and stdio."""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path


def check(ok, msg):
    if not ok:
        raise RuntimeError(msg)


def read(path):
    return [json.loads(line) for line in path.open()]


def test(binary, folder, bits, step):
    config = folder / bits
    reference = Path(__file__).with_name("reference.py")
    subprocess.run([sys.executable, reference, config, "--fixture", bits, "--batch", str(step)], check=True)
    jobs = config / "jobs.private.jsonl"
    results = read(config / "reference.jsonl")
    summary = {}
    for mode, flags in (("base", []), ("fuse", ["--fuse"]), ("ssd", ["--ssd-embed"]),
                        ("both", ["--fuse", "--ssd-embed"])):
        dest = config / (mode + ".jsonl")
        cmd = [binary, config, jobs, dest, "--batch", str(step), *flags]
        subprocess.run(cmd, check=True)
        native = read(dest)
        matches = [row["exact"] for row in native]
        for row, expected in zip(native, results, strict=True):
            check(row["affine_matrices"]["4"] + row["affine_matrices"]["3"] +
                  row["affine_matrices"]["2"] == 34, "incomplete fixture")
            expected_count = (21 if bits == "mixed" else 17) if "--fuse" in flags else 33
            check(row["projections_per_decode"] == expected_count, "unexpected projection layout")
            check(row["input_sha256"] == expected["input_sha256"], "input mismatch")
            check(row["exact"] == (row["output_sha256"] == expected["output_sha256"]), "hash mismatch")
            check(row["ssd_embed"] == (row["requested_bytes"] > 0), "bad lookup")
            check(row["kv_bytes"] == 1024 * (
                3 * min(8, row["prompt_tokens"] + 11) + row["prompt_tokens"] + 11), "bad KV allocation")
        summary[mode] = dict(exact=sum(matches), n=len(matches), tokens=sum(r["tokens"] for r in native),
                             prefix=sum(r["common_prefix"] for r in native),
                             mismatches=[r["id"] for r in native if not r["exact"]])
        print(bits, mode, summary[mode], flush=True)
    # Stop on first token and then test a fresh cache over one stdio session.
    req = read(jobs)[1]
    first = req.pop("expected_ids")[0]
    req["eos"] = [first]
    res = subprocess.run([binary, config, "--stdio", "--batch", str(step)],
                         input=(json.dumps(req) + "\n") * 2, text=True, capture_output=True, check=True)
    packets = list(map(json.loads, res.stdout.splitlines()))
    check(len(packets) == 5 and packets[0]["ready"], "missing readiness")
    for i in (1, 3):
        check(packets[i]["token"] == first and packets[i+1]["done"]
              and packets[i+1]["finish"] == "stop" and packets[i+1]["tokens"] == 1, "EOS mismatch")
    return summary


if __name__ == "__main__":
    os.umask(0o077)
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary", type=Path)
    p.add_argument("dest", type=Path)
    p.add_argument("--batch", type=int, default=6)
    args = p.parse_args()
    args.dest.mkdir()
    report = {b: test(args.binary.resolve(), args.dest, b, args.batch) for b in ["2", "3", "4", "mixed"]}
    (args.dest / "checks.json").write_text(json.dumps(report, indent=2) + "\n")
    check(all(r["exact"] == r["n"] for modes in report.values() for r in modes.values()),
          "a generated sequence differed from MLX-LM")
