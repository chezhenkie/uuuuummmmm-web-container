#!/usr/bin/env bash
# Phase 5 standalone round-trip (spec 03 sections 6 to 8, spec 02
# sections 5 to 8): gatehouse admits a task over MCP, forwards it
# over loopback to webmoat, webmoat runs the real container image
# through the spool and the egress listener, and the screened
# record-v1 returns to the client. The runner sets askWaitMs to its
# minimum, so ask returns the running task id and the client polls
# result until the record is cached. Two live drives run against the
# real stack: raw JSON-RPC over HTTP with a minted bearer token, and
# the gatehouse mcp stdio shim spawned the way an agent client
# spawns it. The shipped Windows shape is exercised as in
# egress-only: the Windows webmoat.exe from the stable scratch root
# bound to loopback, reached from the container as
# host.docker.internal. Loopback control ports of a Windows process
# are not reachable from the WSL
# guest on this topology, so the MCP drives run under a Windows
# python in that shape. Entry: run-linux.sh standalone-roundtrip, or
# run-windows.ps1 standalone-roundtrip. Exit 0 pass, 1 check failed,
# 2 setup wrong.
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
MCP_PORT=18898
WORK=$(mktemp -d "$REPO/scratch/standalone-roundtrip.XXXXXX")
WEBMOAT_ROOT="$REPO/scratch/egress-root"
GATEHOUSE_ROOT="$WORK/gatehouse-root"
WEBMOAT_ROOT_WIN=""
GATEHOUSE_ROOT_WIN=""
WORK_WIN=""
SMOKE_WIN=""
WEBMOAT_BIN=${WEBMOAT_BIN:-}
GATEHOUSE_BIN=${GATEHOUSE_BIN:-}
WEBMOAT_EXE=""
GATEHOUSE_EXE=""
WEBMOAT_PROGRAM=""
GATEHOUSE_PROGRAM=""
WINDOWS_SHAPE=0
GW=""
BIND=""
ADVERTISE=""
SOURCES=""
WEBMOAT_STARTED=0
GATEHOUSE_STARTED=0
WINPY_EXE=""
WINPY_ARG=""
echo "standalone-roundtrip workdir $WORK webmoat-root $WEBMOAT_ROOT gatehouse-root $GATEHOUSE_ROOT"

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

stop_one() {
  local program=$1 config=$2 root=$3 lockname=$4
  "$program" stop --config "$config" >/dev/null 2>&1 || true
  local pid=""
  pid=$("$PY" "$SMOKE_DIR/standalone-check.py" lock-pid "$root" "$lockname" 2>/dev/null || true)
  if [ -z "$pid" ]; then
    return 0
  fi
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    powershell.exe -NoProfile -NonInteractive -Command \
      "Get-Process -Id $pid -ErrorAction SilentlyContinue | Stop-Process -Force" >/dev/null 2>&1 || true
  else
    for _ in $(seq 1 50); do
      kill -0 "$pid" 2>/dev/null || return 0
      sleep 0.2
    done
    kill "$pid" 2>/dev/null || true
  fi
}

stop_webmoat() {
  if [ "$WEBMOAT_STARTED" != 1 ]; then
    return 0
  fi
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    stop_one "$WEBMOAT_PROGRAM" "$WEBMOAT_ROOT_WIN\\config.json" "$WEBMOAT_ROOT" "webmoat.lock"
  else
    stop_one "$WEBMOAT_PROGRAM" "$WEBMOAT_ROOT/config.json" "$WEBMOAT_ROOT" "webmoat.lock"
  fi
}

stop_gatehouse() {
  if [ "$GATEHOUSE_STARTED" != 1 ]; then
    return 0
  fi
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    stop_one "$GATEHOUSE_PROGRAM" "$GATEHOUSE_ROOT_WIN\\config.json" "$GATEHOUSE_ROOT" "gatehouse.lock"
  else
    stop_one "$GATEHOUSE_PROGRAM" "$GATEHOUSE_ROOT/config.json" "$GATEHOUSE_ROOT" "gatehouse.lock"
  fi
}

