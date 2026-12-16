#!/usr/bin/env bash
# Phase 5 egress-only check (spec 02 section 8, spec 04 Network):
# a real page fetch succeeds through webmoat's egress listener and
# name resolution fails inside the container. On Windows the runner
# uses the Windows webmoat.exe from a stable scratch root bound to
# loopback, reached from the container as host.docker.internal; on
# a native Linux host it binds the network gateway address. It
# submits a task for a public page and probes the live container in
# the same batch.
# Entry: run-linux.sh egress-only, or run-windows.ps1 egress-only.
# Exit 0 pass, 1 check failed, 2 setup wrong.
set -u
cd "$(dirname "$0")/.."
REPO=$PWD
SMOKE_DIR="$REPO/e2e-smoke-tests/smoke"
DOCKER=${DOCKER:-docker}
IMAGE=${IMAGE:-webmoat-container@sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489}
CONTAINER_NAME=webmoat-container
NETWORK_NAME=webmoat-net
TEST_URL=https://example.com/
EGRESS_PORT=8899
WORK=$(mktemp -d "$REPO/scratch/egress-only.XXXXXX")
ROOT="$REPO/scratch/egress-root"
ROOT_WIN=""
WEBMOAT_BIN=${WEBMOAT_BIN:-}
WEBMOAT_EXE=""
WINDOWS_SHAPE=0
GW=""
BIND=""
ADVERTISE=""
SOURCES=""
PROBE_HOST=""
CAP_PID=""
ROOT_STARTED=0
WINPY_EXE=""
WINPY_ARG=""
SMOKE_WIN=""
echo "egress-only workdir $WORK root $ROOT"

die_setup() { echo "FAIL setup $*"; exit 2; }
die_check() { echo "FAIL $*"; exit 1; }

tail_file() {
  echo "--- tail $1"
  tail -n 40 "$1" 2>/dev/null || true
}

case "$DOCKER" in
  *.exe) WINDOWS_SHAPE=1 ;;
esac

remove_container() {
  if "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    timeout 25 "$DOCKER" stop "$CONTAINER_NAME" >/dev/null 2>&1 || true
    "$DOCKER" rm "$CONTAINER_NAME" >/dev/null 2>&1 || true
  fi
}

stop_root() {
  if [ "$ROOT_STARTED" != 1 ]; then
    return 0
  fi
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    "$ROOT/webmoat.exe" stop --config "$ROOT_WIN\\config.json" >/dev/null 2>&1 || true
    local pid=""
    pid=$("$PY" "$SMOKE_DIR/egress-check.py" lock-pid "$ROOT" 2>/dev/null || true)
    if [ -n "$pid" ]; then
      powershell.exe -NoProfile -NonInteractive -Command \
        "Get-Process -Id $pid -ErrorAction SilentlyContinue | Stop-Process -Force" >/dev/null 2>&1 || true
    fi
  else
    "$WEBMOAT_BIN" stop --config "$ROOT/config.json" >/dev/null 2>&1 || true
    local pid=""
    pid=$("$PY" "$SMOKE_DIR/egress-check.py" lock-pid "$ROOT" 2>/dev/null || true)
    if [ -n "$pid" ]; then
      for _ in $(seq 1 50); do
        kill -0 "$pid" 2>/dev/null || return 0
        sleep 0.2
      done
      kill "$pid" 2>/dev/null || true
    fi
  fi
}

