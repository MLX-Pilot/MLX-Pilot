"""Local-only evidence extraction for paired.py. No inference, network or profile writes."""
from datetime import datetime
import hashlib
from importlib import metadata
from pathlib import Path
import json
import math
import subprocess
import sys
import tempfile
import time

import high
import paired
from paired import HERE, REFERENCE, require
import results
import strata_cache_report
import strata_m4
from strata_m4 import ADMISSION_MARKER
from report import digest
from replay import BIN, ROOT, mlx_server, record_memory, strata_args

JSON_CASES = {f"{s['category']}-{s['key']}" for s in json.loads((HERE / "gabarito.json").read_text())
              if s["expected"].startswith(("{", "["))}


def valid_json(text):
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "duplicate key")
        return obj

    def reject(_):
        raise ValueError("nonfinite JSON")
    try:
        return isinstance(json.loads(text, object_pairs_hook=unique, parse_constant=reject), (dict, list))
    except (ValueError, RecursionError):
        return False


def strata_tokenizer(folder):
    """Check the GSQ BPE against the archived MLX vocabulary and the observed Metal prompts."""
    from tokenizers import Regex, Tokenizer, models, pre_tokenizers
    config = folder / "tokenizer.json"
    require(digest(config) == "c931255288f4b36a41a5dab6e5d764c139fd9b69e29711c6cef1839369b986d2"
            and digest(folder / "chat_template.jinja") ==
            "fa5c7fb06ab489f810663114f507c0473460162d89721c3b6b85081a1b65da4f", "GSQ renderer")
    meta = json.loads(config.read_text())
    types = json.loads((folder / "token_type.json").read_text())
    tokens = json.loads((folder / "vocab.json").read_text())
    require(len(tokens) == len(types) == meta["vocab_size"] and set(tokens.values()) == set(range(len(types))),
            "GSQ vocabulary")
    vocab = {k: v for k, v in tokens.items() if types[v] == 1}
    merges = (folder / "merges.txt").read_text().splitlines()
    # The reference serialization uses CRLF and omits padded and special GGUF entries.
    files = next(m["files"] for m in REFERENCE["models"].values() if m["folder"] == "qmlx")
    for name, data in (("vocab.json", json.dumps(vocab, ensure_ascii=False, indent=4)),
                       ("merges.txt", "\n".join(merges) + "\n")):
        require(hashlib.sha256(data.replace("\n", "\r\n").encode()).hexdigest() == files[name]["sha256"],
                "different BPE inputs")
    bpe = models.BPE(vocab, [tuple(line.split(" ")) for line in merges], ignore_merges=meta["ignore_merges"])
    tokenizer = Tokenizer(bpe)
    tokenizer.pre_tokenizer = pre_tokenizers.Sequence([
        pre_tokenizers.Split(Regex(meta["pre_pattern"]), behavior="isolated"),
        pre_tokenizers.ByteLevel(add_prefix_space=False, use_regex=False)])
    special = [k for k, v in tokens.items() if types[v] == 3]
    tokenizer.add_special_tokens(special)
    require(all(tokenizer.token_to_id(s) == tokens[s] for s in special), "special token mismatch")
    prompts = json.loads((HERE / "prompts.json").read_text())
    for case, reference in zip(prompts, strata_cache_report.reference("q53"), strict=True):
        require(len(tokenizer.encode(case["prompt"], add_special_tokens=False).ids) + 23 ==
                reference["prompt_tokens"], "GSQ prompt tokenizer drift")
    return tokenizer


def retokenizer(lab, kind):
    if kind == "strata":
        return strata_tokenizer(lab / "strata-q/gsq/pack/tokenizer")
    from tokenizers import Tokenizer
    return Tokenizer.from_file(str(lab / ("qmlx4" if kind == "bit4" else "qmlx") / "tokenizer.json"))