cleanup() {
  trap - EXIT
  stop_gatehouse
  stop_webmoat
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
    WEBMOAT_ROOT_WIN=$(wslpath -w "$WEBMOAT_ROOT" 2>/dev/null || true)
    GATEHOUSE_ROOT_WIN=$(wslpath -w "$GATEHOUSE_ROOT" 2>/dev/null || true)
    WORK_WIN=$(wslpath -w "$WORK" 2>/dev/null || true)
    SMOKE_WIN=$(wslpath -w "$SMOKE_DIR" 2>/dev/null || true)
    if [ -z "$WEBMOAT_ROOT_WIN" ] || [ -z "$GATEHOUSE_ROOT_WIN" ] || [ -z "$WORK_WIN" ] || [ -z "$SMOKE_WIN" ]; then
      die_setup "wslpath not found for a Windows path"
    fi
    BIND="127.0.0.1:$EGRESS_PORT"
    ADVERTISE="http://host.docker.internal:$EGRESS_PORT"
    SOURCES="127.0.0.1/32"
    echo "PASS windows shape bind=$BIND advertise=$ADVERTISE source=$SOURCES"
    WINPY_EXE=$(command -v python.exe || true)
    if [ -z "$WINPY_EXE" ]; then
      WINPY_EXE=$(command -v py.exe || true)
      WINPY_ARG="-3"
    fi
    if [ -z "$WINPY_EXE" ]; then
      die_setup "no Windows python found for the MCP drives"
    fi
    echo "PASS windows python $WINPY_EXE $WINPY_ARG"
    if [ -z "$WEBMOAT_EXE" ] || [ -z "$GATEHOUSE_EXE" ]; then
      if ! "$cargo_bin" build -p webmoat -p gatehouse --target x86_64-pc-windows-gnu >"$WORK/cargo-build.log" 2>&1; then
        tail_file "$WORK/cargo-build.log"
        die_setup "cargo build windows webmoat and gatehouse failed"
      fi
      WEBMOAT_EXE="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/webmoat.exe"
      GATEHOUSE_EXE="$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug/gatehouse.exe"
    fi
    if [ ! -x "$WEBMOAT_EXE" ] || [ ! -x "$GATEHOUSE_EXE" ]; then
      die_setup "windows binaries not executable under $CARGO_TARGET_DIR/x86_64-pc-windows-gnu/debug"
    fi
    echo "PASS windows webmoat.exe and gatehouse.exe built"
    WEBMOAT_PROGRAM="$WEBMOAT_ROOT/webmoat.exe"
    GATEHOUSE_PROGRAM="$GATEHOUSE_ROOT/gatehouse.exe"
  else
    if [ -z "$WEBMOAT_BIN" ] || [ -z "$GATEHOUSE_BIN" ]; then
      if ! "$cargo_bin" build -p webmoat -p gatehouse >"$WORK/cargo-build.log" 2>&1; then
        tail_file "$WORK/cargo-build.log"
        die_setup "cargo build -p webmoat -p gatehouse failed"
      fi
      WEBMOAT_BIN="$CARGO_TARGET_DIR/debug/webmoat"
      GATEHOUSE_BIN="$CARGO_TARGET_DIR/debug/gatehouse"
    fi
    if [ ! -x "$WEBMOAT_BIN" ] || [ ! -x "$GATEHOUSE_BIN" ]; then
      die_setup "webmoat or gatehouse binary not executable under $CARGO_TARGET_DIR/debug"
    fi
    echo "PASS webmoat and gatehouse binaries $CARGO_TARGET_DIR/debug"
    WEBMOAT_PROGRAM="$WEBMOAT_ROOT/webmoat"
    GATEHOUSE_PROGRAM="$GATEHOUSE_ROOT/gatehouse"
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
    echo "PASS native shape gateway=$GW subnet=$subnet"
  fi
}