cleanup() {
  trap - EXIT
  if [ -n "$CAP_PID" ]; then
    kill "$CAP_PID" 2>/dev/null || true
  fi
  stop_root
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
  local cargo_bin=""
  cargo_bin=$(command -v cargo || true)
  if [ -z "$cargo_bin" ] && [ -x "$HOME/.cargo/bin/cargo" ]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
  fi
  if [ -z "$cargo_bin" ]; then
    die_setup "cargo not found - install the Rust toolchain"
  fi
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/wm-target}"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    ROOT_WIN=$(wslpath -w "$ROOT" 2>/dev/null || true)
    if [ -z "$ROOT_WIN" ]; then
      die_setup "wslpath not found for the Windows root path"
    fi
    BIND="127.0.0.1:$EGRESS_PORT"
    ADVERTISE="http://host.docker.internal:$EGRESS_PORT"
    SOURCES="127.0.0.1/32"
    PROBE_HOST="host.docker.internal"
    echo "PASS windows shape bind=$BIND advertise=$ADVERTISE source=$SOURCES"
    WINPY_EXE=$(command -v python.exe || true)
    if [ -z "$WINPY_EXE" ]; then
      WINPY_EXE=$(command -v py.exe || true)
      WINPY_ARG="-3"
    fi
    if [ -z "$WINPY_EXE" ]; then
      die_setup "no Windows python found for loopback task submit"
    fi
    SMOKE_WIN=$(wslpath -w "$SMOKE_DIR" 2>/dev/null || true)
    echo "PASS windows python $WINPY_EXE $WINPY_ARG"
    if [ -z "$WEBMOAT_EXE" ]; then
      if ! "$cargo_bin" build -p webmoat --target x86_64-pc-windows-gnu >"$WORK/cargo-build.log" 2>&1; then
        tail_file "$WORK/cargo-build.log"
        die_setup "cargo build windows webmoat failed"
      fi
      WEBMOAT_EXE="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/webmoat.exe"
    fi
    if [ ! -x "$WEBMOAT_EXE" ]; then
      die_setup "windows webmoat.exe not executable at $WEBMOAT_EXE"
    fi
    echo "PASS windows webmoat.exe $WEBMOAT_EXE"
  else
    if [ -z "$WEBMOAT_BIN" ]; then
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
    local inspect=""
    inspect=$("$DOCKER" network inspect "$NETWORK_NAME" 2>/dev/null || true)
    GW=$("$PY" -c "import json,sys; d=json.loads(sys.argv[1]); print(d['IPAM']['Config'][0]['Gateway'])" "$inspect" 2>/dev/null || true)
    local subnet=""
    subnet=$("$PY" -c "import json,sys; d=json.loads(sys.argv[1]); print(d['IPAM']['Config'][0]['Subnet'])" "$inspect" 2>/dev/null || true)
    if [ -z "$GW" ] || [ -z "$subnet" ]; then
      die_setup "cannot read gateway and subnet of network $NETWORK_NAME"
    fi
    BIND="$GW:$EGRESS_PORT"
    ADVERTISE="http://$GW:$EGRESS_PORT"
    SOURCES="$subnet"
    PROBE_HOST="$GW"
    echo "PASS native shape gateway=$GW subnet=$subnet"
  fi
}

setup_root() {
  if [ "$ROOT" != "$REPO/scratch/egress-root" ]; then
    die_setup "refusing to wipe unexpected root $ROOT"
  fi
  rm -rf "$ROOT"
  mkdir -p "$ROOT" "$WORK/stage"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    cp "$WEBMOAT_EXE" "$WORK/stage/webmoat.exe" || die_setup "cannot stage windows webmoat.exe"
    if ! "$WORK/stage/webmoat.exe" install --no-autostart --config "$ROOT_WIN\\config.json" >"$WORK/install1.log" 2>&1; then
      tail_file "$WORK/install1.log"
      die_setup "webmoat install failed"
    fi
    "$PY" "$SMOKE_DIR/egress-check.py" edit-egress-config "$ROOT/config.json" "$BIND" "$ADVERTISE" "$SOURCES" "example.com" || die_setup "config edit failed"
    if ! "$WORK/stage/webmoat.exe" install --no-autostart --config "$ROOT_WIN\\config.json" >"$WORK/install2.log" 2>&1; then
      tail_file "$WORK/install2.log"
      die_setup "webmoat reinstall failed"
    fi
    if ! "$ROOT/webmoat.exe" check --config "$ROOT_WIN\\config.json" >"$WORK/check.log" 2>&1; then
      tail_file "$WORK/check.log"
      die_setup "webmoat check failed"
    fi
  else
    if ! "$WEBMOAT_BIN" install --no-autostart --config "$ROOT/config.json" >"$WORK/install1.log" 2>&1; then
      tail_file "$WORK/install1.log"
      die_setup "webmoat install failed"
    fi
    "$PY" "$SMOKE_DIR/egress-check.py" edit-egress-config "$ROOT/config.json" "$BIND" "$ADVERTISE" "$SOURCES" "example.com" || die_setup "config edit failed"
    if ! "$WEBMOAT_BIN" install --no-autostart --config "$ROOT/config.json" >"$WORK/install2.log" 2>&1; then
      tail_file "$WORK/install2.log"
      die_setup "webmoat reinstall failed"
    fi
    if ! "$WEBMOAT_BIN" check --config "$ROOT/config.json" >"$WORK/check.log" 2>&1; then
      tail_file "$WORK/check.log"
      die_setup "webmoat check failed"
    fi
  fi
  echo "PASS webmoat check root=$ROOT"
}

start_root() {
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    setsid "$ROOT/webmoat.exe" run --config "$ROOT_WIN\\config.json" \
      >"$WORK/webmoat-run.out" 2>"$WORK/webmoat-run.err" </dev/null &
  else
    setsid "$WEBMOAT_BIN" run --config "$ROOT/config.json" \
      >"$WORK/webmoat-run.out" 2>"$WORK/webmoat-run.err" </dev/null &
  fi
  ROOT_STARTED=1
  if ! "$PY" "$SMOKE_DIR/egress-check.py" wait-lock "$ROOT" 30; then
    tail_file "$ROOT/webmoat.log"
    tail_file "$WORK/webmoat-run.err"
    die_check "webmoat did not reach ready"
  fi
}

