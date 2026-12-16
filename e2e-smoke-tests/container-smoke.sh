#!/usr/bin/env bash
# Phase 3 image smoke (spec 04 verification): start the built image
# on a scratch spool, prove healthy inside the 15 s ready timeout,
# render the local test page in both engines through the entrypoint
# spool flow, write one PNG per engine, check the result envelopes,
# then end the container through the end marker and expect exit 0.
# Exit 0 pass, 1 check failed, 2 setup wrong.
set -eu
cd "$(dirname "$0")/.."
REPO=$PWD
SMOKE_DIR="$REPO/e2e-smoke-tests/smoke"
DOCKER=${DOCKER:-docker}
IMAGE=${IMAGE:-webmoat-container@sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489}
NAME=webmoat-smoke
WORK=$(mktemp -d "$REPO/scratch/smoke.XXXXXX")
echo "smoke workdir $WORK"
mkdir -p "$WORK/in" "$WORK/out"
chmod 0777 "$WORK/out"

cleanup() {
  "$DOCKER" rm -f "$NAME" >/dev/null 2>&1 || true
}
trap cleanup EXIT

if ! "$DOCKER" version >/dev/null 2>&1; then
  echo "FAIL setup docker unreachable - start Docker Desktop first"
  exit 2
fi
if ! "$DOCKER" image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "FAIL setup pinned image missing - build in container/ first"
  exit 2
fi

task_deadline=$(date -u -d '+5 minutes' +%Y-%m-%dT%H:%M:%S.000Z)
batch_deadline=$(date -u -d '+10 minutes' +%Y-%m-%dT%H:%M:%S.000Z)
printf '{"v":1,"batchId":"b-smoke","tag":"smoke-tag-0123456789abcdef0123","deadlineAt":"%s","maxTasks":2,"perFileBytes":16777216}\n' "$batch_deadline" > "$WORK/in/batch.json"
for engine in chromium firefox; do
  printf '{"v":1,"taskId":"smoke-%s","query":"smoke","urls":["http://127.0.0.1:8099/test.html"],"engine":"%s","deadlineAt":"%s","maxBytes":4194304}\n' "$engine" "$engine" "$task_deadline" > "$WORK/in/smoke-$engine.json"
done

start_ts=$(date +%s)
host_path() {
  case "$DOCKER" in
    *.exe) wslpath -w "$1" ;;
    *) printf '%s' "$1" ;;
  esac
}
"$DOCKER" run -d --name "$NAME" \
  --read-only --cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add KILL \
  --security-opt no-new-privileges \
  --dns=127.0.0.1 \
  --mount "type=bind,src=$(host_path "$WORK/in"),dst=/spool/in,readonly" \
  --mount "type=bind,src=$(host_path "$WORK/out"),dst=/spool/out" \
  --mount "type=bind,src=$(host_path "$SMOKE_DIR"),dst=/smoke-test,readonly" \
  --tmpfs /run:exec --tmpfs /tmp:exec \
  --env NO_PROXY=localhost,127.0.0.1 --env no_proxy=localhost,127.0.0.1 \
  "$IMAGE"
echo "container $NAME started"

"$DOCKER" exec -d "$NAME" node /smoke-test/serve-test.mjs
"$DOCKER" exec "$NAME" node /smoke-test/wait-test.mjs

healthy=""
for _ in $(seq 1 90); do
  status=$("$DOCKER" inspect --format '{{.State.Health.Status}}' "$NAME" 2>/dev/null || echo missing)
  if [ "$status" = "healthy" ]; then
    healthy=1
    break
  fi
  sleep 1
done
healthy_seconds=$(( $(date +%s) - start_ts ))
if [ -z "$healthy" ]; then
  echo "FAIL container never healthy (last status $status)"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 60 || true
  exit 1
fi
echo "PASS healthy in ${healthy_seconds}s (ready timeout 15s)"
if [ "$healthy_seconds" -gt 15 ]; then
  echo "FAIL healthy after ${healthy_seconds}s, over the 15 s ready timeout"
fi

for _ in $(seq 1 120); do
  if [ -f "$WORK/out/smoke-chromium.json" ] && [ -f "$WORK/out/smoke-firefox.json" ]; then
    break
  fi
  sleep 1
done
if [ ! -f "$WORK/out/smoke-chromium.json" ] || [ ! -f "$WORK/out/smoke-firefox.json" ]; then
  echo "FAIL spool results missing after 120 s"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 80 || true
  exit 1
fi
echo "PASS both spool results written"

"$DOCKER" exec "$NAME" node /smoke-test/check-results.mjs
"$DOCKER" exec -u 10001:10001 "$NAME" node /smoke-test/png-check.mjs

echo "resolv.conf begin"
"$DOCKER" exec "$NAME" cat /etc/resolv.conf || true
echo "resolv.conf end"
if "$DOCKER" exec "$NAME" sh -c 'grep -E "^nameserver[[:space:]]+[0-9]+\." /etc/resolv.conf | grep -v "127\.0\.0\.1" | grep -q .'; then
  echo "FAIL resolv.conf lists a usable nameserver"
  exit 1
fi
echo "PASS resolv.conf lists no usable nameserver"
"$DOCKER" exec "$NAME" sh -c 'ldd /opt/ungoogled-chromium/chrome 2>/dev/null | grep "not found" || echo "PASS chromium libs resolved"' || true
echo "stats begin"
"$DOCKER" stats --no-stream "$NAME" || true
echo "stats end"

: > "$WORK/in/end"
state=""
for _ in $(seq 1 30); do
  state=$("$DOCKER" inspect --format '{{.State.Status}} {{.State.ExitCode}}' "$NAME" 2>/dev/null || echo missing)
  case "$state" in
    exited\ *) break ;;
  esac
  sleep 1
done
echo "container end state: $state"
if [ "$state" != "exited 0" ]; then
  echo "FAIL container did not exit 0 on the end marker"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 80 || true
  exit 1
fi
echo "PASS container exited 0 on end marker"
echo "PASS smoke complete (workdir kept at $WORK)"
if [ "$healthy_seconds" -gt 15 ]; then
  exit 1
fi
