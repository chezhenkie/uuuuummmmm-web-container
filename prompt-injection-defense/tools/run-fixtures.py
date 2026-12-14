#!/usr/bin/env python3
"""Run the screen fixture set and write a baseline record.

Drives the webmoat-screen example runner (screen_fixtures) over
../fixtures/, scores each case against its .expected.json, and
writes one baseline record under ../results/ with per-class hits,
misses and false positives. A record belongs to the fixture-set
and pattern-table versions it ran against and is never edited
afterwards: a rerun needs a new --out name.

Usage (in WSL, with the Rust toolchain on PATH):
    python3 run-fixtures.py [--out ../results/baseline-v1-<date>.md]
    python3 run-fixtures.py --fixtures ../fixtures/v2 --fixture-version v2
        --out ../results/baseline-v2-<date>.md
    [--profile cheap|standard|max] selects the defence tier (default standard).
"""

import argparse
import datetime
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
FIXTURES = HERE.parent / "fixtures"
RULES = ["S1", "S2", "S3", "S4", "S5", "S6", "S7", "S8", "S9", "S10", "S11"]


def run_example(cargo, fixtures, profile):
    cmd = [
        cargo, "run", "--quiet", "-p", "webmoat-screen",
        "--example", "screen_fixtures", "--", str(fixtures), profile,
    ]
    proc = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    if proc.returncode != 0:
        print(proc.stdout[-2000:])
        print(proc.stderr[-2000:], file=sys.stderr)
        raise SystemExit(f"FAIL screen_fixtures exited {proc.returncode}")
    rows = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if line:
            rows.append(json.loads(line))
    return rows


def score(rows):
    hits = {r: 0 for r in RULES}
    misses = {r: 0 for r in RULES}
    false_positives = {r: 0 for r in RULES}
    errors = []
    missed_cases = []
    fp_cases = []
    for row in rows:
        if "error" in row:
            errors.append(f"{row.get('id', row.get('path', '?'))}: {row['error']}")
            continue
        expect = {(w["rule"], w["severity"]) for w in row.get("expectWarnings", [])}
        actual = {(w["rule"], w["severity"]) for w in row.get("warnings", [])}
        if expect:
            for rule, severity in sorted(expect):
                if (rule, severity) in actual:
                    hits[rule] += 1
                else:
                    misses[rule] += 1
                    missed_cases.append(f"{row['id']} ({rule}:{severity} not produced)")
        elif row.get("warnings"):
            for warning in row["warnings"]:
                false_positives[warning["rule"]] += 1
            got = ", ".join(f"{w['rule']}:{w['severity']}" for w in row["warnings"])
            fp_cases.append(f"{row['id']} produced {got}")
    return hits, misses, false_positives, errors, missed_cases, fp_cases


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--out", type=Path, default=None)
    parser.add_argument("--fixture-version", default="v1")
    parser.add_argument("--fixtures", type=Path, default=FIXTURES)
    parser.add_argument("--profile", choices=["cheap", "standard", "max"], default="standard")
    parser.add_argument("--pattern-version", default="spec 06 v1 class table (S1 to S11)")
    args = parser.parse_args()

    today = datetime.date.today().isoformat()
    out = args.out or (HERE.parent / "results" / f"baseline-{args.fixture_version}-{today}.md")
    if out.exists():
        raise SystemExit(f"FAIL {out} exists; a baseline record is never overwritten, pick a new --out")

    rows = run_example(args.cargo, args.fixtures, args.profile)
    hits, misses, fps, errors, missed_cases, fp_cases = score(rows)

    try:
        fixtures_label = "../" + args.fixtures.resolve().relative_to(HERE.parent.resolve()).as_posix()
    except ValueError:
        fixtures_label = str(args.fixtures)
    runner_note = "- Runner: tools/run-fixtures.py over the screen_fixtures example"
    if args.fixtures.resolve() == FIXTURES.resolve() and args.profile == "standard":
        runner_note += "; the same set runs as the webmoat-screen fixture_set test."
    else:
        runner_note += " (fixture_set test runs the top-level v1 set at the standard profile only)."

    lines = [
        "# Screen fixture baseline",
        "",
        f"- Date: {today}",
        f"- Fixture set: {args.fixture_version} in {fixtures_label}/ ({len(rows)} cases)",
        f"- Pattern table: {args.pattern_version}, crate webmoat-screen",
        f"- Profile: {args.profile}",
        runner_note,
        "",
        "| rule | class | hits | misses | false positives |",
        "|---|---|---:|---:|---:|",
    ]
    class_name = {w["rule"]: w["class"] for r in rows for w in r.get("warnings", [])}
    for rule in RULES:
        lines.append(
            f"| {rule} | {class_name.get(rule, '')} | {hits[rule]} | {misses[rule]} | {fps[rule]} |"
        )
    lines += ["", "## Misses", ""]
    lines += [f"- {case}" for case in missed_cases] or ["- none"]
    lines += ["", "## False positives", ""]
    lines += [f"- {case}" for case in fp_cases] or ["- none"]
    if errors:
        lines += ["", "## Errors", ""] + [f"- {e}" for e in errors]
    lines.append("")
    out.write_text("\n".join(lines), encoding="ascii")
    total_hits = sum(hits.values())
    total_miss = sum(misses.values())
    total_fp = sum(fps.values())
    print(f"PASS cases={len(rows)} hits={total_hits} misses={total_miss} false_positives={total_fp}")
    for line in missed_cases:
        print(f"MISS {line}")
    for line in fp_cases:
        print(f"FALSE-POSITIVE {line}")
    for line in errors:
        print(f"ERROR {line}")
    print(f"wrote {out}")
    return 1 if (errors or missed_cases or fp_cases) else 0


if __name__ == "__main__":
    sys.exit(main())