wait_swept() {
  local tries=0 in_n=0 out_n=0
  while [ $tries -lt 100 ]; do
    in_n=$(find "$ROOT/spool/in" -mindepth 1 2>/dev/null | wc -l)
    out_n=$(find "$ROOT/spool/out" -mindepth 1 2>/dev/null | wc -l)
    if [ "$in_n" = 0 ] && [ "$out_n" = 0 ]; then
      echo "PASS spool swept at batch end"
      return 0
    fi
    tries=$((tries + 1))
    sleep 0.2
  done
  echo "FAIL spool not swept in=$in_n out=$out_n"
  return 1
}

capture_probe() {
  local task_id=$1 capdir=$2 ip1=$3 ip2=$4 proxy_host=$5
  mkdir -p "$capdir/in" "$capdir/out"
  local probed=0
  while [ ! -f "$capdir/stop" ]; do
    if [ -f "$ROOT/spool/out/$task_id.json" ]; then
      cp "$ROOT/spool/out/$task_id.json" "$capdir/out/$task_id.json" 2>/dev/null || true
    fi
    if [ "$probed" = 0 ] && "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
      if "$DOCKER" exec -i "$CONTAINER_NAME" sh -c 'cat > /tmp/egress-probe.mjs' <"$SMOKE_DIR/egress-probe.mjs" 2>"$capdir/probe-cp.log"; then
        "$DOCKER" exec "$CONTAINER_NAME" node /tmp/egress-probe.mjs "$ip1" "$ip2" "$proxy_host" "$EGRESS_PORT" >"$capdir/probe.out" 2>&1
        echo $? >"$capdir/probe.rc"
        probed=1
      else
        echo 1 >"$capdir/probe.rc"
      fi
    fi
    sleep 0.05
  done
}

attempt() {
  local n=$1 ip1=$2 ip2=$3
  local task_id="egressrun$n" capdir="$WORK/attempt$n"
  capture_probe "$task_id" "$capdir" "$ip1" "$ip2" "$PROBE_HOST" &
  CAP_PID=$!
  local rc=0
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    local record_win=""
    record_win=$(wslpath -w "$capdir/record.json" 2>/dev/null || true)
    # Loopback control ports of a Windows process are not reachable
    # from the WSL guest on this topology, so the task is submitted
    # by a Windows python against the Windows endpoint file.
    $WINPY_EXE $WINPY_ARG "$SMOKE_WIN\\egress-check.py" task "$ROOT_WIN\\endpoint.json" "$task_id" "$TEST_URL" chromium "$record_win" 240
  else
    "$PY" "$SMOKE_DIR/egress-check.py" task "$ROOT/endpoint.json" "$task_id" "$TEST_URL" chromium "$capdir/record.json" 240
  fi
  rc=$?
  : >"$capdir/stop"
  wait "$CAP_PID" 2>/dev/null || true
  CAP_PID=""
  if [ $rc -ne 0 ]; then
    echo "FAIL task never recorded on attempt $n"
    return 1
  fi
  if [ ! -f "$capdir/probe.out" ]; then
    echo "FAIL in-container probe never ran on attempt $n"
    return 1
  fi
  cat "$capdir/probe.out"
  if [ "$(cat "$capdir/probe.rc" 2>/dev/null || echo 1)" != "0" ]; then
    echo "FAIL in-container probe failed on attempt $n"
    return 1
  fi
  "$PY" "$SMOKE_DIR/egress-check.py" check-egress-result "$capdir/out/$task_id.json" "$TEST_URL" || return 1
  "$PY" "$SMOKE_DIR/egress-check.py" check-record "$capdir/record.json" "$TEST_URL" || return 1
  "$PY" "$SMOKE_DIR/egress-check.py" check-egress-log "$ROOT/webmoat.log" "example.com" || return 1
  wait_swept || return 1
  return 0
}

setup_env
setup_root
remove_container
start_root

IPS=$("$PY" -c "import socket; print(' '.join(socket.gethostbyname_ex('example.com')[2][:2]))" 2>/dev/null || true)
IP1=$(printf '%s' "$IPS" | awk '{print $1; exit}')
IP2=$(printf '%s' "$IPS" | awk '{print $2; exit}')
if [ -z "$IP1" ]; then
  die_setup "cannot resolve example.com on the host for direct probes"
fi
echo "PASS example.com resolves on host to $IPS"

attempt_rc=1
for try_n in 1 2; do
  attempt "$try_n" "$IP1" "$IP2"
  attempt_rc=$?
  if [ $attempt_rc = 0 ]; then
    break
  fi
  if [ $try_n = 1 ]; then
    echo "NOTE egress attempt 1 failed, retrying once"
    remove_container
  fi
done
if [ $attempt_rc != 0 ]; then
  tail_file "$ROOT/webmoat.log"
  if "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    "$DOCKER" logs "$CONTAINER_NAME" 2>&1 | tail -n 40 || true
  fi
  die_check "egress-only check failed"
fi

echo "PASS egress-only complete (workdir kept at $WORK)"
exit 0