setup_webmoat_root() {
  if [ "$WEBMOAT_ROOT" != "$REPO/scratch/egress-root" ]; then
    die_setup "refusing to wipe unexpected root $WEBMOAT_ROOT"
  fi
  rm -rf "$WEBMOAT_ROOT"
  mkdir -p "$WEBMOAT_ROOT" "$WORK/stage"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    cp "$WEBMOAT_EXE" "$WORK/stage/webmoat.exe" || die_setup "cannot stage windows webmoat.exe"
    if ! "$WORK/stage/webmoat.exe" install --no-autostart --config "$WEBMOAT_ROOT_WIN\\config.json" >"$WORK/webmoat-install1.log" 2>&1; then
      tail_file "$WORK/webmoat-install1.log"
      die_setup "webmoat install failed"
    fi
    "$PY" "$SMOKE_DIR/standalone-check.py" edit-webmoat-config "$WEBMOAT_ROOT/config.json" "$BIND" "$ADVERTISE" "$SOURCES" || die_setup "webmoat config edit failed"
    if ! "$WORK/stage/webmoat.exe" install --no-autostart --config "$WEBMOAT_ROOT_WIN\\config.json" >"$WORK/webmoat-install2.log" 2>&1; then
      tail_file "$WORK/webmoat-install2.log"
      die_setup "webmoat reinstall failed"
    fi
    if ! "$WEBMOAT_PROGRAM" check --config "$WEBMOAT_ROOT_WIN\\config.json" >"$WORK/webmoat-check.log" 2>&1; then
      tail_file "$WORK/webmoat-check.log"
      die_setup "webmoat check failed"
    fi
  else
    if ! "$WEBMOAT_BIN" install --no-autostart --config "$WEBMOAT_ROOT/config.json" >"$WORK/webmoat-install1.log" 2>&1; then
      tail_file "$WORK/webmoat-install1.log"
      die_setup "webmoat install failed"
    fi
    "$PY" "$SMOKE_DIR/standalone-check.py" edit-webmoat-config "$WEBMOAT_ROOT/config.json" "$BIND" "$ADVERTISE" "$SOURCES" || die_setup "webmoat config edit failed"
    if ! "$WEBMOAT_BIN" install --no-autostart --config "$WEBMOAT_ROOT/config.json" >"$WORK/webmoat-install2.log" 2>&1; then
      tail_file "$WORK/webmoat-install2.log"
      die_setup "webmoat reinstall failed"
    fi
    if ! "$WEBMOAT_PROGRAM" check --config "$WEBMOAT_ROOT/config.json" >"$WORK/webmoat-check.log" 2>&1; then
      tail_file "$WORK/webmoat-check.log"
      die_setup "webmoat check failed"
    fi
  fi
  echo "PASS webmoat check root=$WEBMOAT_ROOT"
}

