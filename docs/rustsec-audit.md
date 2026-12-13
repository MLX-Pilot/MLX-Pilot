# RustSec dependency audit

The Rust workflow checks every Git-tracked `Cargo.lock` on pull requests and pushes
to `main`, and on manual runs. The workspace, Tauri desktop and both presentation
plugin guests must each have a lockfile. Git automatically adds new tracked
lockfiles to the audit. The check reads dependencies directly from the lockfiles.

The Ubuntu package job and the runtime release workflow require a successful
audit before building installers. Cargo uses `--locked` for lint, build and test
so those steps cannot silently change the audited dependency graph. The reusable
workflow also runs daily at 09:23 UTC (06:23 Brasília) on the default branch.

## Policy

- Block vulnerabilities of any severity and all `unsound` warnings.
- Report `notice`, `unmaintained` and `yanked` findings without blocking. This
  includes the [Chrono maintenance advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html).
- Fail on missing required files, malformed results, incomplete scans,
  unexpected exit codes, timeouts and database or registry errors.
- Reject expired, invalid, duplicate, ambiguous or unused exceptions.

The script runs cargo-audit 0.23.0 in a temporary directory with an explicit
configuration. Each invocation refreshes the RustSec database with stale data
disallowed. No severity, platform or advisory filters apply. Each lockfile uses
a fresh Cargo home. JSON mode can suppress registry initialization errors, so
the script also verifies sparse index coverage for crates.io dependencies.
Recheck this cache layout and the report schema when upgrading cargo-audit.

## Temporary exceptions

Keep `scripts/security/rustsec-exceptions.json` empty unless a reviewer has
verified the impact, mitigation and reason an upgrade must wait. Add an entry
to the `exceptions` array for one kind, advisory, lockfile, crate and exact
version. The exception stops working at 00:00 UTC on its expiration date.
Remove it as soon as the advisory no longer applies.

Example entry for a hypothetical finding

```json
{
  "kind": "vulnerability",
  "advisory": "RUSTSEC-2026-1234",
  "lockfile": "Cargo.lock",
  "package": "example-crate",
  "version": "1.2.3",
  "reason": "The affected parser is disabled until the upgrade lands",
  "owner": "security-maintainer",
  "expires": "2027-01-15",
  "tracking": "https://github.com/MLX-Pilot/MLX-Pilot/issues/123"
}
```

## Local verification

Use Python 3.11+, Git, Rust stable and network access to crates.io and RustSec.
Run from the repository root.

```sh
cargo install cargo-audit --version '=0.23.0' --locked
python3 -m unittest discover -s scripts/security -p 'test_rustsec_audit.py' -v
report=$(mktemp -d)
echo "Audit reports in $report"
python3 scripts/security/rustsec_audit.py --output "$report"
```

Choose a fresh output directory. Inspect `summary.md` for decisions and
`summary.json` for lockfile SHA-256 hashes, database revisions and details.
Each lockfile has its own `audit.json` and `audit.stderr.log` beneath
`lockfiles/`. Findings count separately in each lockfile. Count unique advisory
IDs when comparing results across projects.

## GitHub verification

Run **Rust** and **Runtime release** on the review branch. Leave **publish**
unchecked. Inspect **RustSec dependency audit / Audit all Rust lockfiles**
and its artifact. The workflow retains audit results for 30 days, including
failed scans. A setup failure before scanning can leave no report.

To enforce the policy on merges, require the RustSec check in the branch rules
for `main`. The daily schedule starts once the workflow reaches the default
branch. This audit leaves npm dependencies and third-party binaries
outside its scope.
