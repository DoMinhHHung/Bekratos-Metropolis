#!/usr/bin/env bash
# Security gate for Cargo.lock (RustSec / cargo-audit).
#   * ANY vulnerability (every severity, therefore HIGH/CRITICAL too) fails the job.
#   * No advisory is ignored: audit configuration files, ignore lists, severity or
#     target filters, and disabled warning kinds are all rejected.
#   * Informational advisories (unmaintained / unsound / yanked) do not block, but a NEW
#     one that is not recorded in the reviewed baseline file DOES fail, so nothing is
#     ever ignored silently. The baseline can never mask a vulnerability.
#   * A missing, empty, truncated or invalid report/database fails closed (exit 2).
# Exit codes: 0 pass, 1 policy failure, 2 tooling/configuration failure (fail closed).
# Usage: security-gate.sh [Cargo.lock] [baseline-file]
set -euo pipefail

LOCK="${1:-Cargo.lock}"
BASELINE="${2:-.github/audit-informational-baseline.txt}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
report="$work/report.json"

fail_closed() { echo "::error::$1 - failing closed"; exit 2; }

# 0. No audit configuration may exist: it could hide advisories without --ignore.
for cfg in .cargo/audit.toml audit.toml "${CARGO_HOME:-$HOME/.cargo}/audit.toml"; do
  [ ! -e "$cfg" ] || fail_closed "audit configuration file '$cfg' exists (ignore lists and filters are not allowed)"
done
[ -f "$LOCK" ] || fail_closed "lockfile '$LOCK' not found"
[ -f "$BASELINE" ] || fail_closed "baseline file '$BASELINE' not found"

# 1. Run the audit. It exits 1 on vulnerabilities (JSON still written) and also on tooling
#    errors (no JSON), so the report is validated instead of trusting the exit code.
cargo audit --file "$LOCK" --json >"$report" 2>"$work/stderr.txt" || true
if ! jq -e '
      (.vulnerabilities | type == "object") and (.vulnerabilities.count | type == "number")
      and (.vulnerabilities.list | type == "array") and (.warnings | type == "object")
      and (.database | type == "object") and (.settings | type == "object")
      and (.lockfile["dependency-count"] | type == "number")' "$report" >/dev/null 2>&1; then
  cat "$work/stderr.txt" >&2 || true
  fail_closed "cargo audit produced no valid JSON report (database fetch failed?)"
fi
[ "$(jq '.database["advisory-count"] // 0' "$report")" -gt 0 ] || fail_closed "advisory database is empty"
[ "$(jq '.lockfile["dependency-count"]' "$report")" -gt 0 ]    || fail_closed "no dependencies were scanned"
jq -e '.settings.ignore == [] and .settings.severity == null
       and (.settings.target_arch | length) == 0 and (.settings.target_os | length) == 0
       and ((["unmaintained","unsound"] - .settings.informational_warnings) | length) == 0' \
   "$report" >/dev/null || fail_closed "audit settings narrow the scan (ignore/severity/target filter/disabled warning kinds)"

rc=0

# 2. Any vulnerability, of any severity, fails.
n_vuln="$(jq '[.vulnerabilities.count, (.vulnerabilities.list | length)] | max' "$report")"
if [ "$n_vuln" -gt 0 ] || [ "$(jq '.vulnerabilities.found' "$report")" != "false" ]; then
  echo "::error::vulnerabilities found in $LOCK"
  jq -r '.vulnerabilities.list[] |
    "  \(.advisory.id)  \(.package.name) \(.package.version)  CVSS=\(.advisory.cvss // "unscored")  patched=\(.versions.patched | join(" , "))  \(.advisory.title)"' "$report"
  rc=1
fi

# 3. Baseline holds informational advisory IDs only, and never a current vulnerability.
if grep -Ev '^\s*(#|$)' "$BASELINE" | grep -Ev '^RUSTSEC-[0-9]{4}-[0-9]{4}(\s+#.*)?$'; then
  fail_closed "baseline contains lines that are not RUSTSEC ids"
fi
{ grep -Eo '^RUSTSEC-[0-9]{4}-[0-9]{4}' "$BASELINE" || true; } | sort -u >"$work/base"
jq -r '.vulnerabilities.list[].advisory.id' "$report" | sort -u >"$work/vuln"
if [ -n "$(comm -12 "$work/base" "$work/vuln")" ]; then
  echo "::error::baseline lists an ID that is currently a vulnerability: $(comm -12 "$work/base" "$work/vuln" | tr '\n' ' ')"
  rc=1
fi

# 4. A new informational advisory (not in the reviewed baseline) fails.
jq -r '[.warnings[][] | .advisory.id] | unique[]' "$report" | sort -u >"$work/cur"
new="$(comm -13 "$work/base" "$work/cur")"
gone="$(comm -23 "$work/base" "$work/cur")"
if [ -n "$new" ]; then
  echo "::error::NEW informational advisories not in the reviewed baseline:"
  jq -r --argjson ids "$(printf '%s\n' "$new" | jq -R . | jq -s .)" '
    .warnings[][] | select(.advisory.id as $i | $ids | index($i)) |
    "  \(.advisory.id)  \(.kind)  \(.package.name) \(.package.version)  \(.advisory.title)"' "$report" | sort -u
  rc=1
fi
[ -z "$gone" ] || echo "::notice::baseline entries no longer reported (prune them): $(echo "$gone" | tr '\n' ' ')"

[ "$rc" -eq 0 ] && echo "security gate: PASS (0 vulnerabilities; informational advisories match the reviewed baseline)"
exit "$rc"