def fingerprint(lab, kind):
    import files
    def sys(*args):
        return subprocess.check_output(args, text=True).strip()
    chip = sys("/usr/sbin/sysctl", "-n", "machdep.cpu.brand_string")
    ram = int(sys("/usr/sbin/sysctl", "-n", "hw.memsize"))
    require(chip == "Apple M4" and ram == 24 << 30, "wrong hardware")
    environment = dict(chip=chip, ram_bytes=ram, os_build=sys("/usr/bin/sw_vers", "-buildVersion"),
                       compare_sha256=digest(BIN / "compare-muse"), watch_sha256=digest(BIN / "watch-mac"),
                       tokenizer=metadata.version("tokenizers"))
    require(environment["tokenizer"] == REFERENCE["omlx"]["tokenizers"], "retokenizer version")
    hashes = {}
    if kind == "strata":
        model, = [v for k, v in REFERENCE["models"].items() if k.startswith("ISTA-DASLab/")]
        for name, info in model["files"].items():
            if "_XXS" not in name:
                files.verify(lab / name, info)
                hashes[name] = info["sha256"]
        root = lab / "strata-q"
        exe = digest(root / "q4-lite/strata")
        commit = (root / "control/COMMIT").read_text().strip()
        require(exe == "02677fb43f0a332140316610b1854226f928f8e7b36ecc2f1ef36848754b0838"
                and commit == "99c01cf004ee0a05b36e8a26722b5b5bb1c3888c", "Strata version")
        # Native rendering is embedded. Pin engine, Control implementation and tokenizer together.
        code = sorted((root / "control/serve").rglob("*.py"))
        code.extend([root / "control/serve/chat_template.jinja",
                     root / "control/strata_control/qwen4_family.py"])
        tokens = sorted(p for p in (root / "gsq/pack/tokenizer").rglob("*") if p.is_file())
        require(code and tokens, "missing renderer")
        retokenizer(lab, kind)
        template = hashlib.sha256((exe + "".join(map(digest, code + tokens))).encode()).hexdigest()
        trunk, = (root / "gsq").glob("*.gguf")
        trunk_sha = digest(trunk)
        require(trunk_sha == "d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538",
                "different prepared trunk")
        environment.update(engine="strata-metal", control_commit=commit, binary_sha256=exe,
                           profile_sha256=digest(root / "gsq/expert-profile-40x256.bin"),
                           expert_index_sha256=digest(root / "gsq/pack/native_experts.txt"),
                           trunk_sha256=trunk_sha,
                           planner_sha256=digest(BIN / "strata-cache-plan"))
    else:
        folder = "qmlx4" if kind == "bit4" else "qmlx"
        model, = [m for m in REFERENCE["models"].values() if m["folder"] == folder]
        require({p.name for p in (lab / folder).glob("*.safetensors")} ==
                {name for name in model["files"] if name.endswith(".safetensors")}, "unexpected checkpoint")
        for name, info in model["files"].items():
            path = lab / folder / name
            files.verify(path, info)
            hashes[name] = info.get("sha256") or digest(path)
        template = hashes["chat_template.jinja"]
        packages, = (lab / "oenv/lib").glob("python*/site-packages")
        versions = {d.name.lower().replace("_", "-"): d.version
                    for d in metadata.distributions(path=[str(packages)])}
        for key in ("omlx", "mlx", "mlx-lm", "mlx-metal", "mlx-vlm", "transformers", "tokenizers"):
            require(versions[key] == REFERENCE["omlx"][key], "oMLX version")
            environment[key] = versions[key]
        from qwen_window import PINNED, REVISION
        for name, sha in PINNED.items():
            require(digest(packages / "omlx" / name) == sha, "oMLX source")
        environment.update(engine="omlx-native" if kind == "bit4" else "omlx-hc3", commit=REVISION)
    adapter = ([HERE / "strata_m4.py"] if kind == "strata"
               else sorted((HERE.parent / "apple-qwen").glob("*.py")))
    environment["adapter_sha256"] = hashlib.sha256(
        "".join(map(digest, [HERE.parent / "replay.py", *adapter])).encode()).hexdigest()
    return dict(environment=environment, template_sha256=template, weights=hashes, revision=model["revision"])


def stamp(lab, plan):
    require(not any((lab / "q-runs" / r["run"]).exists() for r in plan["runs"]), "tag reused")
    identity = fingerprint(lab, plan["kind"])
    return dict(plan=plan, identity=identity, before=int(time.time()))


def preflight(lab, plan):
    """Probe the four planned starts without writing profiles or starting a worker."""
    require(plan["kind"] == "strata" and lab.samefile(strata_m4.LAB)
            and not strata_m4.ROOT.is_symlink() and strata_m4.PY.is_file(), "expected isolated Strata lab")
    stamp(lab, plan)
    sys.path.insert(0, str(strata_m4.CONTROL))
    try:
        from strata_control import qwen4_family as q
    finally:
        sys.path.pop(0)
    require(Path(q.__file__).samefile(strata_m4.CONTROL / "strata_control/qwen4_family.py"), "different Control")
    probes = []
    for run in plan["runs"]:
        cmd = strata_args(run["profile"].split("-")[1:], "0")
        args = strata_m4.parser().parse_args(cmd[2:])
        require(strata_m4.matched_arm(args), "unexpected Strata preflight profile")
        cfg = strata_m4.launch_profile(q, strata_m4.BUILDS[args.variant], strata_m4.ROOT / args.variant, args)
        try:
            _, evidence = strata_m4.probe_cache(cfg, args.expert_cache, paired=True)
        except strata_m4.Deferred as error:
            evidence = error.args[0]
        probes.append(dict(arm=run["arm"], **evidence))
    ready = all(p["action"] == "load" for p in probes)
    return dict(action="ready" if ready else "defer", plan=plan, probes=probes,
                decision="retain", verified=False, measured=0)


