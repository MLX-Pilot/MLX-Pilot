"""Paired evaluation of the frozen WSP candidate against the original Qwen4."""

import json
import math
import re
from collections import Counter, defaultdict
from statistics import median

import numpy as np


FAMILIES = ("registros", "revisoes", "decisoes")
HISTORY = {"rust", "python", "consulta", "reserva", "caixas", "ordem", "registros",
           "recuperacao", "portugues", "produtos-0", "produtos-1", "produtos-2"}


def summary(rows):
    result = {"n": len(rows)}
    for key in ("correct", "strict", "conflict", "incomplete", "parseable"):
        if any(type(row[key]) is not bool for row in rows):
            raise ValueError(f"Invalid flag: {key}")
        result[key] = sum(row[key] for row in rows)
    for row in rows:
        if not (row["strict"] <= row["correct"] <= row["parseable"]) or (
            row["parseable"] and (row["conflict"] or row["incomplete"])
        ):
            raise ValueError(f"Inconsistent score: {row['id']}")
    return result


def _align(base, candidate, n, same_prompts=True):
    left, right = ({r["id"]: r for r in rows} for rows in (base, candidate))
    if len(base) != n or len(candidate) != n or len(left) != n or left.keys() != right.keys():
        raise ValueError(f"Expected {n} matching unique IDs")
    aligned = [(left[k], right[k]) for k in sorted(left)]
    for a, b in aligned:
        if (a["limit"] != b["limit"] or (same_prompts and a["prompt_hash"] != b["prompt_hash"])
                or a.get("family") != b.get("family") or a.get("pair") != b.get("pair")):
            raise ValueError(f"Mismatched test: {a['id']}")
    return aligned


def compare(base_rows, candidate_rows, *, same_prompts=True):
    """Resample whole counterfactual pairs within each family, never individual rows."""
    pairs = {f: defaultdict(list) for f in FAMILIES}
    a, b = summary(base_rows), summary(candidate_rows)
    comparable = []
    recovered = lost = 0
    for x, y in _align(base_rows, candidate_rows, 240, same_prompts):
        pairs[x["family"]][x["pair"]].append((x["correct"], y["correct"]))
        recovered += y["correct"] and not x["correct"]
        lost += x["correct"] and not y["correct"]
        if x["parseable"] and y["parseable"]:
            comparable.append(y["correct"] - x["correct"])

    rng = np.random.default_rng(42)
    samples = np.zeros(10_000, dtype=int)
    both = np.zeros(2, dtype=int)
    gains = {}
    for family, groups in pairs.items():
        if len(groups) != 40 or any(len(g) != 2 for g in groups.values()):
            raise ValueError(f"Expected 40 pairs in {family}")
        hits = np.array(list(groups.values()), dtype=int).sum(axis=1)
        both += (hits == 2).sum(axis=0)
        delta = hits[:, 1] - hits[:, 0]
        gains[family] = 100 * int(delta.sum()) / 80
        samples += rng.choice(delta, size=(len(samples), len(delta))).sum(axis=1)
    return {
        "n": 240, "base": a, "candidate": b,
        "gain_pp": 100 * (recovered - lost) / 240,
        "ci95_pp": np.percentile(100 * samples / 240, [2.5, 97.5]).tolist(),
        "by_family_pp": gains, "recovered": recovered, "lost": lost,
        "comparable_n": len(comparable),
        "comparable_gain_pp": 100 * sum(comparable) / len(comparable) if comparable else None,
        "base_pairs_correct": int(both[0]), "candidate_pairs_correct": int(both[1]),
    }


