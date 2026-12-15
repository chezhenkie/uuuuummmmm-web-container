#!/usr/bin/env bash
# Linux entry point for the end-to-end smoke runners (see README.md
# in this folder). Usage: run-linux.sh [container-smoke|container-contract|spool-roundtrip|egress-only|standalone-roundtrip|screen-fixtures].
# Exit 0 pass, 1 check failed, 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
CHECK=${1:-container-smoke}
DOCKER_BIN=${DOCKER:-docker}
if [ "$CHECK" != "screen-fixtures" ] && ! command -v "$DOCKER_BIN" >/dev/null 2>&1; then
  echo "FAIL setup no container runtime found at DOCKER=$DOCKER_BIN"
  exit 2
fi
case "$CHECK" in
  container-smoke)
    DOCKER=$DOCKER_BIN bash e2e-smoke-tests/container-smoke.sh
    ;;
  container-contract)
    DOCKER=$DOCKER_BIN bash e2e-smoke-tests/container-contract.sh
    ;;
  spool-roundtrip)
    DOCKER=$DOCKER_BIN bash e2e-smoke-tests/spool-roundtrip.sh
    ;;
  egress-only)
    DOCKER=$DOCKER_BIN bash e2e-smoke-tests/egress-only.sh
    ;;
  standalone-roundtrip)
    DOCKER=$DOCKER_BIN bash e2e-smoke-tests/standalone-roundtrip.sh
    ;;
  screen-fixtures)
    bash e2e-smoke-tests/screen-fixtures.sh
    ;;
  *)
    echo "FAIL setup unknown check $CHECK (want container-smoke, container-contract, spool-roundtrip, egress-only, standalone-roundtrip or screen-fixtures)"
    exit 2
    ;;
esac
exit $?