def check_omlx(path, kind, arm, item, engine, rows):
    info = engine["metadata"]
    log = (path / "server.log").read_text(errors="replace")
    profile = paired.profile_kind(kind, arm)
    bits = 4 if profile == "bit4" else 3
    require(info["ple_mode"] == "mmap" and not info.get("draft") and not info.get("kv")
            and info["checkpoint"]["bits"] == bits and info["checkpoint"]["mtp_tensors"] == 0
            and all(r["draft_n"] in (None, 0) and r["draft_n_accepted"] in (None, 0) for r in rows)
            and not any(r.get("segments") for r in engine["requests"]), "effective oMLX")
    if bits == 3:
        high.audit(log, rows, "high" if profile == "hc3-high" else "off")
        require(all(info[k] == dict(down_bits=3, up_bits=3, down_group=64, up_group=64)
                    for k in ("fused_forward", "prefill_forward")), "effective HC3")
    else:
        require("Q4_HC3 " not in log and all(row["reason_chars"] == 0 for row in rows),
                "expected native 4-bit forward without reasoning")
    evidence = dict(kv_bits=16, weight_bits=bits, drafts=0)
    stages = [json.loads(s.removeprefix("Q4_STAGED ")) for s in log.splitlines() if s.startswith("Q4_STAGED ")]
    adaptive = arm == "B" and kind != "hc3-effort"
    if adaptive or bits == 3:
        stage, = stages
        require(stage["peak_bytes"] > 0 and stage["batches"] > 0, "missing staged load")
        evidence.update(staged_peak_bytes=stage["peak_bytes"], batches=stage["batches"])
    if not adaptive:
        require("memory_plan" not in item and "Q4_MEMORY " not in log, "manual override")
        if bits == 3:
            require("offload_bytes" not in stage, "manual offload")
            evidence.update(chunk_bytes=256 << 20)
            slots = 256
        else:
            require(not stages, "different 4-bit baseline")
            slots = 192
    else:
        checked = dict(status="ok", plan="q53")
        record_memory(checked, path / "server.log", 0)
        require(checked["status"] == "ok" and checked["memory_load"] == item["memory_load"]
                and checked["memory_plan"] == item["memory_plan"], "different load plan")
        contexts = checked["memory_context"]
        require(contexts == [dict(prompt_tokens=r["prompt_tokens"], max_tokens=r["limit"], context=4096)
                             for r in rows], "different effective context")
        plan = item["memory_plan"]
        slots = plan["resident_slots"]
        require(plan["action"] == "load" and plan["context"] == 4096 and plan["kv_bits"] == 16
                and plan["chunk_bytes"] in (64 << 20, 128 << 20, 256 << 20)
                and 0 < stage["chunk_bytes"] <= plan["chunk_bytes"] and 8 <= slots <= 256, "staged budget")
        evidence.update(chunk_bytes=stage["chunk_bytes"], planned_chunk_bytes=plan["chunk_bytes"],
                        budget_bytes=stage["budget_bytes"])
    if slots < 256:
        cache = info["expert_cache"]
        require(cache["layers"] == 40 and abs(cache["resident_pct"] - slots * 100 / 256) <= .051,
                "different expert cache")
        counts = [r["expert_cache"] for r in engine["requests"]]
        evidence.update(hits=sum(c["hits"] for c in counts), misses=sum(c["misses"] for c in counts))
    else:
        require(not info.get("expert_cache"), "unexpected residency")
    evidence.update(resident_slots=slots)
    return evidence


def guard(samples, item):
    # Same absolute vetoes as daemon::strata_runtime::metal::System. Also
    # include growth between the pre-launch reading and the first sample.
    stats = paired.memory(item)
    require(len(samples) == item["memory"]["samples"], "incomplete guard")
    last = streak = longest = 0
    for sample in samples:
        require(sample["unix_ms"] > last and sample["pressure"] in (1, 2)
                and type(sample["swap_used_mib"]) in (int, float)
                and math.isfinite(sample["swap_used_mib"]) and sample["swap_used_mib"] >= 0,
                "invalid guard sample")
        last = sample["unix_ms"]
        streak = streak + 1 if sample["pressure"] == 2 else 0
        longest = max(streak, longest)
    baseline = min(stats["swap_start_mib"], samples[0]["swap_used_mib"])
    peak = max(stats["swap_end_mib"], max(s["swap_used_mib"] for s in samples))
    stats.update(longest_warning=longest, swap_peak_mib=max(stats["swap_peak_mib"], peak - baseline))
    return stats