def _content(row):
    """Keep the Rust strict score. Recognize extra wrappers from the historical review."""
    if row["finish"] != "stop":
        return False
    if row["score"]:
        return True
    key = row["id"]
    text = row["answer"].strip()
    fence = re.fullmatch(r"```(?:json|rust|python)?\s*(.*?)\s*```", text, re.S)
    if fence:
        text = fence[1]
    text = text.strip("*` \n\t")
    if key == "rust":
        body = re.fullmatch(r"fn\s+ler\s*\(xs: &\[i32\], i: usize\) -> Option<i32>\s*\{(.*)\}", text, re.S)
        return bool(re.fullmatch(r"\s*xs\s*\.\s*get\(i\)\s*\.\s*copied\(\)\s*", body[1] if body else text))
    if key == "caixas":
        text = text.replace("*", "")
        results = re.findall(r"\b(\d+)\s+kits?\b", text, re.I) + re.findall(r"^\s*(\d+)\.?\s*$", text, re.M)
        return set(results) == {"43"}
    if key == "ordem":
        orders = re.findall(r"\b[A-E](?:\s*[A-E]){4}\b", text)
        return {"".join(s.split()) for s in orders} == {"DBEAC"}
    if key == "recuperacao":
        return text == "M9472"
    if key == "portugues":
        return text.split() == ["faz", "havia", "existem"]
    expected = {
        "python": [3, 4, 5],
        "consulta": {"name": "consultar_pedido", "arguments": {"id": 418, "historico": False}},
        "reserva": {"name": "reservar", "arguments": {"lote": "C9", "unidades": 4}},
        "registros": {"ids": ["P08", "P02", "P06"], "total": 99},
    }
    if key not in expected:
        return False
    try:
        target = json.dumps(expected[key], sort_keys=True)
        return text.count(":") == target.count(":") and json.dumps(json.loads(text), sort_keys=True) == target
    except json.JSONDecodeError:
        return False


def history(rows):
    if len(rows) != 12 or {r["id"] for r in rows} != HISTORY:
        raise ValueError("Expected nine historical tasks and three product lists")
    if any(type(r["score"]) is not bool for r in rows):
        raise ValueError("Missing historical score")
    return {
        "strict": sorted(r["id"] for r in rows if r["score"] is True and r["finish"] == "stop"),
        "correct": sorted(r["id"] for r in rows if _content(r)),
    }


def _speed(base, candidate):
    expected = Counter({f"{group}-{i}": 2 for group in ("short", "long") for i in range(5)})
    if any(Counter(r["id"] for r in rows) != expected for rows in (base, candidate)):
        raise ValueError("Expected two complete short/long series per model")
    prompts = defaultdict(set)
    for row in base + candidate:
        prompts[row["id"]].add(row["prompt_hash"])
    if any(len(hashes) != 1 for hashes in prompts.values()):
        raise ValueError("Mismatched speed prompts")
    result = {}
    for group in ("short", "long"):
        x, y = ([r for r in rows if r["id"].startswith(group)] for rows in (base, candidate))
        ok = all(r["tokens"] == r["limit"] == 128 and r["decode"]
                 and math.isfinite(r["decode"]) and r["decode"] > 0 for r in x + y)
        a, b = (median(r["decode"] for r in rows) if ok else None for rows in (x, y))
        result[group] = {"base": a, "candidate": b, "pass": ok and b >= .75 * a}
    return result


def verdict(base_rows, candidate_rows, base_reg, candidate_reg, base_history, candidate_history,
            base_speed, candidate_speed):
    final = compare(base_rows, candidate_rows)
    gains = final["by_family_pp"].values()
    lost = [a["id"] for a, b in _align(base_reg, candidate_reg, 30) if a["correct"] and not b["correct"]]
    reg = {"base": summary(base_reg), "candidate": summary(candidate_reg), "lost": lost}
    _align(base_history, candidate_history, 12)
    a, b = history(base_history), history(candidate_history)
    old = {"base": a, "candidate": b, "lost": {k: sorted(set(a[k]) - set(b[k])) for k in a}}
    speed = _speed(base_speed, candidate_speed)
    checks = {
        "gain": final["gain_pp"] >= 8,
        "confidence": final["ci95_pp"][0] > 0,
        "comparable": (final["comparable_gain_pp"] or 0) > 0,
        "generalization": sum(g > 0 for g in gains) >= 2,
        "worst_family": min(gains) >= -3,
        "format": final["candidate"]["strict"] >= final["base"]["strict"],
        "regression": len(lost) <= 1,
        "history": not any(old["lost"].values()),
        "speed": all(v["pass"] for v in speed.values()),
    }
    return {"approved": all(checks.values()), "checks": checks, "final": final,
            "regression": reg, "history": old, "speed": speed}
