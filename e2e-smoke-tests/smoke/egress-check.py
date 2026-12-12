#!/usr/bin/env python3
"""Host-side helper for egress-only.sh: lock wait, task submit and
poll over the webmoat loopback task routes, the runner config edit,
and egress result and log assertions.
Exit 0 pass, 1 check failed, 2 setup or usage wrong."""
import json
import sys
import time
import urllib.request
import urllib.error
from datetime import datetime, timezone
from pathlib import Path


def fail(label):
    print(f"FAIL {label}")
    return 1


def ok(label):
    print(f"PASS {label}")
    return 0


def load_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def unwrap(body):
    data = body.get("data") if isinstance(body, dict) else None
    return data if isinstance(data, dict) else body


def http_json(method, url, payload=None, timeout=5):
    data = None
    headers = {}
    if payload is not None:
        data = json.dumps(payload).encode("utf-8")
        headers["content-type"] = "application/json"
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.status, json.loads(resp.read().decode("utf-8"))


def cmd_wait_lock(root, timeout_s):
    lock = Path(root) / "webmoat.lock"
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        try:
            body = load_json(lock)
            if body.get("phase") == "ready":
                return ok("webmoat lock ready")
        except Exception:
            pass
        time.sleep(0.25)
    return fail("webmoat lock never ready")


def cmd_lock_pid(root):
    try:
        print(load_json(Path(root) / "webmoat.lock").get("pid", ""))
        return 0
    except Exception:
        print("")
        return 0


def cmd_task(endpoint_file, task_id, url, engine, record_out, timeout_s):
    try:
        endpoint = load_json(endpoint_file)
        port = int(endpoint["port"])
    except Exception as exc:
        print(f"FAIL setup cannot read endpoint file: {exc}")
        return 2
    base = f"http://127.0.0.1:{port}"
    created = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")
    envelope = {
        "v": 1,
        "taskId": task_id,
        "client": "smoke",
        "query": "What does the example page say?",
        "urls": [url],
        "engine": engine,
        "budget": {"bodyBytes": 4194304, "answerTokens": 512},
        "deadlineMs": 180000,
        "schema": "record-v1",
        "createdAt": created,
    }
    try:
        status, body = http_json("POST", f"{base}/v1/tasks", envelope, timeout=10)
    except urllib.error.HTTPError as exc:
        detail = exc.read().decode("utf-8", errors="replace")[:300]
        print(f"FAIL task submit http {exc.code} {detail}")
        return 1
    except Exception as exc:
        print(f"FAIL task submit: {exc}")
        return 1
    if status != 202:
        print(f"FAIL task submit status {status}")
        return 1
    print(f"PASS task submitted {task_id} state={unwrap(body).get('state')}")
    deadline = time.time() + timeout_s
    last_state = "unknown"
    while time.time() < deadline:
        try:
            _, body = http_json("GET", f"{base}/v1/tasks/{task_id}", timeout=5)
        except Exception:
            time.sleep(0.5)
            continue
        data = unwrap(body)
        last_state = str(data.get("state"))
        record = data.get("record")
        if record is not None:
            Path(record_out).write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
            print(
                f"PASS task record outcome={record.get('outcome')} "
                f"reason={record.get('reason')}"
            )
            return 0
        time.sleep(0.5)
    print(f"FAIL task record timeout last_state={last_state}")
    return 1


def cmd_edit_config(config_file, bind, advertise, sources_csv, hosts_csv):
    cfg = load_json(config_file)
    cfg["egress"]["bind"] = bind
    cfg["egress"]["advertise"] = advertise
    cfg["egress"]["allowedSources"] = [s for s in sources_csv.split(",") if s]
    cfg["clients"] = {
        "smoke": {
            "hosts": [h for h in hosts_csv.split(",") if h],
            "pendingMax": 16,
        }
    }
    Path(config_file).write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
    print("PASS config edited for egress runner")
    return 0


def cmd_check_record(record_file, url):
    failed = 0
    try:
        record = load_json(record_file)
    except Exception as exc:
        return fail(f"record readable ({exc})")
    checks = [
        (record.get("outcome") == "failed", "record outcome failed"),
        ((record.get("reason") or "") == "no_model_key", "record reason no_model_key"),
        (record.get("client") == "smoke", "record client smoke"),
    ]
    for cond, label in checks:
        failed += 0 if cond else fail(label)
    sources = record.get("sources") if isinstance(record.get("sources"), list) else []
    cond = (
        len(sources) == 1
        and sources[0].get("url") == url
        and str(sources[0].get("finalUrl", "")).startswith("https://example.com")
    )
    failed += 0 if cond else fail("record sources carry the fetched page")
    if not failed:
        ok("record checks")
    return 1 if failed else 0


def cmd_check_result(result_file, url):
    failed = 0
    try:
        result = load_json(result_file)
    except Exception as exc:
        return fail(f"result file captured ({exc})")
    ok("result file observed in spool/out")
    pages = result.get("pages") if isinstance(result.get("pages"), list) else []
    if len(pages) != 1:
        return fail("result one pages entry")
    page = pages[0]
    checks = [
        (page.get("status") == "ok", "page ok through egress listener"),
        (isinstance(page.get("body"), str) and "Example Domain" in page["body"], "page body is the public example page"),
        (int(page.get("statusCode") or 0) == 200, "page statusCode 200"),
        (str(page.get("finalUrl", "")).startswith("https://example.com"), "page finalUrl example.com"),
    ]
    for cond, label in checks:
        failed += 0 if cond else fail(label)
    if not failed:
        ok("result page fetched through the egress listener")
    return 1 if failed else 0


def cmd_check_log(log_file, host):
    try:
        lines = Path(log_file).read_text(encoding="utf-8", errors="replace").splitlines()
    except Exception as exc:
        return fail(f"webmoat log readable ({exc})")
    for line in lines:
        if f"host={host}" in line and "result=allow" in line:
            return ok(f"egress log allow line for {host}")
    return fail(f"egress log allow line for {host} not found")


def main(argv):
    if len(argv) < 2:
        print("usage: egress-check.py wait-lock|lock-pid|task|edit-egress-config|check-record|check-egress-result|check-egress-log ...")
        return 2
    cmd = argv[1]
    try:
        if cmd == "wait-lock":
            return cmd_wait_lock(argv[2], int(argv[3]))
        if cmd == "lock-pid":
            return cmd_lock_pid(argv[2])
        if cmd == "task":
            return cmd_task(argv[2], argv[3], argv[4], argv[5], argv[6], int(argv[7]))
        if cmd == "edit-egress-config":
            return cmd_edit_config(argv[2], argv[3], argv[4], argv[5], argv[6])
        if cmd == "check-record":
            return cmd_check_record(argv[2], argv[3])
        if cmd == "check-egress-result":
            return cmd_check_result(argv[2], argv[3])
        if cmd == "check-egress-log":
            return cmd_check_log(argv[2], argv[3])
    except IndexError:
        print(f"FAIL setup missing arguments for {cmd}")
        return 2
    print(f"FAIL setup unknown subcommand {cmd}")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