def admission(log, cache):
    evidence, = [json.loads(s.removeprefix(ADMISSION_MARKER))
                 for s in log.splitlines() if s.startswith(ADMISSION_MARKER)]
    slots = cache["requested"]
    keep = evidence["automatic_keep_free_gb"]
    require(evidence["action"] == "load" and evidence["reason"] == "matched_reserve"
            and evidence["pressure"] == 1 and evidence["matched_keep_free_gb"] == 10
            and (keep is None or type(keep) is int and 1 <= keep <= 10)
            and strata_m4.matched_window_fits(evidence["available_bytes"], evidence.get("window_limit_bytes"))
            and evidence["requested_slots"] == slots and 8 <= slots <= 1500
            and evidence["initial_budget_bytes"] == slots * 1_785_856
            and evidence["arena_floor_bytes"] == 3_010_461_696
            and evidence["estimated_kv_bytes"] == 41_943_040, "different GSQ admission")
    return {k: evidence[k] for k in ("initial_budget_bytes", "requested_slots", "available_bytes", "window_limit_bytes",
                                     "automatic_keep_free_gb", "arena_floor_bytes", "estimated_kv_bytes")}


def collect(path, kind, run, tokenizer):
    item, rows, engine = results.attempt(path)
    paired.validate(rows, kind, run["arm"])
    _, *flags = run["profile"].split("-")
    argv = strata_args(flags, "$PORT") if kind == "strata" else mlx_server("mxq", flags, "$PORT")
    require(item["args"] == [str(a).replace(str(ROOT), "$REPO") for a in argv], "different command")
    require(item["status"] == "ok" and item["mode"] == rows[0]["effort"]
            and item["profile"] == run["profile"] and item["plan"] == "q53" and item["watch_exit"] == 0
            and item["watch_target"] == ("metal-worker" if kind == "strata" else "server")
            and not item["critical_sigterm"] and paired.memory(item)["pressure"] < 4,
            "guard or profile")
    for row in rows:
        require(all(type(row[k]) in (int, float) and math.isfinite(row[k]) and row[k] > 0
                    for k in ("decode", "prefill", "ttft", "total_ms")), "timings")
    if kind == "strata":
        # Existing checker binds Control metrics to the command and the Metal worker log.
        try:
            _, report, _ = strata_cache_report.trial(path, "c64" if run["arm"] == "A" else "guarded",
                                                   "q53", strata_cache_report.reference("q53"), 10)
        except strata_cache_report.InvalidTrial:
            raise ValueError("Strata telemetry") from None
        require(engine["measured"]["other_offered"] == 0 and all(
            type(r["draft_n"]) is int and type(r["draft_n_accepted"]) is int for r in rows),
            "unknown draft origin")
        budget = admission((path / "server.log").read_text(errors="replace"), report["cache"])
        effective = dict(budget, cache_slots=report["cache"]["slots"], initial_gib=report["cache"]["gib"],
                         prefill=engine["prefill_chunk"], arena_gb=report["arena"]["gb"],
                         drafts_accepted=engine["measured"]["drafts_accepted"],
                         drafts_offered=engine["measured"]["drafts_offered"],
                         suffix_offered=engine["measured"]["suffix_offered"],
                         chained_offered=engine["measured"]["chained_offered"])
    else:
        effective = check_omlx(path, kind, run["arm"], item, engine, rows)
    visible, valid = [], set()
    for row, raw in zip(rows, results.read(path / "raw.jsonl"), strict=True):
        answer = raw["answer"]
        require(hashlib.sha256(answer.encode()).hexdigest() == row["answer_hash"]
                and bool(answer.strip()) == (row["visible_ms"] is not None), "answer mismatch")
        visible.append(len(tokenizer.encode(answer, add_special_tokens=False).ids))
        if row["id"] in JSON_CASES and valid_json(answer):
            valid.add(row["id"])
    return dict(rows=rows, visible=visible, valid=valid, effective=effective,
                memory=guard(results.read(path / "mem.jsonl"), item))


