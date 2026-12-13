#!/usr/bin/env python3
"""Host-side helper for spool-roundtrip.sh: lock wait, task submit and
poll over the webmoat loopback task routes, spool file assertions, the
runner config edit, and fake container definition generation.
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
        "query": "What does the test page say?",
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
        print(f"FAIL task submit http {exc.code}")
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


def cmd_reason(record_file):
    try:
        print(load_json(record_file).get("reason") or "")
        return 0
    except Exception:
        print("")
        return 0


def cmd_check_in(batch_file, task_file, task_id, url, per_file):
    failed = 0
    try:
        batch = load_json(batch_file)
    except Exception as exc:
        return fail(f"batch file captured ({exc})")
    failed += 0 if set(batch) == {"v", "batchId", "tag", "deadlineAt", "maxTasks", "perFileBytes"} else fail("batch file keys exact")
    if set(batch) == {"v", "batchId", "tag", "deadlineAt", "maxTasks", "perFileBytes"}:
        ok("batch file keys exact")
        subchecks = [
            (batch.get("v") == 1, "batch v1"),
            (
                len(str(batch.get("tag", ""))) == 32
                and all(c in "0123456789abcdef" for c in str(batch.get("tag", ""))),
                "batch tag 32 hex",
            ),
            (batch.get("maxTasks") == 1, "batch maxTasks 1"),
            (batch.get("perFileBytes") == int(per_file), "batch perFileBytes from config"),
            (len(Path(batch_file).read_bytes()) <= 1024, "batch file within 1 KiB cap"),
        ]
        for cond, label in subchecks:
            if cond:
                ok(label)
            else:
                failed += fail(label)
    try:
        task = load_json(task_file)
    except Exception as exc:
        return fail(f"task file captured ({exc})") + failed
    keys = {"v", "taskId", "query", "urls", "engine", "deadlineAt", "maxBytes"}
    if set(task) == keys:
        ok("task file keys exact, no client or host list inside")
    else:
        failed += fail("task file keys exact, no client or host list inside")
    if set(task) == keys:
        subchecks = [
            (task.get("taskId") == task_id, "task file taskId"),
            (task.get("urls") == [url], "task file urls"),
            (task.get("engine") in ("chromium", "firefox"), "task file engine"),
            (len(Path(task_file).read_bytes()) <= 32 * 1024, "task file within 32 KiB cap"),
        ]
        for cond, label in subchecks:
            if cond:
                ok(label)
            else:
                failed += fail(label)
    return 1 if failed else 0


def cmd_check_result(result_file, task_id, engine, url):
    failed = 0
    try:
        result = load_json(result_file)
    except Exception as exc:
        return fail(f"result file captured ({exc})")
    ok("result file observed in spool/out")
    checks = [
        (result.get("v") == 1, "result v1"),
        (result.get("taskId") == task_id, "result taskId"),
        (result.get("engine") == engine, "result engine"),
        (isinstance(result.get("pages"), list) and len(result["pages"]) == 1, "result one pages entry"),
    ]
    for cond, label in checks:
        if cond:
            ok(label)
        else:
            failed += fail(label)
    if not checks[3][0]:
        return 1
    page = result["pages"][0]
    page_checks = [
        (page.get("status") == "ok", "page ok"),
        (isinstance(page.get("body"), str) and "Renders in both engines" in page["body"], "page body marker"),
        (str(page.get("finalUrl", "")).startswith(url), "page finalUrl local page"),
        (page.get("statusCode") == 200, "page statusCode 200"),
        (page.get("error") is None, "page no error"),
        (
            isinstance(page.get("hidden"), list)
            and any("hidden smoke marker" in str(h.get("text", "")) for h in page["hidden"]),
            "page hidden text extracted",
        ),
    ]
    for cond, label in page_checks:
        if cond:
            ok(label)
        else:
            failed += fail(label)
    return 1 if failed else 0


def cmd_check_record(record_file, outcome, reason, url):
    failed = 0
    try:
        record = load_json(record_file)
    except Exception as exc:
        return fail(f"record readable ({exc})")
    checks = [
        (record.get("outcome") == outcome, f"record outcome {outcome}"),
        ((record.get("reason") or "") == reason, f"record reason {reason}"),
        (record.get("client") == "smoke", "record client smoke"),
    ]
    for cond, label in checks:
        if cond:
            ok(label)
        else:
            failed += fail(label)
    if url != "-":
        sources = record.get("sources") if isinstance(record.get("sources"), list) else []
        cond = len(sources) == 1 and sources[0].get("url") == url and sources[0].get("finalUrl", "").startswith(url)
        failed += 0 if cond else fail("record sources carry the fetched page")
    return 1 if failed else 0


def cmd_edit_config(config_file):
    cfg = load_json(config_file)
    cfg["egress"]["bind"] = "127.0.0.1:8899"
    cfg["egress"]["advertise"] = "http://127.0.0.1:8899"
    cfg["egress"]["allowedSources"] = ["127.0.0.1/32", "10.89.0.0/24"]
    cfg["clients"] = {"smoke": {"hosts": ["127.0.0.1"], "pendingMax": 16}}
    Path(config_file).write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
    print("PASS config edited for smoke client and loopback egress")
    return 0


def cmd_fake_definition(real_def, out_def, fake_script, spool_abs, advertise, mode):
    definition = load_json(real_def)
    in_dir = f"{spool_abs}/in"
    out_dir = f"{spool_abs}/out"

    def cmd(program, args):
        return {"program": program, "args": args, "timeoutMs": 30000}

    definition["commands"] = {
        "start": cmd(
            fake_script,
            [
                mode,
                in_dir,
                out_dir,
                advertise,
                "--memory",
                "4096m",
                "--dns",
                "127.0.0.1",
                "--network",
                "webmoat-net",
                "--add-host",
                "host.docker.internal:host-gateway",
            ],
        ),
        "remove": cmd("/bin/true", []),
        "stop": cmd("/bin/true", []),
        "repair": cmd("/bin/true", []),
    }
    definition["probe"] = {
        "program": "/bin/echo",
        "args": ["healthy"],
        "timeoutMs": 2000,
        "expectExit": 0,
        "expectOutput": "healthy",
    }
    definition["state"] = {
        "program": fake_script,
        "args": ["state", in_dir, out_dir],
        "timeoutMs": 2000,
        "format": ["status", "exitCode"],
    }
    Path(out_def).write_text(json.dumps(definition, indent=2) + "\n", encoding="utf-8")
    print(f"PASS fake container definition written mode={mode}")
    return 0


def cmd_strip_proxy_env(def_file, advertise):
    definition = load_json(def_file)
    args = definition["commands"]["start"]["args"]
    proxy_keys = {"HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"}
    kept = []
    i = 0
    while i < len(args):
        if (
            args[i] == "--env"
            and i + 1 < len(args)
            and "=" in args[i + 1]
            and args[i + 1].split("=", 1)[0] in proxy_keys
        ):
            i += 2
            continue
        kept.append(args[i])
        i += 1
    image = kept[-1]
    kept = kept[:-1] + ["--env", f"WEBMOAT_ADVERTISE={advertise}", image]
    definition["commands"]["start"]["args"] = kept
    Path(def_file).write_text(json.dumps(definition, indent=2) + "\n", encoding="utf-8")
    print("PASS proxy env stripped from harness definition (test page fetched direct)")
    return 0


def main(argv):
    if len(argv) < 2:
        print("usage: spool-check.py wait-lock|task|reason|check-in|check-result|check-record|edit-config|fake-definition ...")
        return 2
    cmd = argv[1]
    try:
        if cmd == "wait-lock":
            return cmd_wait_lock(argv[2], int(argv[3]))
        if cmd == "task":
            return cmd_task(argv[2], argv[3], argv[4], argv[5], argv[6], int(argv[7]))
        if cmd == "reason":
            return cmd_reason(argv[2])
        if cmd == "check-in":
            return cmd_check_in(argv[2], argv[3], argv[4], argv[5], argv[6])
        if cmd == "check-result":
            return cmd_check_result(argv[2], argv[3], argv[4], argv[5])
        if cmd == "check-record":
            return cmd_check_record(argv[2], argv[3], argv[4], argv[5])
        if cmd == "edit-config":
            return cmd_edit_config(argv[2])
        if cmd == "fake-definition":
            return cmd_fake_definition(argv[2], argv[3], argv[4], argv[5], argv[6], argv[7])
        if cmd == "strip-proxy-env":
            return cmd_strip_proxy_env(argv[2], argv[3])
    except IndexError:
        print(f"FAIL setup missing arguments for {cmd}")
        return 2
    print(f"FAIL setup unknown subcommand {cmd}")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
