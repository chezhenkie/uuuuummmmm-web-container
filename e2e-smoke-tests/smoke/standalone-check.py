#!/usr/bin/env python3
"""Host-side helper for standalone-roundtrip.sh: lock waits, the
runner config edits, record and egress-log assertions, and the live
MCP drives. The HTTP drive speaks raw JSON-RPC to the gatehouse /mcp
endpoint with a bearer token file; the shim drive spawns the real
gatehouse mcp stdio shim the way an agent client spawns it and
speaks newline JSON-RPC to it. Both drives run one ask (the runner
sets askWaitMs to its 5000 minimum, so ask returns the running task
id), poll result until the record is cached, and confirm the second
result read answers not_found consumed.
Exit 0 pass, 1 check failed, 2 setup or usage wrong."""
import json
import queue
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

TEST_HOST = "example.com"


def fail(label):
    print(f"FAIL {label}")
    return 1


def ok(label):
    print(f"PASS {label}")
    return 0


def load_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def cmd_wait_lock(root, lock_name, timeout_s):
    lock = Path(root) / lock_name
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        try:
            body = load_json(lock)
            if body.get("phase") == "ready":
                return ok(f"{lock_name} ready")
        except Exception:
            pass
        time.sleep(0.25)
    return fail(f"{lock_name} never ready")


def cmd_lock_pid(root, lock_name):
    try:
        print(load_json(Path(root) / lock_name).get("pid", ""))
        return 0
    except Exception:
        print("")
        return 0


def cmd_edit_webmoat_config(config_file, bind, advertise, sources_csv):
    cfg = load_json(config_file)
    cfg["egress"]["bind"] = bind
    cfg["egress"]["advertise"] = advertise
    cfg["egress"]["allowedSources"] = [s for s in sources_csv.split(",") if s]
    cfg["clients"] = {
        name: {"hosts": [TEST_HOST], "pendingMax": 16}
        for name in ("smoke", "local")
    }
    Path(config_file).write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
    print("PASS config edited for standalone runner webmoat")
    return 0


def cmd_edit_gatehouse_config(config_file, webmoat_endpoint, mcp_port):
    cfg = load_json(config_file)
    cfg["forward"]["webmoatEndpoint"] = webmoat_endpoint
    cfg["mcp"]["port"] = int(mcp_port)
    cfg["task"]["askWaitMs"] = 5000
    cfg["task"]["deadlineMs"] = 240000
    Path(config_file).write_text(json.dumps(cfg, indent=2) + "\n", encoding="utf-8")
    print("PASS config edited for standalone runner gatehouse")
    return 0