def review(rows, extra):
    expected = {results.review_key(r) for r in rows if r["score"] is False}
    known = {}
    for archive in (high.OUT, results.OUT):
        for entry in json.loads((archive / "revisao.json").read_text()):
            key = results.review_key(entry)
            if key in expected:
                require(key not in known or known[key]["content"] == entry["content"], "conflicting review")
                known[key] = entry
    prior = list(known.values())
    new = json.loads(extra.read_text()) if extra else []
    missing = expected - {results.review_key(v) for v in prior + new}
    if missing:
        return None, [dict(id=k, answer_hash=h) for k, h in sorted(missing)]
    verdicts = results.reviewed(rows, prior + new)
    require(not any(r["score"] is False and r["visible_ms"] is None and
                    verdicts[results.review_key(r)]["content"] for r in rows), "empty content")
    return verdicts, []


def evaluate(lab, plan, saved, extra):
    require(saved["plan"] == plan, "different campaign")
    trials, paths = [], []
    end = saved["before"]
    for run in plan["runs"]:
        path = lab / "q-runs" / run["run"]
        paths.append(path)
        status = "incomplete" if path.exists() else "missing"
        reason = None
        if (path / "meta.json").exists():
            meta = json.loads((path / "meta.json").read_text())
            start = datetime.fromisoformat(meta["before"]["time"]).timestamp()
            require(start >= end, "overlap or order")
            end = datetime.fromisoformat(meta["after"]["time"]).timestamp()
            require(start <= end <= time.time() and meta["label"] == run["run"], "unexpected attempt")
            known = ("ok", "critical", "deferred", "cancelled", "missing telemetry", "no guard")
            status = meta["status"] if meta["status"] in known else "failed"
            if meta.get("watch_exit") == 42:
                status = "critical"
            if status == "deferred":
                source = meta.get("metal_admission" if plan["kind"] == "strata" else "memory_plan")
                if isinstance(source, dict) and source.get("action") == "defer":
                    if source.get("reason") in ("pressure_not_normal", "pressure_unavailable",
                                                 "arena_floor", "insufficient_matched_reserve",
                                                 "critical_pressure", "insufficient_headroom"):
                        reason = source["reason"]
        trial = dict(arm=run["arm"], status=status)
        if reason:
            trial["reason"] = reason
            if reason == "arena_floor" and plan["kind"] == "strata" and len(source) > 2:
                trial["window"] = strata_m4.window_deferral(source)
        trials.append(trial)
    if any(t["status"] != "ok" for t in trials):
        return dict(paired.decide(trials), plan=plan, runs=trials)
    require(saved["identity"] == fingerprint(lab, plan["kind"]), "changed environment")
    tokenizer = retokenizer(lab, plan["kind"])
    records = []
    for path, run, trial in zip(paths, plan["runs"], trials, strict=True):
        try:
            records.append(collect(path, plan["kind"], run, tokenizer))
        except (OSError, ValueError, TypeError, KeyError, IndexError, OverflowError):
            trial["status"] = "invalid evidence"
    if len(records) != len(trials):
        return dict(paired.decide(trials), plan=plan, runs=trials)
    rows = [r for d in records for r in d["rows"]]
    with tempfile.TemporaryDirectory() as tmp:
        sanitized = Path(tmp) / "q53.jsonl"
        results.write(sanitized, rows)
        subprocess.run([BIN / "compare-muse", "--validate-replay", sanitized, "--context", "4096"], check=True,
                       stdout=subprocess.DEVNULL)
    decisions, missing = review(rows, extra)
    if missing:
        return dict(verified=False, decision="retain", blockers=["review"], pending=missing,
                    attempts=paired.counts(trials))
    for t, d in zip(trials, records):
        # validate() binds both rendered lengths to the archived prompts.
        # Only the reasoning pair changes one template token, never user text.
        offset = int(plan["kind"] == "hc3-effort" and t["arm"] == "B")
        t["signature"] = [(r["prompt_tokens"] + offset, r["cache_n"]) for r in d["rows"]]
        t["answers"] = [r["answer_hash"] for r in d["rows"]]
        rows = d["rows"][1:]
        correct = {r["id"] for r in rows if r["score"] is True}
        t["passed"] = dict(strict=correct, json_valid=d["valid"],
                           content=correct | {r["id"] for r in rows if r["score"] is False
                                              and decisions[results.review_key(r)]["content"]},
                           visible={r["id"] for r in rows if r["visible_ms"] is not None},
                           stopped={r["id"] for r in rows if r["finish"] == "stop"})
        m = paired.metrics(d["rows"], d["visible"], decisions, len(d["valid"]))
        t["metrics"] = dict(m, memory=d["memory"], effective=d["effective"])
    return dict(paired.decide(trials), runs=[t["metrics"] for t in trials], plan=plan,
                identity=saved["identity"])
