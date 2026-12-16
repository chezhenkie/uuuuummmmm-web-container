#!/usr/bin/env bash
# Phase 5 spool round-trip (spec 02 sections 6 and 7): webmoat writes
# the batch and task files, starts the real container image from the
# installer-written definition, the entrypoint fetches the test page
# and writes the result by .part rename, and webmoat reads, validates
# and sweeps the spool. The test page is served inside the container
# on its loopback, so the fetch bypasses the proxy under NO_PROXY;
# the egress listener itself is the egress-only check. This harness
# strips the proxy env from its scratch definition so the page is
# fetched direct; shipped definitions carry the proxy env and the
# egress-only runner proves that path. Two further
# webmoat instances run a fake container definition whose start
# writes a malformed, then an oversize, result file, proving the
# rejected outcomes failed/spool and failed/oversize over the task
# routes. The egress listener binds loopback only in this runner: no
# wide listen, no prompt, no inbound rule. Entry: run-linux.sh
# spool-roundtrip, or run-windows.ps1 spool-roundtrip. Exit 0 pass,
# 1 check failed, 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
REPO=$PWD
SMOKE_DIR="$REPO/e2e-smoke-tests/smoke"
DOCKER=${DOCKER:-docker}
IMAGE=${IMAGE:-webmoat-container@sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489}
CONTAINER_NAME=webmoat-container
NETWORK_NAME=webmoat-net
TEST_URL=http://127.0.0.1:8099/test.html
ADVERTISE=http://127.0.0.1:8899
PER_FILE_BYTES=16777216
WORK=$(mktemp -d "$REPO/scratch/spool-roundtrip.XXXXXX")
SHIM_DIR=$(mktemp -d /tmp/webmoat-e2e-shim.XXXXXX)
FAKE_SCRIPT=/tmp/webmoat-e2e-fake-container.sh
WEBMOAT_BIN=${WEBMOAT_BIN:-}
CAP_PID=""
ROOTS_STARTED=()
echo "spool-roundtrip workdir $WORK"

die_setup() { echo "FAIL setup $*"; exit 2; }
die_check() { echo "FAIL $*"; exit 1; }

tail_file() {
  echo "--- tail $1"
  tail -n 40 "$1" 2>/dev/null || true
}

remove_container() {
  if "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    timeout 25 "$DOCKER" stop "$CONTAINER_NAME" >/dev/null 2>&1 || true
    "$DOCKER" rm "$CONTAINER_NAME" >/dev/null 2>&1 || true
  fi
}

stop_root() {
  local dir=$1 pid=""
  [ -f "$dir/run.pid" ] || return 0
  pid=$(cat "$dir/run.pid" 2>/dev/null || true)
  "$WEBMOAT_BIN" stop --config "$dir/config.json" >/dev/null 2>&1 || true
  if [ -n "$pid" ]; then
    for _ in $(seq 1 50); do
      kill -0 "$pid" 2>/dev/null || return 0
      sleep 0.2
    done
    kill "$pid" 2>/dev/null || true
  fi
}

cleanup() {
  trap - EXIT
  if [ -n "$CAP_PID" ]; then
    kill "$CAP_PID" 2>/dev/null || true
  fi
  for r in "${ROOTS_STARTED[@]:-}"; do
    if [ -n "$r" ]; then
      stop_root "$r"
    fi
  done
  remove_container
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
  if ! "$DOCKER" network inspect "$NETWORK_NAME" >/dev/null 2>&1; then
    if ! "$DOCKER" network create "$NETWORK_NAME" >/dev/null 2>&1; then
      die_setup "cannot create network $NETWORK_NAME"
    fi
    echo "PASS network $NETWORK_NAME created"
  elif [ "$("$DOCKER" network inspect --format '{{.Internal}}' "$NETWORK_NAME" 2>/dev/null || true)" = "true" ]; then
    die_setup "network $NETWORK_NAME is internal from an earlier run - remove it first"
  else
    echo "PASS network $NETWORK_NAME present"
  fi
  if [ -z "$WEBMOAT_BIN" ]; then
    local cargo_bin=""
    cargo_bin=$(command -v cargo || true)
    if [ -z "$cargo_bin" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then
      cargo_bin="$HOME/.cargo/bin/cargo"
    fi
    if [ -z "$cargo_bin" ]; then
      die_setup "cargo not found - install the Rust toolchain in WSL"
    fi
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/wm-target}"
    if ! "$cargo_bin" build -p webmoat >"$WORK/cargo-build.log" 2>&1; then
      tail_file "$WORK/cargo-build.log"
      die_setup "cargo build -p webmoat failed"
    fi
    WEBMOAT_BIN="$CARGO_TARGET_DIR/debug/webmoat"
  fi
  if [ ! -x "$WEBMOAT_BIN" ]; then
    die_setup "webmoat binary not executable at $WEBMOAT_BIN"
  fi
  echo "PASS webmoat binary $WEBMOAT_BIN"
  case "$DOCKER" in
    *.exe)
      # The Windows docker binary needs Windows-form mount sources;
      # the definition file keeps the WSL form webmoat validates.
      cat >"$SHIM_DIR/docker" <<EOF