def cmd_check_record(record_file, client, url):
    failed = 0
    try:
        record = load_json(record_file)
    except Exception as exc:
        return fail(f"record readable ({exc})")
    checks = [
        (record.get("outcome") == "failed", f"record outcome failed (got {record.get('outcome')})"),
        ((record.get("reason") or "") == "no_model_key", f"record reason no_model_key (got {record.get('reason')})"),
        (record.get("client") == client, f"record client {client} (got {record.get('client')})"),
        (isinstance(record.get("taskId"), str) and len(record["taskId"]) >= 8, "record taskId present"),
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
    warnings = record.get("warnings") if isinstance(record.get("warnings"), list) else None
    failed += 0 if warnings is not None else fail("record carries a warnings list from screening")
    if not failed:
        ok("record checks")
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


def tool_text(body):
    """Return (is_error, parsed_text_json_or_none) for a JSON-RPC reply."""
    result = body.get("result") if isinstance(body, dict) else None
    if not isinstance(result, dict):
        return True, None
    content = result.get("content")
    if not isinstance(content, list) or not content:
        return True, None
    text = content[0].get("text") if isinstance(content[0], dict) else None
    if not isinstance(text, str):
        return True, None
    try:
        return bool(result.get("isError")), json.loads(text)
    except Exception:
        return True, None


def record_in(payload):
    return isinstance(payload, dict) and "outcome" in payload


class HttpMcp:
    def __init__(self, port, token):
        self.base = f"http://127.0.0.1:{port}/mcp"
        self.token = token
        self.next_id = 0

    def call(self, method, params=None, token="bearer", timeout=10):
        self.next_id += 1
        payload = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            payload["params"] = params
        data = json.dumps(payload).encode("utf-8")
        headers = {
            "content-type": "application/json",
            "accept": "application/json, text/event-stream",
        }
        if token == "bearer":
            headers["authorization"] = f"Bearer {self.token}"
        req = urllib.request.Request(self.base, data=data, headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                raw = resp.read().decode("utf-8")
                return resp.status, (json.loads(raw) if raw.strip() else {})
        except urllib.error.HTTPError as exc:
            raw = exc.read().decode("utf-8", errors="replace")
            try:
                return exc.code, json.loads(raw)
            except Exception:
                return exc.code, {"raw": raw}

    def notify(self):
        payload = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        data = json.dumps(payload).encode("utf-8")
        headers = {
            "content-type": "application/json",
            "accept": "application/json, text/event-stream",
            "authorization": f"Bearer {self.token}",
        }
        req = urllib.request.Request(self.base, data=data, headers=headers, method="POST")
        with urllib.request.urlopen(req, timeout=10) as resp:
            resp.read()
            return resp.status


def ask_and_poll(call, send_ask, record_out, timeout_s, label):
    """Shared ask/poll/read-once flow for both transports. send_ask()
    returns the parsed tool payload of the ask reply. Returns 0 on
    pass, 1 on check failure."""
    payload = send_ask()
    if payload is None:
        print(f"FAIL {label} ask reply unreadable")
        return 1
    if record_in(payload):
        print(f"FAIL {label} ask returned a record inside the wait, want the running task id")
        return 1
    task_id = payload.get("taskId") if isinstance(payload, dict) else None
    if not isinstance(task_id, str) or payload.get("state") != "running":
        print(f"FAIL {label} ask did not return a running task id: {payload}")
        return 1
    ok(f"{label} ask returned running task {task_id}")
    deadline = time.time() + timeout_s
    record = None
    while time.time() < deadline:
        payload = call(task_id)
        if payload is None:
            print(f"FAIL {label} result reply unreadable")
            return 1
        if isinstance(payload, dict) and payload.get("error"):
            print(f"FAIL {label} result tool error {payload.get('error')}")
            return 1
        if record_in(payload):
            record = payload
            break
        if isinstance(payload, dict) and payload.get("state") in ("running", "queued"):
            time.sleep(1)
            continue
        print(f"FAIL {label} result reply unexpected: {payload}")
        return 1
    if record is None:
        print(f"FAIL {label} record never arrived within {timeout_s} s")
        return 1
    Path(record_out).write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    ok(f"{label} result returned the record outcome={record.get('outcome')} reason={record.get('reason')}")
    payload = call(task_id)
    err = payload.get("error") if isinstance(payload, dict) else None
    if not (isinstance(err, dict) and err.get("code") == "not_found" and err.get("details", {}).get("reason") == "consumed"):
        print(f"FAIL {label} second result read did not answer consumed: {payload}")
        return 1
    ok(f"{label} second result read answers not_found consumed")
    return 0


def cmd_http_drive(port, token_file, url, record_out, timeout_s):
    try:
        token = Path(token_file).read_text(encoding="utf-8").strip()
    except Exception as exc:
        print(f"FAIL setup cannot read token file: {exc}")
        return 2
    if not token.startswith("gh_"):
        print("FAIL setup token file does not hold a gatehouse token")
        return 2
    mcp = HttpMcp(int(port), token)

    status, _ = mcp.call("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "standalone-runner", "version": "0"}}, token=None)
    if status != 401:
        print(f"FAIL http initialize without a token answered {status}, want 401")
        return 1
    ok("http initialize without a token answers 401")

    status, body = mcp.call("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "standalone-runner", "version": "0"}})
    result = body.get("result") if isinstance(body, dict) else None
    info = result.get("serverInfo") if isinstance(result, dict) else None
    if status != 200 or not isinstance(info, dict) or info.get("name") != "gatehouse":
        print(f"FAIL http initialize status {status}: {body}")
        return 1
    ok("http initialize answers gatehouse serverInfo")
    if mcp.notify() != 202:
        print("FAIL http notifications/initialized did not answer 202")
        return 1
    ok("http notifications/initialized answers 202")

    status, body = mcp.call("tools/list")
    result = body.get("result") if isinstance(body, dict) else None
    tools = result.get("tools") if isinstance(result, dict) else None
    names = [t.get("name") for t in tools] if isinstance(tools, list) else []
    if status != 200 or "ask" not in names or "result" not in names:
        print(f"FAIL http tools/list status {status} tools {names}")
        return 1
    ok("http tools/list carries ask and result")

    status, body = mcp.call("ping")
    if status != 200 or not isinstance(body.get("result"), dict):
        print(f"FAIL http ping status {status}: {body}")
        return 1
    ok("http ping answers")

    def call_tool(name, arguments, timeout=10):
        status, body = mcp.call("tools/call", {"name": name, "arguments": arguments}, timeout=timeout)
        if status != 200:
            return {"error": {"code": f"http_{status}"}}
        is_error, payload = tool_text(body)
        if payload is None:
            return None
        if is_error:
            return {"error": payload.get("error", {})}
        return payload

    bad = call_tool("ask", {"query": "What does the page say?"})
    err = bad.get("error") if isinstance(bad, dict) else None
    if not (isinstance(err, dict) and err.get("code") == "invalid"):
        print(f"FAIL http ask without urls did not answer invalid: {bad}")
        return 1
    ok("http ask without urls answers invalid")

    def send_ask():
        return call_tool("ask", {"query": "What does the example page say?", "urls": [url], "engine": "chromium"}, timeout=30)

    def poll(task_id):
        return call_tool("result", {"taskId": task_id})

    return ask_and_poll(poll, send_ask, record_out, int(timeout_s), "http")


class ShimClient:
    def __init__(self, exe, config):
        self.proc = subprocess.Popen(
            [exe, "mcp", "--config", config],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=None,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )
        self.lines = queue.Queue()
        self.next_id = 0

        def reader():
            for line in self.proc.stdout:
                self.lines.put(line.rstrip("\n"))
            self.lines.put(None)

        self.thread = threading.Thread(target=reader, daemon=True)
        self.thread.start()

    def send(self, method, params=None, wait=True, timeout=35):
        self.next_id += 1
        local_id = self.next_id
        payload = {"jsonrpc": "2.0", "id": local_id, "method": method}
        if params is not None:
            payload["params"] = params
        self.proc.stdin.write(json.dumps(payload) + "\n")
        self.proc.stdin.flush()
        if not wait:
            return None
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                line = self.lines.get(timeout=max(0.1, deadline - time.time()))
            except queue.Empty:
                return None
            if line is None:
                return None
            if not line.strip():
                continue
            try:
                body = json.loads(line)
            except Exception:
                continue
            if isinstance(body, dict) and body.get("id") == local_id:
                return body
        return None

    def close(self):
        try:
            if self.proc.stdin:
                self.proc.stdin.close()
        except Exception:
            pass
        try:
            return self.proc.wait(timeout=10)
        except Exception:
            self.proc.kill()
            return 1


def cmd_shim_drive(exe, config, url, record_out, timeout_s):
    client = ShimClient(exe, config)
    try:
        body = client.send("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "standalone-runner", "version": "0"}})
        result = body.get("result") if isinstance(body, dict) else None
        info = result.get("serverInfo") if isinstance(result, dict) else None
        if not isinstance(info, dict) or info.get("name") != "gatehouse":
            print(f"FAIL shim initialize: {body}")
            return 1
        ok("shim initialize answers gatehouse serverInfo")
        client.send("notifications/initialized", wait=False)
        body = client.send("tools/list")
        result = body.get("result") if isinstance(body, dict) else None
        tools = result.get("tools") if isinstance(result, dict) else None
        names = [t.get("name") for t in tools] if isinstance(tools, list) else []
        if "ask" not in names or "result" not in names:
            print(f"FAIL shim tools/list tools {names}")
            return 1
        ok("shim tools/list carries ask and result")

        def call_tool(name, arguments, timeout=35):
            body = client.send("tools/call", {"name": name, "arguments": arguments}, timeout=timeout)
            if body is None:
                return None
            if isinstance(body, dict) and "error" in body and not isinstance(body.get("result"), dict):
                return {"error": body.get("error", {})}
            is_error, payload = tool_text(body)
            if payload is None:
                return None
            if is_error:
                return {"error": payload.get("error", {})}
            return payload

        def send_ask():
            return call_tool("ask", {"query": "What does the example page say?", "urls": [url], "engine": "chromium"}, timeout=40)

        def poll(task_id):
            return call_tool("result", {"taskId": task_id})

        rc = ask_and_poll(poll, send_ask, record_out, int(timeout_s), "shim")
        return rc
    finally:
        code = client.close()
        if code != 0:
            print(f"FAIL shim exit code {code}")
            sys.exit(1)


def main(argv):
    if len(argv) < 2:
        print("usage: standalone-check.py wait-lock|lock-pid|edit-webmoat-config|edit-gatehouse-config|check-record|check-egress-log|http-drive|shim-drive ...")
        return 2
    cmd = argv[1]
    try:
        if cmd == "wait-lock":
            return cmd_wait_lock(argv[2], argv[3], int(argv[4]))
        if cmd == "lock-pid":
            return cmd_lock_pid(argv[2], argv[3])
        if cmd == "edit-webmoat-config":
            return cmd_edit_webmoat_config(argv[2], argv[3], argv[4], argv[5])
        if cmd == "edit-gatehouse-config":
            return cmd_edit_gatehouse_config(argv[2], argv[3], argv[4])
        if cmd == "check-record":
            return cmd_check_record(argv[2], argv[3], argv[4])
        if cmd == "check-egress-log":
            return cmd_check_log(argv[2], argv[3])
        if cmd == "http-drive":
            return cmd_http_drive(argv[2], argv[3], argv[4], argv[5], argv[6])
        if cmd == "shim-drive":
            return cmd_shim_drive(argv[2], argv[3], argv[4], argv[5], argv[6])
    except IndexError:
        print(f"FAIL setup missing arguments for {cmd}")
        return 2
    print(f"FAIL setup unknown subcommand {cmd}")
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
