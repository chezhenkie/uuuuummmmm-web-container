#!/usr/bin/env bash
# Linux entry point for the end-to-end smoke runners (see README.md
# in this folder). Runs the container smoke against the built image.
# Exit 0 pass, 1 check failed, 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
PODMAN_BIN=${PODMAN:-podman}
if ! command -v "$PODMAN_BIN" >/dev/null 2>&1; then
  echo "FAIL setup no container runtime found at PODMAN=$PODMAN_BIN"
  exit 2
fi
PODMAN=$PODMAN_BIN bash e2e-smoke-tests/container-smoke.sh
exit $?
