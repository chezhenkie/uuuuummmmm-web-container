#!/usr/bin/env python3
"""Host-side helper for screen-fixtures.sh: compares the per-rule
hits, misses and false positives table of a freshly generated
baseline record against the versioned baseline record. The check
run writes its record to scratch, never over the versioned record.
Exit 0 pass, 1 check failed, 2 setup or usage wrong."""
import re
import sys
from pathlib import Path

RULES = [f"S{n}" for n in range(1, 12)]


def parse_table(path):
    rows = {}
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        cells = [c.strip() for c in line.split("|")]
        # leading and trailing pipes leave empty edge cells
        cells = [c for c in cells if c != ""]
        if len(cells) != 5:
            continue
        rule = cells[0]
        if not re.fullmatch(r"S\d+", rule):
            continue
        try:
            rows[rule] = (cells[1], int(cells[2]), int(cells[3]), int(cells[4]))
        except ValueError:
            continue
    return rows


def cmd_compare(generated_file, baseline_file):
    try:
        generated = parse_table(generated_file)
        baseline = parse_table(baseline_file)
    except Exception as exc:
        print(f"FAIL setup cannot read a baseline record: {exc}")
        return 2
    failed = 0
    for name, rows in (("generated", generated), ("baseline", baseline)):
        if set(rows) != set(RULES):
            print(f"FAIL {name} record table rules {sorted(rows)} want S1 to S11")
            failed += 1
    if failed:
        return 1
    for rule in RULES:
        if generated[rule] != baseline[rule]:
            print(
                f"FAIL {rule} generated {generated[rule]} "
                f"baseline {baseline[rule]}"
            )
            failed += 1
    if failed:
        return 1
    hits = sum(v[1] for v in baseline.values())
    misses = sum(v[2] for v in baseline.values())
    fps = sum(v[3] for v in baseline.values())
    print(
        f"PASS generated record matches {Path(baseline_file).name} "
        f"per rule (hits={hits} misses={misses} false_positives={fps})"
    )
    return 0


def main(argv):
    if len(argv) < 4 or argv[1] != "compare":
        print("usage: screen-fixtures-check.py compare <generated> <baseline>")
        return 2
    return cmd_compare(argv[2], argv[3])


if __name__ == "__main__":
    sys.exit(main(sys.argv))
