#!/usr/bin/env bash
# Phase 5 screen-fixtures check (spec 06 fixture baseline): invokes
# prompt-injection-defense/tools/run-fixtures.py, which drives the
# webmoat-screen screen_fixtures example over the versioned fixture
# set and scores it per class, then compares the generated record
# table (hits, misses and false positives per rule) against the
# versioned baseline record in prompt-injection-defense/results/.
# The generated record goes to the scratch workdir: this check
# never writes over a versioned baseline. The screen is
# platform-independent logic, so the check runs under the Linux
# entry point (including through run-windows.ps1) with the Rust
# toolchain in WSL. Entry: run-linux.sh screen-fixtures, or
# run-windows.ps1 screen-fixtures. Exit 0 pass, 1 check failed,
# 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
REPO=$PWD
SMOKE_DIR="$REPO/e2e-smoke-tests/smoke"
RUNNER="prompt-injection-defense/tools/run-fixtures.py"
BASELINE="prompt-injection-defense/results/baseline-v1-2026-12-11.md"
mkdir -p "$REPO/scratch"
WORK=$(mktemp -d "$REPO/scratch/screen-fixtures.XXXXXX")
echo "screen-fixtures workdir $WORK"

die_setup() { echo "FAIL setup $*"; exit 2; }
die_check() { echo "FAIL $*"; exit 1; }

tail_file() {
  echo "--- tail $1"
  tail -n 40 "$1" 2>/dev/null || true
}

PY=""
setup_env() {
  PY=$(command -v python3 || true)
  if [ -z "$PY" ]; then
    die_setup "python3 not found on PATH"
  fi
  local cargo_bin=""
  cargo_bin=$(command -v cargo || true)
  if [ -z "$cargo_bin" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
  fi
  if [ -z "$cargo_bin" ]; then
    die_setup "cargo not found - install the Rust toolchain in WSL"
  fi
  CARGO_BIN=$cargo_bin
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/wm-target}"
  if [ ! -f "$REPO/$RUNNER" ]; then
    die_setup "fixture runner missing at $RUNNER"
  fi
  if [ ! -d "$REPO/prompt-injection-defense/fixtures" ]; then
    die_setup "fixtures dir missing in prompt-injection-defense/"
  fi
  if [ ! -f "$REPO/$BASELINE" ]; then
    die_setup "versioned baseline missing at $BASELINE"
  fi
  echo "PASS fixture runner, fixtures and baseline present"
}

setup_env

rc=0
"$PY" "$RUNNER" --cargo "$CARGO_BIN" --out "$WORK/baseline-check.md" >"$WORK/run-fixtures.log" 2>&1 || rc=$?
cat "$WORK/run-fixtures.log"
if [ $rc -ne 0 ]; then
  die_check "run-fixtures.py failed with exit $rc"
fi
if [ ! -f "$WORK/baseline-check.md" ]; then
  die_check "runner wrote no record to the scratch workdir"
fi

if ! "$PY" "$SMOKE_DIR/screen-fixtures-check.py" compare "$WORK/baseline-check.md" "$REPO/$BASELINE"; then
  die_check "generated record differs from $BASELINE"
fi

echo "PASS screen-fixtures complete (workdir kept at $WORK)"
exit 0
