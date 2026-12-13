#!/usr/bin/env python3
"""Audit every tracked Cargo.lock and enforce a fail-closed RustSec policy."""

import argparse
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from urllib.parse import urlsplit

VERSION = "0.23.0"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CONFIG = """\
[advisories]
ignore = []
informational_warnings = ["notice", "unmaintained", "unsound"]
[database]
fetch = true
stale = false
[output]
deny = []
quiet = false
[yanked]
enabled = true
update_index = true
"""
REQUIRED = frozenset(
    {
        "Cargo.lock",
        "apps/desktop-ui/src-tauri/Cargo.lock",
        "plugins/presentation-studio/guest/Cargo.lock",
        "plugins/presentation-templates/guest/Cargo.lock",
    }
)
WARNINGS = {"notice", "unmaintained", "unsound", "yanked"}
BLOCKING = {"vulnerability", "unsound"}
ADVISORY = re.compile(r"RUSTSEC-\d{4}-\d{4,}\Z")
FIELDS = {"kind", "advisory", "lockfile", "package", "version", "reason", "owner", "expires", "tracking"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def discover(root):
    raw = subprocess.check_output(["git", "ls-files", "-z", "--cached"], cwd=root)
    locks = sorted(
        {os.fsdecode(p) for p in raw.split(b"\0") if p and Path(os.fsdecode(p)).name == "Cargo.lock"}
    )
    require(REQUIRED <= set(locks), f"Missing required lockfiles: {sorted(REQUIRED - set(locks))}")
    return locks


def load_policy(path, locks, today):
    data = json.loads(path.read_text(encoding="utf-8"))
    require(
        isinstance(data, dict) and set(data) == {"schema", "exceptions"} and data["schema"] == 1,
        "Invalid policy schema",
    )
    require(isinstance(data["exceptions"], list), "exceptions must be a list")
    result = {}
    for row in data["exceptions"]:
        require(isinstance(row, dict) and set(row) == FIELDS, "Invalid exception fields")
        require(
            all(isinstance(v, str) and v.strip() == v and v for v in row.values()),
            "Empty or invalid exception field",
        )
        require(
            row["kind"] in BLOCKING and ADVISORY.fullmatch(row["advisory"]), "Invalid exception kind/advisory"
        )
        require(row["lockfile"] in locks, "Exception lockfile not tracked")
        tracking = urlsplit(row["tracking"])
        require(
            tracking.scheme == "https"
            and tracking.hostname
            and not any(c.isspace() for c in row["tracking"]),
            "Exception needs HTTPS tracking URL",
        )
        expires = dt.date.fromisoformat(row["expires"])
        require(
            expires.isoformat() == row["expires"] and expires > today, f"Expired exception: {row['advisory']}"
        )
        key = tuple(row[k] for k in ("kind", "advisory", "lockfile", "package", "version"))
        require(key not in result, f"Duplicate exception: {key}")
        result[key] = row
    return result


def parse_report(data, returncode, package_count):
    require(isinstance(data, dict), "Invalid audit JSON")
    database = data["database"]
    require(
        type(database["advisory-count"]) is int
        and database["advisory-count"] > 0
        and isinstance(database["last-commit"], str)
        and re.fullmatch(r"[a-fA-F0-9]{40}", database["last-commit"])
        and dt.datetime.fromisoformat(database["last-updated"]).tzinfo is not None,
        "Missing advisory DB provenance",
    )
    count = data["lockfile"]["dependency-count"]
    require(type(count) is int and count == package_count, "Lockfile package count mismatch")
    settings = data["settings"]
    require(
        settings["ignore"] == []
        and settings["target_arch"] == []
        and settings["target_os"] == []
        and settings["severity"] is None
        and set(settings["informational_warnings"]) == WARNINGS - {"yanked"},
        "Audit filters or informational categories differ from policy",
    )
    info = data["vulnerabilities"]
    vulns = info["list"]
    require(
        isinstance(vulns, list)
        and type(info["count"]) is int
        and info["count"] == len(vulns)
        and info["found"] is bool(vulns),
        "Inconsistent vulnerability report",
    )
    warnings = data["warnings"]
    require(isinstance(warnings, dict) and set(warnings) <= WARNINGS, "Unknown warning category")
    # No --deny flags: 1 means vulnerabilities, not informational warnings.
    require(returncode == int(bool(vulns)), f"Unexpected cargo-audit exit status {returncode}")
    findings = []
    for kind, items in [("vulnerability", vulns), *warnings.items()]:
        require(isinstance(items, list), f"Invalid {kind} findings")
        for item in items:
            pkg = item["package"]
            require(
                isinstance(pkg["name"], str)
                and pkg["name"]
                and isinstance(pkg["version"], str)
                and pkg["version"],
                "Invalid package identity",
            )
            advisory = item["advisory"]
            if kind == "yanked":
                require(advisory is None, "Unexpected advisory for yanked package")
            else:
                require(
                    ADVISORY.fullmatch(advisory["id"])
                    and advisory["package"] == pkg["name"]
                    and advisory["informational"] == (None if kind == "vulnerability" else kind),
                    "Advisory does not match package or finding type",
                )
            require(
                kind == "vulnerability" or (item["kind"] == kind and not item.get("denied", False)),
                "Unexpected warning kind or denied flag",
            )
            findings.append(
                {
                    "kind": kind,
                    "advisory": advisory["id"] if advisory else None,
                    "package": pkg["name"],
                    "version": pkg["version"],
                    "source": pkg.get("source"),
                    "title": advisory.get("title", "") if advisory else "Yanked crate",
                }
            )
    return database, findings


def scan(root, lock, out, binary, isolated):
    path = root / lock
    require(
        path.is_file() and path.resolve() == path and not path.is_symlink(),
        f"Missing or symlink lockfile: {lock}",
    )
    raw = path.read_bytes()
    packages = tomllib.loads(raw.decode("utf-8"))["package"]
    count = len(packages)
    require(count > 0, "Empty Cargo.lock")
    directory = out / "lockfiles" / Path(lock).parent
    directory.mkdir(parents=True, exist_ok=True)
    cmd = [
        binary,
        "audit",
        "--json",
        "--color",
        "never",
        "--db",
        str(isolated / "advisory-db"),
        "--file",
        str(path),
    ]
    # In JSON mode cargo-audit 0.23 can silently skip the entire registry on
    # initialization failure. Require a fresh sparse index entry for each crate.
    with tempfile.TemporaryDirectory(dir=isolated) as home:
        try:
            result = subprocess.run(
                cmd, cwd=isolated, env={**os.environ, "CARGO_HOME": home}, capture_output=True, timeout=600
            )
        except subprocess.TimeoutExpired as exc:
            (directory / "audit.json").write_bytes(exc.stdout or b"")
            (directory / "audit.stderr.log").write_bytes((exc.stderr or b"") + str(exc).encode())
            raise
        (directory / "audit.json").write_bytes(result.stdout)
        (directory / "audit.stderr.log").write_bytes(result.stderr)
        require(
            not result.stderr.strip(),
            f"cargo-audit reported an error, see {directory.relative_to(out)}/audit.stderr.log",
        )
        expected = {p["name"].lower() for p in packages if p.get("source") == CRATES_IO}
        index = Path(home) / "registry/index"
        cached = {p.name.lower() for p in index.rglob("*") if p.is_file()}
        require(expected <= cached, f"Incomplete crates.io index for {len(expected - cached)} packages")
    require(path.read_bytes() == raw, "Lockfile changed during audit")
    database, findings = parse_report(json.loads(result.stdout), result.returncode, count)
    return {
        "lockfile": lock,
        "sha256": hashlib.sha256(raw).hexdigest(),
        "packages": count,
        "database": database,
        "findings": findings,
        "exit_code": result.returncode,
    }


def evaluate(report, exceptions, used):
    for finding in report["findings"]:
        key = (
            finding["kind"],
            finding["advisory"],
            report["lockfile"],
            finding["package"],
            finding["version"],
        )
        if finding["kind"] not in BLOCKING:
            finding["decision"] = "informational"
        elif key in exceptions:
            # An exception must not silently extend to multiple package sources.
            require(key not in used, f"Ambiguous duplicate exception match: {key}")
            used.add(key)
            finding["decision"] = "excepted"
            finding["exception"] = exceptions[key]
        else:
            finding["decision"] = "blocked"


def render(summary):
    def esc(value):
        return (
            str(value)
            .replace("&", "&amp;")
            .replace("<", "&lt;")
            .replace(">", "&gt;")
            .replace("|", "\\|")
            .replace("\n", " ")
            .replace("\r", " ")
        )

    lines = [
        "# RustSec dependency audit",
        "",
        f"**Result: {summary['status'].upper()}**",
        "",
        "| Lockfile | Packages | Blocked | Excepted | Informational |",
        "|---|---:|---:|---:|---:|",
    ]
    for report in summary["reports"]:
        decisions = [f["decision"] for f in report["findings"]]
        lines.append(
            f"| {esc(report['lockfile'])} | {report['packages']} | {decisions.count('blocked')} | {decisions.count('excepted')} | {decisions.count('informational')} |"
        )
    for report in summary["reports"]:
        lines += [
            "",
            f"## {esc(report['lockfile'])}",
            f"Advisory DB: `{esc(report['database']['last-commit'])}`",
        ]
        for f in report["findings"]:
            lines.append(
                f"- **{esc(f['decision'])}** — {esc(f['kind'])}: {esc(f['advisory'] or 'yanked')} — {esc(f['package'])} {esc(f['version'])}: {esc(f['title'])}"
            )
            if "exception" in f:
                e = f["exception"]
                lines.append(
                    f"  - Owner: {esc(e['owner'])}; expires: {esc(e['expires'])}; reason: {esc(e['reason'])}; tracking: {esc(e['tracking'])}"
                )
    if summary["errors"]:
        lines += ["", "## Audit/policy errors", *[f"- {esc(e)}" for e in summary["errors"]]]
    return "\n".join(lines) + "\n"


def run(root, out, executable="cargo-audit"):
    out.mkdir(parents=True, exist_ok=True)
    summary = {
        "schema": 1,
        "tool_version": VERSION,
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(),
        "lockfiles": [],
        "reports": [],
        "errors": [],
    }
    used = set()
    exceptions = {}
    try:
        locks = discover(root)
        summary["lockfiles"] = locks
        try:
            exceptions = load_policy(
                root / "scripts/security/rustsec-exceptions.json",
                locks,
                dt.datetime.now(dt.timezone.utc).date(),
            )
        except Exception as exc:
            summary["errors"].append(f"Policy: {exc}")
        binary = shutil.which(executable)
        require(binary, "cargo-audit executable not found")
        binary = str(Path(binary).resolve())
        with tempfile.TemporaryDirectory(prefix="mlx-rustsec-") as tmp:
            isolated = Path(tmp)
            (isolated / ".cargo").mkdir()
            # Explicit config prevents local/user config from suppressing advisories.
            (isolated / ".cargo/audit.toml").write_text(CONFIG, encoding="utf-8")
            version = subprocess.check_output(
                [binary, "--version"], cwd=isolated, timeout=30, text=True
            ).strip()
            require(version.split()[-1:] == [VERSION], f"Unexpected cargo-audit version: {version}")
            for lock in locks:
                try:
                    report = scan(root, lock, out, binary, isolated)
                    evaluate(report, exceptions, used)
                    summary["reports"].append(report)
                except Exception as exc:
                    summary["errors"].append(f"{lock}: {exc}")
    except Exception as exc:
        summary["errors"].append(str(exc))
    for key in sorted(set(exceptions) - used):
        summary["errors"].append(f"Unused exception: {key}")
    blocked = any(f["decision"] == "blocked" for r in summary["reports"] for f in r["findings"])
    summary["status"] = (
        "failed"
        if blocked or summary["errors"] or len(summary["reports"]) != len(summary["lockfiles"])
        else "passed"
    )
    write_json(out / "summary.json", summary)
    markdown = render(summary)
    (out / "summary.md").write_text(markdown, encoding="utf-8")
    print(markdown)
    return int(summary["status"] != "passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    status = run(args.root.resolve(), args.output.resolve())
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as stream:
            stream.write((args.output / "summary.md").read_text(encoding="utf-8"))
    return status


if __name__ == "__main__":
    sys.exit(main())
