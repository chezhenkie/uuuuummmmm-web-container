#!/usr/bin/env bash
# Build the webmoat container image with docker.
# The build runs detached with logs by the caller when it exceeds a
# minute, for example from the repo root:
#   DOCKER=docker bash container/build.sh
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
DOCKER=${DOCKER:-docker}
command -v "$DOCKER" >/dev/null 2>&1 || {
  echo "FAIL no container binary found at DOCKER=$DOCKER" >&2
  exit 2
}
for k in UBUNTU_IMAGE UBUNTU_SNAPSHOT SOURCE_DATE_EPOCH IMAGE_TAG NODE_VERSION NODE_TARBALL NODE_SHA256 PNPM_VERSION PNPM_SHA256 ENGINE_VERSION ENGINE_SHA256 PLAYWRIGHT_VERSION FIREFOX_SHA256 UNGOOGLED_VERSION UNGOOGLED_SHA256 S6_VERSION S6_NOARCH_SHA256 S6_X86_64_SHA256 S6_SYMLINKS_NOARCH_SHA256 S6_SYMLINKS_ARCH_SHA256 PARSE5_VERSION PARSE5_ADAPTER_VERSION APT_BUILD_PINS APT_RUNTIME_PINS; do
  grep -q "^$k=" build.lock || {
    echo "FAIL build.lock missing pin $k" >&2
    exit 2
  }
done
. ./build.lock
grep -qxF "ARG UBUNTU_IMAGE=${UBUNTU_IMAGE}" Containerfile || {
  echo "FAIL Containerfile UBUNTU_IMAGE default differs from build.lock" >&2
  exit 2
}
echo "building $IMAGE_TAG"
echo "base $UBUNTU_IMAGE snapshot $UBUNTU_SNAPSHOT epoch $SOURCE_DATE_EPOCH"
# The Docker build keeps the HEALTHCHECK instruction in the image
# config, and the declared probe reads the health status it
# produces. BuildKit takes the pinned epoch as the SOURCE_DATE_EPOCH
# build argument and rewrites layer timestamps from it through the
# image exporter.
# The local image store refuses rewrite-timestamp while unpacking; keep
# unpack off and let Docker unpack the image when it first runs.
export SOURCE_DATE_EPOCH
"$DOCKER" buildx build --no-cache --provenance=false --sbom=false --build-arg SOURCE_DATE_EPOCH="$SOURCE_DATE_EPOCH" --output "type=image,name=$IMAGE_TAG,rewrite-timestamp=true,unpack=false" --file Containerfile .
echo "IMAGE_ID=$("$DOCKER" image inspect --format '{{.Id}}' "$IMAGE_TAG")"
echo "IMAGE_SIZE=$("$DOCKER" image inspect --format '{{.Size}}' "$IMAGE_TAG")"
echo "PASS build $IMAGE_TAG"
