"""Local Qwen4 WSP campaign. Run from the repository with Strata's Python."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from contextlib import contextmanager

import numpy as np

import diagnose
import evaluate
import low_suite
import patch
import suite

HERE = Path(__file__).resolve().parent
DATA = Path(os.environ.get("MLX_PILOT_DATA_DIR") or "G:/MLX-Pilot-Local/MLX-Pilot-Data").resolve()
STRATA = DATA / "strata"
PREP = STRATA / "data/models/qwen4-35b-a3b/prepared/GSQ-RCO-Q3_K"
BASE = PREP / patch.TRUNK
PACK = STRATA / "data/packs/qwen4-35b-a3b-gsq-rco-q3_k"
ORIGINAL_HASH = "d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538"


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def inventory():
    files = [*(DATA / "models/qwen4-35b-a3b-q3_k").glob("*.gguf"), BASE, PACK / "dense.bin",
             PACK / "tokenizer/tokenizer.json", PACK / "tokenizer/chat_template.jinja",
             PREP / "expert-profile-40x256.bin", *(PREP / "mtp-rt-blk40" / name for name in
             ("dense.bin", "experts.bin", "draft_vocab.bin")),
             STRATA / "components-v0.2.32/shapes/q4_lite/engine/0.1.81-windows-x86_64-cuda-cuda13/strata.exe",
             *sorted((STRATA / "profiles").rglob("*qwen4*.json"))]
    return [{"Path": str(f), "Hash": sha(f).upper()} for f in files]


def save(path, value):
    with path.open("x", encoding="utf8") as f:
        json.dump(value, f, ensure_ascii=False, indent=2, allow_nan=False)


def read(path):
    return json.loads(path.read_text(encoding="utf8"))


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf8").splitlines()]


def low_profile(run):
    profile = run / "low.json"
    if not profile.exists():
        return False
    if read(profile) != {"effort": "qwen-low", "suite": sha(HERE / "low_suite.py")}:
        raise ValueError("Unexpected low profile or modified suite")
    return True


def jobs(task, low=False):
    source = low_suite if low else suite
    split = {"tap": "diagnostic", "cue": "diagnostic", "cued": "diagnostic",
             "prompt": "final"}.get(task, task)
    cases = source.cases(split)
    inputs = [[c["id"], source.cued(c["prompt"]) if task in ("cue", "cued", "prompt") else c["prompt"],
               1 if task in ("tap", "cue") else c["limit"]] for c in cases]
    return cases, inputs


def checked(dest, task):
    low = low_profile(dest.parent)
    cases, inputs = jobs(task, low)
    results = rows(dest / f"{task}.jsonl")
    expected_effort = "qwen-low" if low else {"low": "qwen-low", "muse": "low"}.get(dest.name, "qwen")
    for c, (name, text, limit), r in zip(cases, inputs, results, strict=True):
        if (r["id"] != name or r["limit"] != limit
                or hashlib.sha256(text.encode()).hexdigest() != r["prompt_hash"]
                or r["effort"] != expected_effort):
            raise ValueError(f"Mismatched case in {dest}: {name}")
        r.update(family=c["family"], pair=c["pair"], **suite.score(c, r["answer"], r["finish"]))
    return results


def prepare(dest, tasks, effort):
    low = low_profile(dest.parent)
    if low and effort != "qwen-low":
        raise ValueError("Low campaign must use qwen-low")
    dest.mkdir()
    requests = []
    for task in tasks:
        external = task not in ("main", "check", "speed")
        requests.append(dict(id=task, effort=effort, external=external))
        if external:
            save(dest / f"{task}.json", jobs(task, low)[1])
    save(dest / "requests.json", requests)


def collect(run, label, tasks, *, work=False, effort=None, taps=False):
    dest = run / label
    if effort is None:
        effort = "qwen-low" if low_profile(run) else "qwen"
    prepare(dest, tasks, effort)
    launcher = "muse.ps1" if effort == "low" else "session.ps1"
    cmd = ["pwsh", "-NoProfile", "-File", HERE / launcher, "-Dest", dest]
    if work:
        cmd.extend(["-ExperimentalTrunk", run / patch.TRUNK])
    if taps:
        cmd.append("-Taps")
    print("Running", label, tasks, flush=True)
    subprocess.run(cmd, check=True)
    for task in tasks:
        if task not in ("main", "check", "speed", "cue", "tap"):
            print(label, task, evaluate.summary(checked(dest, task)), flush=True)
    return dest


def verify_session(dest):
    first = read(dest / "strata/session.json")["engine"]
    last = read(dest / "strata/after.json")
    if (first["gen"] != last["gen"] or first["drafting"] != "mtp" or first["context"] != 4096
            or first["mtp_max"] != 3 or first["kv"] != "int8" or first["version"] != "0.1.81"):
        raise ValueError(f"Changed or unexpected engine in {dest}")


def baseline(run, low=False):
    run.mkdir(parents=True)
    before = inventory()
    save(run / "before.json", before)
    measure_baseline(run, low)


def measure_baseline(run, low):
    before = read(run / "before.json")
    if not any(Path(i["Path"]) == BASE and i["Hash"].lower() == ORIGINAL_HASH for i in before):
        raise ValueError("Unexpected prepared trunk")
    if low:
        save(run / "low.json", {"effort": "qwen-low", "suite": sha(HERE / "low_suite.py")})
    work = run / patch.TRUNK
    with BASE.open("rb") as src, work.open("xb") as dst:
        shutil.copyfileobj(src, dst, 8 << 20)
    if sha(work) != ORIGINAL_HASH or work.samefile(BASE):
        raise ValueError("Invalid physical copy")
    collect(run, "base", ["check", "diagnostic", "cued", "validation"])
    collect(run, "copy", ["check", "diagnostic", "validation"], work=True)
    collect(run, "capture", ["tap", "cue"], work=True, taps=True)


def diagnostic_report(run):
    for name in ("base", "copy"):
        verify_session(run / name)
    result = {}
    for split in ("diagnostic", "validation"):
        a, b = (checked(run / name, split) for name in ("base", "copy"))
        result[split] = dict(base=evaluate.summary(a), copy=evaluate.summary(b),
                             same_answers=sum(x["answer"] == y["answer"] for x, y in zip(a, b)),
                             same_marks=sum(x["correct"] == y["correct"] for x, y in zip(a, b)))
    result["cued"] = evaluate.summary(checked(run / "base", "cued"))
    return result


def capture(run):
    folder = run / "capture"
    verify_session(folder)
    measurements = checked(folder, "tap") + checked(folder, "cue")
    files = folder / "strata"
    states = diagnose.read_states(files / "states.bin", measurements, low=low_profile(run))
    first = [np.fromfile(files / f"logits.{i}", "<f4") for i in range(len(measurements))]
    if any(len(x) != 248320 or not np.isfinite(x).all() for x in first):
        raise ValueError("Unexpected first-token logits")
    half = len(measurements) // 2
    repeat = checked(run / "copy", "diagnostic") if low_profile(run) else None
    vectors, info = diagnose.contrasts(states[:half], states[half:],
                                       checked(run / "base", "diagnostic"), checked(run / "base", "cued"), repeat)
    info["first_argmax_changes"] = sum(int(x.argmax() != y.argmax()) for x, y in zip(first[:half], first[half:]))
    return vectors, info


@contextmanager
def edited(run, label, edits=None, vectors="directions"):
    command = [sys.executable, "-B", HERE / "patch.py", "apply", BASE, run / patch.TRUNK,
               run / f"{label}.npz"]
    extra = []
    if edits is not None:
        extra = ["--directions", run / f"{vectors}.npz", "--edits",
                 ",".join(f"{layer}:{alpha}" for layer, alpha in edits)]
    subprocess.run(command + extra, check=True)
    try:
        yield
    finally:
        command[3] = "restore"
        subprocess.run(command, check=True)


def trial(run, label, edits, vectors="directions"):
    with edited(run, label, edits, vectors):
        dest = collect(run, label, ["check", "validation"], work=True)
    verify_session(dest)
    result = dict(label=label, edits=edits, **evaluate.summary(checked(dest, "validation")))
    save(dest / "score.json", result)
    return result


def rank(item):
    return item["correct"], item["strict"], -item["conflict"], -item["incomplete"], -len(item["edits"])


def protocol(run):
    files = [HERE / "suite.py", HERE / "evaluate.py", HERE.parents[1] / "target/debug/compare-muse.exe"]
    if low_profile(run):
        files += [run / "low.json", HERE / "low_suite.py", HERE / "lab.py", HERE / "diagnose.py", HERE / "patch.py"]
    return {p.name: sha(p) for p in files}


def experiment(run):
    aa = diagnostic_report(run)
    print("A/A", aa, flush=True)
    # MTP may change individual completions even at zero temperature.
    drift = sum(aa[t]["base"]["correct"] - aa[t]["copy"]["correct"] for t in ("diagnostic", "validation"))
    if abs(drift) * 100 >= 8 * 120:
        raise ValueError("A/A drift exceeds target effect, investigate before editing")
    if sha(run / patch.TRUNK) != ORIGINAL_HASH or sha(BASE) != ORIGINAL_HASH:
        raise ValueError("Trunk identity check failed")
    vectors, info = capture(run)
    print("Contrast", info, flush=True)
    save(run / "contrast.json", dict(aa=aa, **info))
    with (run / "directions.npz").open("xb") as f:
        np.savez(f, **vectors)
    layers = info["selected"]
    with edited(run, "zero", [(l, 0) for l in layers]):
        if sha(run / patch.TRUNK) != ORIGINAL_HASH:
            raise ValueError("Zero edit changed the model")
    singles = []
    for layer in layers:
        for alpha in (-.10, .10, -.25, .25):
            label = f"l{layer}-{'plus' if alpha > 0 else 'minus'}{int(abs(alpha)*100)}"
            singles.append(trial(run, label, [(layer, alpha)]))
    best = [max((s for s in singles if s["edits"][0][0] == layer), key=rank) for layer in layers]
    combo = trial(run, "combined", best[0]["edits"] + best[1]["edits"])
    freeze(run, singles + [combo])


def freeze(run, candidates):
    winner = max(candidates, key=rank)
    rng = np.random.default_rng(42)
    random_vectors = {f"L{layer}": diagnose.normalize(rng.normal(size=2048)).astype(np.float32)
                      for layer in diagnose.LAYERS}
    with (run / "control-directions.npz").open("xb") as f:
        np.savez(f, **random_vectors)
    edits = patch.match_control(BASE, run / (winner["label"] + ".npz"), random_vectors)
    control = trial(run, "control", edits, "control-directions")
    save(run / "selection.json", dict(winner=winner, protocol=protocol(run),
                                      patch_sha256=sha(run / (winner["label"] + ".npz")),
                                      candidates=candidates, control=control))
    print("Frozen", winner, flush=True)


def frozen(run):
    selection = read(run / "selection.json")
    label = selection["winner"]["label"]
    if sha(run / f"{label}.npz") != selection["patch_sha256"] or protocol(run) != selection["protocol"]:
        raise ValueError("Frozen patch or evaluation protocol changed")
    return selection


def final(run):
    label = frozen(run)["winner"]["label"]
    collect(run, "original", ["main", "final", "regression", "prompt"])
    with edited(run, label):
        collect(run, "candidate", ["main", "final", "regression"], work=True)
        collect(run, "candidate-repeat", ["speed"], work=True)
    collect(run, "original-repeat", ["speed"])
    if not low_profile(run):
        collect(run, "low", ["check", "final"], effort="qwen-low")
        collect(run, "muse", ["check", "final"], effort="low")


def export_variant(run, label):
    work = run / patch.TRUNK
    dest = run / "Qwen4-35B-A3B-WSP-v1" / patch.TRUNK
    dest.parent.mkdir()
    with edited(run, label):
        expected = sha(work)
        shutil.copyfile(work, dest)
    if sha(work) != ORIGINAL_HASH or sha(dest) != expected or expected == ORIGINAL_HASH:
        raise ValueError("Exported variant or restored trunk failed verification")
    return expected


def report(run):
    selection = frozen(run)
    base, cand = run / "original", run / "candidate"
    low = low_profile(run)
    for label in ("original", "candidate", "candidate-repeat", "original-repeat"):
        verify_session(run / label)
    a, b = checked(base, "final"), checked(cand, "final")
    ra, rb = checked(base, "regression"), checked(cand, "regression")

    def historical(dest):
        return [r for r in rows(dest / "main.jsonl") if r["id"] in evaluate.HISTORY]

    def speeds(dest):
        all_rows = rows(dest / "main.jsonl") + rows(run / f"{dest.name}-repeat/speed.jsonl")
        return [r for r in all_rows if r["id"].startswith(("short-", "long-"))]

    results = evaluate.verdict(a, b, ra, rb, historical(base), historical(cand), speeds(base), speeds(cand))
    results["effort"] = "low" if low else "off"
    results["controls"] = {"prompt": evaluate.compare(a, checked(base, "prompt"), same_prompts=False)}
    if not low:
        verify_session(run / "low")
        for label in ("low", "muse"):
            results["controls"][label] = evaluate.compare(a, checked(run / label, "final"))
    results["selection"] = selection
    results["diagnosis"] = read(run / "contrast.json")
    after = inventory()
    save(run / "after.json", after)
    def hashes(items):
        return {Path(i["Path"]): i["Hash"] for i in items}
    if hashes(read(run / "before.json")) != hashes(after) or sha(run / patch.TRUNK) != ORIGINAL_HASH:
        raise ValueError("Post-run integrity check failed")
    # Low experiments retain the reversible patch without a second 16 GB trunk.
    if results["approved"] and not low:
        results["variant_sha256"] = export_variant(run, selection["winner"]["label"])
    results["integrity"] = True
    save(run / "report.json", results)
    print("Approved:", results["approved"], results["checks"], flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 3 or not re.fullmatch("[a-z0-9_-]+", sys.argv[1]):
        sys.exit("lab.py RUN_ID baseline|baseline-low|experiment|final|report|all|all-low")
    os.environ["MLX_PILOT_DATA_DIR"] = str(DATA)
    folder = patch.LAB / sys.argv[1]
    if folder.resolve() != folder:
        raise ValueError("Unexpected lab location")
    stages = {fn.__name__: fn for fn in (baseline, experiment, final, report)}
    action = sys.argv[2]
    low = action in ("baseline-low", "all-low")
    if low:
        action = action.removesuffix("-low")
    for stage in (stages.values() if action == "all" else [stages[action]]):
        if stage is baseline:
            baseline(folder, low)
        else:
            stage(folder)