setup_gatehouse_root() {
  mkdir -p "$GATEHOUSE_ROOT"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    cp "$GATEHOUSE_EXE" "$WORK/stage/gatehouse.exe" || die_setup "cannot stage windows gatehouse.exe"
    if ! "$WORK/stage/gatehouse.exe" install --no-autostart --config "$GATEHOUSE_ROOT_WIN\\config.json" >"$WORK/gatehouse-install1.log" 2>&1; then
      tail_file "$WORK/gatehouse-install1.log"
      die_setup "gatehouse install failed"
    fi
    "$PY" "$SMOKE_DIR/standalone-check.py" edit-gatehouse-config "$GATEHOUSE_ROOT/config.json" "$WEBMOAT_ROOT_WIN\\endpoint.json" "$MCP_PORT" || die_setup "gatehouse config edit failed"
    if ! "$WORK/stage/gatehouse.exe" install --no-autostart --config "$GATEHOUSE_ROOT_WIN\\config.json" >"$WORK/gatehouse-install2.log" 2>&1; then
      tail_file "$WORK/gatehouse-install2.log"
      die_setup "gatehouse reinstall failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" check --config "$GATEHOUSE_ROOT_WIN\\config.json" >"$WORK/gatehouse-check.log" 2>&1; then
      tail_file "$WORK/gatehouse-check.log"
      die_setup "gatehouse check failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" token mint --client smoke --label standalone --out "$WORK_WIN\\smoke.token" --config "$GATEHOUSE_ROOT_WIN\\config.json" >"$WORK/token-smoke.log" 2>&1; then
      tail_file "$WORK/token-smoke.log"
      die_setup "gatehouse smoke token mint failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" token mint --client local --label standalone --out "$GATEHOUSE_ROOT_WIN\\tokens\\local.token" --config "$GATEHOUSE_ROOT_WIN\\config.json" >"$WORK/token-local.log" 2>&1; then
      tail_file "$WORK/token-local.log"
      die_setup "gatehouse shim token mint failed"
    fi
  else
    if ! "$GATEHOUSE_BIN" install --no-autostart --config "$GATEHOUSE_ROOT/config.json" >"$WORK/gatehouse-install1.log" 2>&1; then
      tail_file "$WORK/gatehouse-install1.log"
      die_setup "gatehouse install failed"
    fi
    "$PY" "$SMOKE_DIR/standalone-check.py" edit-gatehouse-config "$GATEHOUSE_ROOT/config.json" "$WEBMOAT_ROOT/endpoint.json" "$MCP_PORT" || die_setup "gatehouse config edit failed"
    if ! "$GATEHOUSE_BIN" install --no-autostart --config "$GATEHOUSE_ROOT/config.json" >"$WORK/gatehouse-install2.log" 2>&1; then
      tail_file "$WORK/gatehouse-install2.log"
      die_setup "gatehouse reinstall failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" check --config "$GATEHOUSE_ROOT/config.json" >"$WORK/gatehouse-check.log" 2>&1; then
      tail_file "$WORK/gatehouse-check.log"
      die_setup "gatehouse check failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" token mint --client smoke --label standalone --out "$WORK/smoke.token" --config "$GATEHOUSE_ROOT/config.json" >"$WORK/token-smoke.log" 2>&1; then
      tail_file "$WORK/token-smoke.log"
      die_setup "gatehouse smoke token mint failed"
    fi
    if ! "$GATEHOUSE_PROGRAM" token mint --client local --label standalone --out "$GATEHOUSE_ROOT/tokens/local.token" --config "$GATEHOUSE_ROOT/config.json" >"$WORK/token-local.log" 2>&1; then
      tail_file "$WORK/token-local.log"
      die_setup "gatehouse shim token mint failed"
    fi
  fi
  echo "PASS gatehouse check and tokens minted root=$GATEHOUSE_ROOT"
}

start_webmoat() {
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    setsid "$WEBMOAT_PROGRAM" run --config "$WEBMOAT_ROOT_WIN\\config.json" \
      >"$WORK/webmoat-run.out" 2>"$WORK/webmoat-run.err" </dev/null &
  else
    setsid "$WEBMOAT_PROGRAM" run --config "$WEBMOAT_ROOT/config.json" \
      >"$WORK/webmoat-run.out" 2>"$WORK/webmoat-run.err" </dev/null &
  fi
  WEBMOAT_STARTED=1
  if ! "$PY" "$SMOKE_DIR/standalone-check.py" wait-lock "$WEBMOAT_ROOT" "webmoat.lock" 30; then
    tail_file "$WEBMOAT_ROOT/webmoat.log"
    tail_file "$WORK/webmoat-run.err"
    die_check "webmoat did not reach ready"
  fi
}

start_gatehouse() {
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    setsid "$GATEHOUSE_PROGRAM" run --config "$GATEHOUSE_ROOT_WIN\\config.json" \
      >"$WORK/gatehouse-run.out" 2>"$WORK/gatehouse-run.err" </dev/null &
  else
    setsid "$GATEHOUSE_PROGRAM" run --config "$GATEHOUSE_ROOT/config.json" \
      >"$WORK/gatehouse-run.out" 2>"$WORK/gatehouse-run.err" </dev/null &
  fi
  GATEHOUSE_STARTED=1
  if ! "$PY" "$SMOKE_DIR/standalone-check.py" wait-lock "$GATEHOUSE_ROOT" "gatehouse.lock" 30; then
    tail_file "$GATEHOUSE_ROOT/gatehouse.log"
    tail_file "$WORK/gatehouse-run.err"
    die_check "gatehouse did not reach ready"
  fi
}