#!/usr/bin/env bash
args=()
for a in "\$@"; do
  case "\$a" in
    type=bind,src=/mnt/?/*)
      tmp=\${a#type=bind,src=/mnt/}
      drive=\${tmp%%/*}
      srcpart=\${tmp%%,*}
      rest=\${srcpart#*/}
      tail=\${tmp#*,}
      drive=\$(printf '%s' "\$drive" | tr 'a-z' 'A-Z')
      rest=\$(printf '%s' "\$rest" | tr '/' '\\\\')
      a="type=bind,src=\${drive}:\\\\\${rest},\${tail}"
      ;;
  esac
  args+=("\$a")
done
exec "$DOCKER" "\${args[@]}"
EOF
      ;;
    *)
      printf '#!/bin/sh\nexec "%s" "$@"\n' "$DOCKER" >"$SHIM_DIR/docker"
      ;;
  esac
  chmod +x "$SHIM_DIR/docker"
}

setup_root() {
  local root=$1 fake_mode=$2
  mkdir -p "$root"
  if ! PATH="$SHIM_DIR:$PATH" "$WEBMOAT_BIN" install --no-autostart --config "$root/config.json" >"$root/install1.log" 2>&1; then
    tail_file "$root/install1.log"
    die_setup "webmoat install failed for $root"
  fi
  "$PY" "$SMOKE_DIR/spool-check.py" edit-config "$root/config.json" || die_setup "config edit failed"
  if ! PATH="$SHIM_DIR:$PATH" "$WEBMOAT_BIN" install --no-autostart --config "$root/config.json" >"$root/install2.log" 2>&1; then
    tail_file "$root/install2.log"
    die_setup "webmoat reinstall failed for $root"
  fi
  if [ "$fake_mode" = none ]; then
    "$PY" "$SMOKE_DIR/spool-check.py" strip-proxy-env \
      "$root/bridge/webmoat-container.json" "$ADVERTISE" || die_setup "strip proxy env failed"
  fi
  if [ "$fake_mode" != none ]; then
    cp "$SMOKE_DIR/fake-container.sh" "$FAKE_SCRIPT"
    chmod +x "$FAKE_SCRIPT"
    "$PY" "$SMOKE_DIR/spool-check.py" fake-definition \
      "$root/bridge/webmoat-container.json" "$root/bridge/webmoat-container.json" \
      "$FAKE_SCRIPT" "$root/spool" "$ADVERTISE" "$fake_mode" || die_setup "fake definition failed"
  fi
  if ! "$WEBMOAT_BIN" check --config "$root/config.json" >"$root/check.log" 2>&1; then
    tail_file "$root/check.log"
    die_setup "webmoat check failed for $root"
  fi
  echo "PASS webmoat check root=$root fake=$fake_mode"
}

start_root() {
  local root=$1
  PATH="$SHIM_DIR:$PATH" setsid "$WEBMOAT_BIN" run --config "$root/config.json" \
    >"$root/webmoat-run.out" 2>"$root/webmoat-run.err" </dev/null &
  echo $! >"$root/run.pid"
  ROOTS_STARTED+=("$root")
  if ! "$PY" "$SMOKE_DIR/spool-check.py" wait-lock "$root" 30; then
    tail_file "$root/webmoat.log"
    tail_file "$root/webmoat-run.err"
    die_check "webmoat did not reach ready at $root"
  fi
}

wait_swept() {
  local root=$1 tries=0 in_n=0 out_n=0
  while [ $tries -lt 100 ]; do
    in_n=$(find "$root/spool/in" -mindepth 1 2>/dev/null | wc -l)
    out_n=$(find "$root/spool/out" -mindepth 1 2>/dev/null | wc -l)
    if [ "$in_n" = 0 ] && [ "$out_n" = 0 ]; then
      echo "PASS spool swept at batch end"
      return 0
    fi
    tries=$((tries + 1))
    sleep 0.2
  done
  echo "FAIL spool not swept in= $in_n out= $out_n"
  return 1
}

