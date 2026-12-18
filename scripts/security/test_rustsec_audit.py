import contextlib
import datetime as dt
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import rustsec_audit as audit


ID = "RUSTSEC-2026-1234"
CHRONO = "RUSTSEC-2026-0543"


def finding(kind="vulnerability", advisory=ID, name="example", version="1.0.0"):
    item = {
        "advisory": {
            "id": advisory,
            "title": "Example",
            "package": name,
            "informational": None if kind == "vulnerability" else kind,
        },
        "package": {"name": name, "version": version},
    }
    if kind != "vulnerability":
        item["kind"] = kind
    if kind == "yanked":
        item["advisory"] = None
    return item


def report(vulns=None, warnings=None):
    vulns = vulns or []
    return {
        "database": {"advisory-count": 1000, "last-commit": "a" * 40, "last-updated": "2026-12-12T00:00:00Z"},
        "lockfile": {"dependency-count": 1},
        "settings": {
            "ignore": [],
            "target_arch": [],
            "target_os": [],
            "severity": None,
            "informational_warnings": ["notice", "unmaintained", "unsound"],
        },
        "vulnerabilities": {"found": bool(vulns), "count": len(vulns), "list": vulns},
        "warnings": warnings or {},
    }


class AuditTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.out = self.root / "reports"
        subprocess.run(["git", "init", "-q", str(self.root)], check=True)
        for lock in audit.REQUIRED:
            self.add_lock(lock)
        self.policy = self.root / "scripts/security/rustsec-exceptions.json"
        self.policy.parent.mkdir(parents=True)
        self.set_policy([])
        self.lock = sorted(audit.REQUIRED)[0]

    def add_lock(self, lock):
        path = self.root / lock
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text('version = 4\n[[package]]\nname = "example"\nversion = "1.0.0"\n', encoding="utf-8")
        subprocess.run(["git", "add", "--", lock], cwd=self.root, check=True)

    def set_policy(self, exceptions):
        self.policy.write_text(json.dumps({"schema": 1, "exceptions": exceptions}), encoding="utf-8")

    def exception(self, **changes):
        row = {
            "kind": "vulnerability",
            "advisory": ID,
            "lockfile": self.lock,
            "package": "example",
            "version": "1.0.0",
            "reason": "API not reachable after review",
            "owner": "security",
            "expires": (dt.datetime.now(dt.timezone.utc).date() + dt.timedelta(days=30)).isoformat(),
            "tracking": "https://github.com/MLX-Pilot/MLX-Pilot/issues/1",
        }
        return row | changes

    def execute(self, responses=None):
        responses = responses or {}
        original = subprocess.run
        calls = []

        binary = str(self.root / "fake-cargo-audit")

        def fake(cmd, *args, **kwargs):
            if cmd[0] != binary:
                return original(cmd, *args, **kwargs)
            if cmd[1:] == ["--version"]:
                return subprocess.CompletedProcess(cmd, 0, stdout="cargo-audit 0.23.0\n")
            lock = Path(cmd[cmd.index("--file") + 1]).relative_to(self.root).as_posix()
            calls.append(lock)
            self.assertNotIn("--ignore", cmd)
            self.assertNotIn("--no-fetch", cmd)
            self.assertNotEqual(kwargs["cwd"], self.root)
            data, rc, stderr = responses.get(lock, (report(), 0, b""))
            if isinstance(data, Exception):
                raise data
            return subprocess.CompletedProcess(
                cmd, rc, stdout=data if isinstance(data, bytes) else json.dumps(data).encode(), stderr=stderr
            )

        with (
            patch.object(audit.shutil, "which", return_value=binary),
            patch.object(audit.subprocess, "run", side_effect=fake),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            rc = audit.run(self.root, self.out)
        return rc, json.loads((self.out / "summary.json").read_text()), calls

    def test_all_four_and_future_lockfiles(self):
        self.add_lock("future/guest/Cargo.lock")
        rc, summary, calls = self.execute()
        self.assertEqual(rc, 0)
        self.assertEqual(set(calls), audit.REQUIRED | {"future/guest/Cargo.lock"})
        self.assertEqual(len(summary["reports"]), 5)
        self.assertEqual(len(list((self.out / "lockfiles").rglob("audit.json"))), 5)

    def test_untracked_lockfile_not_audited(self):
        (self.root / "tmp").mkdir()
        (self.root / "tmp/Cargo.lock").touch()
        self.assertEqual(set(self.execute()[2]), audit.REQUIRED)

    def test_missing_lock_fails(self):
        subprocess.run(["git", "rm", "-f", "--", self.lock], cwd=self.root, check=True, capture_output=True)
        rc, summary, _ = self.execute()
        self.assertEqual(rc, 1)
        self.assertIn("Missing required lockfiles", str(summary["errors"]))

    def test_vulnerability_blocks_and_scans_remaining(self):
        rc, summary, calls = self.execute({self.lock: (report([finding()]), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertEqual(set(calls), audit.REQUIRED)
        self.assertEqual(summary["reports"][0]["findings"][0]["decision"], "blocked")

    def test_chrono_and_other_informational_warnings(self):
        w = {
            "unmaintained": [finding("unmaintained", CHRONO, "chrono")],
            "notice": [finding("notice")],
            "yanked": [finding("yanked")],
        }
        rc, summary, _ = self.execute({self.lock: (report(warnings=w), 0, b"")})
        self.assertEqual(rc, 0)
        self.assertEqual([f["decision"] for f in summary["reports"][0]["findings"]], ["informational"] * 3)
        self.assertIn(CHRONO, (self.out / "summary.md").read_text())

    def test_unsound_blocks(self):
        rc, summary, _ = self.execute(
            {self.lock: (report(warnings={"unsound": [finding("unsound")]}), 0, b"")}
        )
        self.assertEqual(rc, 1)
        self.assertEqual(summary["reports"][0]["findings"][0]["decision"], "blocked")

    def test_justified_exception_is_visible(self):
        self.set_policy([self.exception()])
        rc, summary, _ = self.execute({self.lock: (report([finding()]), 1, b"")})
        self.assertEqual(rc, 0)
        self.assertEqual(summary["reports"][0]["findings"][0]["decision"], "excepted")
        self.assertIn("API not reachable", (self.out / "summary.md").read_text())

    def test_exception_not_global(self):
        self.set_policy([self.exception()])
        other = sorted(audit.REQUIRED)[1]
        rc, summary, _ = self.execute(
            {self.lock: (report([finding()]), 1, b""), other: (report([finding()]), 1, b"")}
        )
        self.assertEqual(rc, 1)
        self.assertEqual(summary["reports"][1]["findings"][0]["decision"], "blocked")

    def test_exception_not_valid_for_different_version(self):
        self.set_policy([self.exception()])
        rc, summary, _ = self.execute({self.lock: (report([finding(version="2.0.0")]), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertIn("Unused exception", str(summary["errors"]))

    def test_expired_exception(self):
        self.set_policy([self.exception(expires="2020-01-01")])
        rc, summary, calls = self.execute({self.lock: (report([finding()]), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertIn("Expired exception", str(summary["errors"]))
        self.assertEqual(set(calls), audit.REQUIRED)

    def test_unused_exception_fails(self):
        self.set_policy([self.exception()])
        self.assertEqual(self.execute()[0], 1)

    def test_expires_today_utc(self):
        today = dt.datetime.now(dt.timezone.utc).date().isoformat()
        self.set_policy([self.exception(expires=today)])
        rc, summary, _ = self.execute({self.lock: (report([finding()]), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertIn("Expired exception", str(summary["errors"]))

    def test_missing_tracking_host(self):
        self.set_policy([self.exception(tracking="https://")])
        rc, summary, _ = self.execute({self.lock: (report([finding()]), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertIn("HTTPS tracking URL", str(summary["errors"]))

    def test_missing_registry_index_fails_even_with_clean_json(self):
        with (self.root / self.lock).open("a", encoding="utf-8") as stream:
            stream.write(f'source = "{audit.CRATES_IO}"\n')
        rc, summary, _ = self.execute()
        self.assertEqual(rc, 1)
        self.assertIn("Incomplete crates.io index", str(summary["errors"]))

    def test_registry_lookup_error_fails_even_with_clean_json(self):
        stderr = b"error: couldn't check if the package is yanked"
        rc, _, _ = self.execute({self.lock: (report(), 0, stderr)})
        self.assertEqual(rc, 1)
        self.assertEqual((self.out / "lockfiles/audit.stderr.log").read_bytes(), stderr)

    def test_unsound_cannot_be_reported_as_notice(self):
        warning = finding("notice")
        warning["advisory"]["informational"] = "unsound"
        rc, summary, _ = self.execute({self.lock: (report(warnings={"notice": [warning]}), 0, b"")})
        self.assertEqual(rc, 1)
        self.assertIn("finding type", str(summary["errors"]))

    def test_mock_audits_do_not_write_github_summary(self):
        path = self.root / "step.md"
        with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(path)):
            self.execute()
        self.assertFalse(path.exists())

    def test_invalid_and_duplicate_exceptions(self):
        for rows in (
            [self.exception(reason="")],
            [self.exception(), self.exception()],
            [self.exception(advisory="*")],
        ):
            with self.subTest(rows=rows):
                self.set_policy(rows)
                self.assertEqual(self.execute()[0], 1)

    def test_duplicate_matching_findings_fail(self):
        self.set_policy([self.exception()])
        self.assertEqual(self.execute({self.lock: (report([finding(), finding()]), 1, b"")})[0], 1)

    def test_operational_failure_does_not_pass(self):
        for data, code, stderr in [
            (b"", 1, b"DB offline"),
            (b"{", 0, b""),
            (report(), 1, b"unknown"),
            (report(), 2, b""),
            (report(), 0, b"couldn't update crates.io index"),
        ]:
            with self.subTest(code=code, stderr=stderr):
                rc, summary, calls = self.execute({self.lock: (data, code, stderr)})
                self.assertEqual(rc, 1)
                self.assertEqual(set(calls), audit.REQUIRED)
                self.assertTrue(summary["errors"])

    def test_invalid_report_schema_fails(self):
        mutations = [
            ("database", {}),
            ("lockfile", {"dependency-count": 2}),
            ("vulnerabilities", {"found": False, "count": 1, "list": []}),
            ("warnings", {"unknown": []}),
        ]
        for key, value in mutations:
            with self.subTest(key=key):
                data = report()
                data[key] = value
                self.assertEqual(self.execute({self.lock: (data, 0, b"")})[0], 1)

    def test_filters_rejected(self):
        data = report()
        data["settings"]["ignore"] = [ID]
        self.assertEqual(self.execute({self.lock: (data, 0, b"")})[0], 1)

    def test_real_lockfile_not_modified(self):
        before = (self.root / self.lock).read_bytes()
        self.execute()
        self.assertEqual(before, (self.root / self.lock).read_bytes())

    def test_timeout_fails_and_other_locks_scanned(self):
        rc, summary, calls = self.execute({self.lock: (subprocess.TimeoutExpired("audit", 600), 1, b"")})
        self.assertEqual(rc, 1)
        self.assertEqual(set(calls), audit.REQUIRED)
        self.assertIn("timed out", str(summary["errors"]))
        self.assertIn("timed out", (self.out / "lockfiles/audit.stderr.log").read_text())


if __name__ == "__main__":
    unittest.main()
