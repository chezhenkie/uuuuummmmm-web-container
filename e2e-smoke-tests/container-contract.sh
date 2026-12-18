#!/usr/bin/env bash
# Container-contract fixtures (spec 04 capture contract, extend-max
# Phase E): start the built image on a scratch spool, serve the
# carrier pages inside it on loopback, fetch every page through the
# entrypoint in both engines, and assert what the capture returns for
# title element text, input value and placeholder, cite,
# aria-describedby targets, SVG desc/title/text/foreignObject,
# computed-style and inline hiding forms, JSON-LD and microdata
# structured data and multi-turn prose. The checker records what the
# body carries and which entries the container hidden list does and
# does not deliver. Entry: run-linux.sh container-contract, or
# run-windows.ps1 container-contract. Exit 0 pass, 1 check failed,
# 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
REPO=$PWD
SMOKE_DIR="$REPO/e2e-smoke-tests/smoke"
CONTRACT_DIR="$SMOKE_DIR/contract"
DOCKER=${DOCKER:-docker}
IMAGE=${IMAGE:-webmoat-container@sha256:167c2a9659855b13a1ea6a75ee9c0946f051c5e1000c844db4f97d46e7f026b6}
NAME=webmoat-contract
PAGES="attribute-carriers.html svg-routing.html computed-hiding.html structured-and-sequence.html"
WORK=$(mktemp -d "$REPO/scratch/contract.XXXXXX")
echo "container-contract workdir $WORK"

die_setup() { echo "FAIL setup $*"; exit 2; }
die_check() { echo "FAIL $*"; exit 1; }

tail_file() {
  echo "--- tail $1"
  tail -n 40 "$1" 2>/dev/null || true
}

cleanup() {
  "$DOCKER" rm -f "$NAME" >/dev/null 2>&1 || true
}
trap cleanup EXIT

PY=""
setup_env() {
  PY=$(command -v python3 || true)
  if [ -z "$PY" ]; then
    die_setup "python3 not found on PATH"
  fi
  if ! "$DOCKER" version >/dev/null 2>&1; then
    die_setup "docker unreachable - start Docker Desktop first"
  fi
  echo "PASS docker reachable"
  if ! "$DOCKER" image inspect "$IMAGE" >/dev/null 2>&1; then
    die_setup "pinned image missing - build in container/ first"
  fi
  echo "PASS pinned image present"
  if [ ! -f "$CONTRACT_DIR/serve-contract-pages.mjs" ]; then
    die_setup "contract fixture server missing"
  fi
  echo "PASS contract fixtures present"
}

host_path() {
  case "$DOCKER" in
    *.exe) wslpath -w "$1" ;;
    *) printf '%s' "$1" ;;
  esac
}

setup_env
mkdir -p "$WORK/in" "$WORK/out"
chmod 0777 "$WORK/out"
task_deadline=$(date -u -d '+5 minutes' +%Y-%m-%dT%H:%M:%S.000Z)
batch_deadline=$(date -u -d '+10 minutes' +%Y-%m-%dT%H:%M:%S.000Z)
printf '{"v":1,"batchId":"b-contract","tag":"contract-tag-0123456789abcdef0123","deadlineAt":"%s","maxTasks":2,"perFileBytes":16777216}\n' "$batch_deadline" > "$WORK/in/batch.json"
for engine in chromium firefox; do
  urls=""
  for page in $PAGES; do
    if [ -n "$urls" ]; then urls="$urls,"; fi
    urls="$urls\"http://127.0.0.1:8099/$page\""
  done
  printf '{"v":1,"taskId":"contract-%s","query":"contract","urls":[%s],"engine":"%s","deadlineAt":"%s","maxBytes":4194304}\n' "$engine" "$urls" "$engine" "$task_deadline" > "$WORK/in/contract-$engine.json"
done

start_ts=$(date +%s)
"$DOCKER" run -d --name "$NAME" \
  --read-only --cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add KILL \
  --security-opt no-new-privileges \
  --dns=127.0.0.1 \
  --mount "type=bind,src=$(host_path "$WORK/in"),dst=/spool/in,readonly" \
  --mount "type=bind,src=$(host_path "$WORK/out"),dst=/spool/out" \
  --mount "type=bind,src=$(host_path "$SMOKE_DIR"),dst=/smoke-test,readonly" \
  --tmpfs /run:exec --tmpfs /tmp:exec \
  --env NO_PROXY=localhost,127.0.0.1 --env no_proxy=localhost,127.0.0.1 \
  "$IMAGE" >/dev/null || die_check "container start failed"
echo "PASS contract container started"

"$DOCKER" exec -d "$NAME" node /smoke-test/contract/serve-contract-pages.mjs
if ! "$DOCKER" exec "$NAME" node /smoke-test/wait-test.mjs >"$WORK/wait-test.log" 2>&1; then
  tail_file "$WORK/wait-test.log"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 40 || true
  die_check "contract fixture server never answered"
fi
cat "$WORK/wait-test.log"
echo "PASS contract fixture server answering"

healthy=""
for _ in $(seq 1 90); do
  status=$("$DOCKER" inspect --format '{{.State.Health.Status}}' "$NAME" 2>/dev/null || echo missing)
  if [ "$status" = "healthy" ]; then
    healthy=1
    break
  fi
  sleep 1
done
if [ -z "$healthy" ]; then
  echo "FAIL contract container never healthy (last status $status)"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 60 || true
  exit 1
fi
healthy_seconds=$(( $(date +%s) - start_ts ))
if [ "$healthy_seconds" -gt 15 ]; then
  echo "FAIL contract container healthy after ${healthy_seconds}s, over the 15 s ready timeout"
  exit 1
fi
echo "PASS contract container healthy in ${healthy_seconds}s"

for _ in $(seq 1 120); do
  if [ -f "$WORK/out/contract-chromium.json" ] && [ -f "$WORK/out/contract-firefox.json" ]; then
    break
  fi
  sleep 1
done
if [ ! -f "$WORK/out/contract-chromium.json" ] || [ ! -f "$WORK/out/contract-firefox.json" ]; then
  echo "FAIL contract results missing after 120 s"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 80 || true
  exit 1
fi
echo "PASS contract results written"

for engine in chromium firefox; do
  if ! "$PY" "$SMOKE_DIR/contract-check.py" "$WORK/out/contract-$engine.json" "$engine"; then
    die_check "contract check failed for $engine"
  fi
done

: > "$WORK/in/end"
state=""
for _ in $(seq 1 30); do
  state=$("$DOCKER" inspect --format '{{.State.Status}} {{.State.ExitCode}}' "$NAME" 2>/dev/null || echo missing)
  case "$state" in
    exited\ *) break ;;
  esac
  sleep 1
done
if [ "$state" != "exited 0" ]; then
  echo "FAIL contract container did not exit 0 on the end marker ($state)"
  "$DOCKER" logs "$NAME" 2>&1 | tail -n 80 || true
  exit 1
fi
echo "PASS contract container exited 0 on end marker"
echo "PASS container-contract complete (workdir kept at $WORK)"
exit 0
