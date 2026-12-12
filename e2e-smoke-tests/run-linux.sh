#!/usr/bin/env bash
# Linux entry point for the end-to-end smoke runners (see README.md
# in this folder). Usage: run-linux.sh [container-smoke|spool-roundtrip|egress-only|standalone-roundtrip].
# Exit 0 pass, 1 check failed, 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
PODMAN_BIN=${PODMAN:-podman}
if ! command -v "$PODMAN_BIN" >/dev/null 2>&1; then
  echo "FAIL setup no container runtime found at PODMAN=$PODMAN_BIN"
  exit 2
fi
CHECK=${1:-container-smoke}
case "$CHECK" in
  container-smoke)
    PODMAN=$PODMAN_BIN bash e2e-smoke-tests/container-smoke.sh
    ;;
  spool-roundtrip)
    PODMAN=$PODMAN_BIN bash e2e-smoke-tests/spool-roundtrip.sh
    ;;
  egress-only)
    PODMAN=$PODMAN_BIN bash e2e-smoke-tests/egress-only.sh
    ;;
  standalone-roundtrip)
    PODMAN=$PODMAN_BIN bash e2e-smoke-tests/standalone-roundtrip.sh
    ;;
  *)
    echo "FAIL setup unknown check $CHECK (want container-smoke, spool-roundtrip, egress-only or standalone-roundtrip)"
    exit 2
    ;;
esac
exit $?