wait_swept() {
  local tries=0 in_n=0 out_n=0
  while [ $tries -lt 100 ]; do
    in_n=$(find "$WEBMOAT_ROOT/spool/in" -mindepth 1 2>/dev/null | wc -l)
    out_n=$(find "$WEBMOAT_ROOT/spool/out" -mindepth 1 2>/dev/null | wc -l)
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

attempt() {
  local n=$1
  local capdir="$WORK/attempt$n"
  mkdir -p "$capdir"
  local rc=0
  echo "NOTE attempt $n http drive"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    local record_http_win=""
    record_http_win=$(wslpath -w "$capdir/record-http.json" 2>/dev/null || true)
    $WINPY_EXE $WINPY_ARG "$SMOKE_WIN\\standalone-check.py" http-drive "$MCP_PORT" "$WORK_WIN\\smoke.token" "$TEST_URL" "$record_http_win" 240
  else
    "$PY" "$SMOKE_DIR/standalone-check.py" http-drive "$MCP_PORT" "$WORK/smoke.token" "$TEST_URL" "$capdir/record-http.json" 240
  fi
  rc=$?
  if [ $rc -ne 0 ]; then
    echo "FAIL http drive failed on attempt $n"
    return 1
  fi
  "$PY" "$SMOKE_DIR/standalone-check.py" check-record "$capdir/record-http.json" "smoke" "$TEST_URL" || return 1
  wait_swept || return 1
  echo "NOTE attempt $n shim drive"
  if [ "$WINDOWS_SHAPE" = 1 ]; then
    local record_shim_win=""
    record_shim_win=$(wslpath -w "$capdir/record-shim.json" 2>/dev/null || true)
    $WINPY_EXE $WINPY_ARG "$SMOKE_WIN\\standalone-check.py" shim-drive "$GATEHOUSE_ROOT_WIN\\gatehouse.exe" "$GATEHOUSE_ROOT_WIN\\config.json" "$TEST_URL" "$record_shim_win" 240
  else
    "$PY" "$SMOKE_DIR/standalone-check.py" shim-drive "$GATEHOUSE_PROGRAM" "$GATEHOUSE_ROOT/config.json" "$TEST_URL" "$capdir/record-shim.json" 240
  fi
  rc=$?
  if [ $rc -ne 0 ]; then
    echo "FAIL shim drive failed on attempt $n"
    return 1
  fi
  "$PY" "$SMOKE_DIR/standalone-check.py" check-record "$capdir/record-shim.json" "local" "$TEST_URL" || return 1
  wait_swept || return 1
  "$PY" "$SMOKE_DIR/standalone-check.py" check-egress-log "$WEBMOAT_ROOT/webmoat.log" "example.com" || return 1
  return 0
}

setup_env
setup_webmoat_root
setup_gatehouse_root
remove_container
start_webmoat
start_gatehouse

attempt_rc=1
for try_n in 1 2 3; do
  attempt "$try_n"
  attempt_rc=$?
  if [ $attempt_rc = 0 ]; then
    break
  fi
  if [ $try_n -lt 3 ]; then
    echo "NOTE standalone attempt $try_n failed, retrying"
    remove_container
  fi
done
if [ $attempt_rc != 0 ]; then
  tail_file "$WEBMOAT_ROOT/webmoat.log"
  tail_file "$GATEHOUSE_ROOT/gatehouse.log"
  if "$DOCKER" container inspect "$CONTAINER_NAME" >/dev/null 2>&1; then
    "$DOCKER" logs "$CONTAINER_NAME" 2>&1 | tail -n 40 || true
  fi
  die_check "standalone-roundtrip check failed"
fi

echo "PASS standalone-roundtrip complete (workdir kept at $WORK)"
exit 0