capture_happy() {
  local root=$1 task_id=$2 capdir=$3 server_started=0
  mkdir -p "$capdir/in" "$capdir/out"
  while [ ! -f "$capdir/stop" ]; do
    if [ -f "$root/spool/in/batch.json" ]; then
      cp "$root/spool/in/batch.json" "$capdir/in/batch.json" 2>/dev/null || true
    fi
    if [ -f "$root/spool/in/$task_id.json" ]; then
      cp "$root/spool/in/$task_id.json" "$capdir/in/$task_id.json" 2>/dev/null || true
    fi
    if [ -f "$root/spool/out/$task_id.json.part" ]; then
      : >"$capdir/part-seen"
    fi
    if [ -f "$root/spool/out/$task_id.json" ]; then
      cp "$root/spool/out/$task_id.json" "$capdir/out/$task_id.json" 2>/dev/null || true
    fi
    if [ "$server_started" = 0 ] && "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
      if "$DOCKER" exec -i "$CONTAINER_NAME" sh -c 'cat > /tmp/serve-spool-page.mjs' <"$SMOKE_DIR/serve-spool-page.mjs" 2>"$capdir/server-attempt.log" \
        && "$DOCKER" exec -i "$CONTAINER_NAME" sh -c 'cat > /tmp/test.html' <"$SMOKE_DIR/test.html" 2>>"$capdir/server-attempt.log" \
        && "$DOCKER" exec -d "$CONTAINER_NAME" node /tmp/serve-spool-page.mjs 2>>"$capdir/server-attempt.log"; then
        server_started=1
        echo "PASS container test server started" >"$capdir/server.log"
      fi
    fi
    sleep 0.05
  done
}

happy_attempt() {
  local n=$1 root=$2
  local task_id="spoolhappy$n" capdir="$WORK/happy$n" rc=0 reason=""
  capture_happy "$root" "$task_id" "$capdir" &
  CAP_PID=$!
  "$PY" "$SMOKE_DIR/spool-check.py" task "$root/endpoint.json" "$task_id" "$TEST_URL" chromium "$capdir/record.json" 240
  rc=$?
  : >"$capdir/stop"
  wait "$CAP_PID" 2>/dev/null || true
  CAP_PID=""
  if [ -f "$capdir/server.log" ]; then
    cat "$capdir/server.log"
  else
    echo "FAIL container test server never started"
    return 1
  fi
  if [ $rc -ne 0 ]; then
    reason=$("$PY" "$SMOKE_DIR/spool-check.py" reason "$capdir/record.json" 2>/dev/null || true)
    case "$reason" in
      nav|timeout|blocked|engine) return 3 ;;
      *) return 1 ;;
    esac
  fi
  "$PY" "$SMOKE_DIR/spool-check.py" check-in "$capdir/in/batch.json" "$capdir/in/$task_id.json" "$task_id" "$TEST_URL" "$PER_FILE_BYTES" || return 1
  if [ -f "$capdir/part-seen" ]; then
    echo "PASS result .part seen before rename"
  else
    echo "NOTE result .part not observed on this poll interval"
  fi
  "$PY" "$SMOKE_DIR/spool-check.py" check-result "$capdir/out/$task_id.json" "$task_id" chromium "$TEST_URL" || return 1
  "$PY" "$SMOKE_DIR/spool-check.py" check-record "$capdir/record.json" failed no_model_key "$TEST_URL" || return 1
  wait_swept "$root" || return 1
  return 0
}

fake_variant() {
  local mode=$1 outcome=$2 reason=$3
  local root="$WORK/fake-$mode" task_id="spool$mode"
  setup_root "$root" "$mode"
  remove_container
  start_root "$root"
  if ! "$PY" "$SMOKE_DIR/spool-check.py" task "$root/endpoint.json" "$task_id" "$TEST_URL" chromium "$root/record.json" 90; then
    tail_file "$root/webmoat.log"
    die_check "fake $mode task never recorded"
  fi
  if ! "$PY" "$SMOKE_DIR/spool-check.py" check-record "$root/record.json" "$outcome" "$reason" "-"; then
    die_check "fake $mode record mismatch"
  fi
  if ! wait_swept "$root"; then
    die_check "fake $mode spool not swept"
  fi
  stop_root "$root"
  echo "PASS fake $mode rejected as $outcome/$reason"
}

setup_env
remove_container

REAL_ROOT="$WORK/root-real"
setup_root "$REAL_ROOT" none
start_root "$REAL_ROOT"
attempt_rc=1
for attempt in 1 2; do
  happy_attempt "$attempt" "$REAL_ROOT"
  attempt_rc=$?
  if [ $attempt_rc = 0 ]; then
    break
  fi
  if [ $attempt_rc = 3 ]; then
    echo "NOTE happy attempt $attempt fetch missed, retrying once"
  else
    break
  fi
done
if [ $attempt_rc != 0 ]; then
  tail_file "$REAL_ROOT/webmoat.log"
  if "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    "$DOCKER" logs "$CONTAINER_NAME" 2>&1 | tail -n 40 || true
  fi
  die_check "real-image spool round-trip failed"
fi
stop_root "$REAL_ROOT"

fake_variant malformed failed spool
fake_variant oversize failed oversize

echo "PASS spool-roundtrip complete (workdir kept at $WORK)"
exit 0
