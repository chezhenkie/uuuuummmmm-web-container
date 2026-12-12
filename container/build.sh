#!/usr/bin/env bash
# Build the webmoat Firecrawl image (spec 04) with podman or docker.
# The build runs detached with logs by the caller when it exceeds a
# minute, for example from the repo root:
#   PODMAN=podman bash container/build.sh
set -eu
cd "$(dirname "$0")"
# Preflight: the image build writes several GiB of layers (engine
# storage plus the machine or distro virtual disk behind it). Fail
# before building when the build host disk is short instead of
# dying mid-build on a full disk. Measured peak host use for two
# builds from an empty machine was 5470948 KiB; the threshold is
# about twice the one-build peak.
avail_kb=$(df -k "$PWD" | tail -n 1 | awk '{print $4}')
case "$avail_kb" in
  ''|*[!0-9]*)
    echo "FAIL cannot read free disk space" >&2
    exit 2
    ;;
esac
if [ "$avail_kb" -lt 10485760 ]; then
  echo "FAIL free disk space ${avail_kb} KiB on $PWD is under the 10 GiB build preflight; free host disk first" >&2
  exit 2
fi
PODMAN=${PODMAN:-podman}
command -v "$PODMAN" >/dev/null 2>&1 || {
  echo "FAIL no container binary found at PODMAN=$PODMAN" >&2
  exit 2
}
for k in UBUNTU_IMAGE UBUNTU_SNAPSHOT SOURCE_DATE_EPOCH IMAGE_TAG NODE_VERSION NODE_TARBALL NODE_SHA256 PNPM_VERSION PNPM_SHA256 FIRECRAWL_VERSION FIRECRAWL_SHA256 PLAYWRIGHT_VERSION UNGOOGLED_VERSION UNGOOGLED_SHA256 S6_VERSION S6_NOARCH_SHA256 S6_X86_64_SHA256 S6_SYMLINKS_NOARCH_SHA256 S6_SYMLINKS_ARCH_SHA256 CHEERIO_VERSION APT_BUILD_PINS APT_RUNTIME_PINS; do
  grep -q "^$k=" build.lock || {
    echo "FAIL build.lock missing pin $k" >&2
    exit 2
  }
done
. ./build.lock
grep -q "^ARG UBUNTU_IMAGE=${UBUNTU_IMAGE}\$" Containerfile || {
  echo "FAIL Containerfile UBUNTU_IMAGE default differs from build.lock" >&2
  exit 2
}
echo "building $IMAGE_TAG"
echo "base $UBUNTU_IMAGE snapshot $UBUNTU_SNAPSHOT epoch $SOURCE_DATE_EPOCH"
# Docker format keeps the HEALTHCHECK instruction in the image config.
# Podman defaults to OCI format, which drops it, and the declared
# probe reads the health status the HEALTHCHECK produces (spec 04).
case "$PODMAN" in
  *podman*|*podman.exe)
    "$PODMAN" build --format docker --no-cache --source-date-epoch "$SOURCE_DATE_EPOCH" --rewrite-timestamp --tag "$IMAGE_TAG" --file Containerfile .
    ;;
  *)
    "$PODMAN" build --no-cache --source-date-epoch "$SOURCE_DATE_EPOCH" --rewrite-timestamp --tag "$IMAGE_TAG" --file Containerfile .
    ;;
esac
echo "IMAGE_ID=$("$PODMAN" image inspect --format '{{.Id}}' "$IMAGE_TAG")"
echo "IMAGE_DIGEST=$("$PODMAN" image inspect --format '{{.Digest}}' "$IMAGE_TAG")"
echo "IMAGE_SIZE=$("$PODMAN" image inspect --format '{{.Size}}' "$IMAGE_TAG")"
echo "PASS build $IMAGE_TAG"
