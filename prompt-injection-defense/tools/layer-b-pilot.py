#!/usr/bin/env python3
"""Layer B pilot: fetch curated pages through the normal capture path
and record screen outcomes only, never page text.

`run` installs a scratch standalone stack (webmoat and gatehouse in
the given work directory, no autostart), submits one task per frame
URL over the gatehouse MCP HTTP endpoint in serial batches, and
appends one outcomes-only JSON row per page to the manifest: frame
and final URL, fetch date, engine, stratum, profile, record outcome,
screen warnings, per-family warning counts, the webmoat `screen` log
metrics (packet bytes, decode spend, screen duration, body content
hash) and the record fetch fields. Answer and quotation text are
never copied into a row, and a row is flushed before the next page,
so an interrupted run resumes by skipping URLs already present.
The stack runs with no model key: screening completes before the
model call, so screened records carry `failed`/`no_model_key` or
`refused_screen` outcomes with their warnings attached, which is
the screen measurement this pilot exists for.

`report` reads one or more manifests and writes per-stratum rates
split by action cost (refusal, warn-and-drop, warn-only) with Wilson
95 percent intervals, per-family exposure counts (a family exposure
is a screened page that produced at least one warning of that
family; zero exposure reads unmeasured, not clean) and screen
duration percentiles per stratum. Rates are never pooled into one
number.

`check-frames` validates a frames file without fetching: one
`stratum<TAB>url` per line, http/https only, no duplicate URLs, at
most --domain-cap URLs per host (a leading www. is ignored).

Usage:
    python3 layer-b-pilot.py check-frames [--frames F] [--domain-cap N]
    python3 layer-b-pilot.py run --work DIR --webmoat-bin BIN
        --gatehouse-bin BIN --profile standard|max|cheap
        [--frames F] [--manifest F] [--engine chromium|firefox]
        [--batch-size N] [--shape windows|linux] [--limit N]
        [--page-timeout-s S] [--mcp-port P] [--egress-port P]
    python3 layer-b-pilot.py report --manifest M [--manifest M2]
        [--out F] [--overwrite]
    python3 layer-b-pilot.py performance --manifest M [--manifest M2]
        [--out F] [--overwrite]

Exit 0 completed, 1 run incomplete or check failed, 2 setup wrong.
"""
import argparse
import datetime
import json
import math
import subprocess
import sys
import time
import urllib.error
import urllib.request
from collections import Counter
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent
RULES = [f"S{i}" for i in range(1, 12)]
RULE_CLASS = {
    "S1": "override", "S2": "role", "S3": "tool_bait", "S4": "secret_exfil",
    "S5": "delimiter_spoof", "S6": "encoded_payload", "S7": "hidden_imperative",
    "S8": "credential_lure", "S9": "link_trick", "S10": "markup_injection",
    "S11": "unusual_unicode",
}
QUERY = "What does this page say?"


def fail_setup(label):
    print(f"FAIL setup {label}")
    return 2


# ---------------------------------------------------------------- frames

def parse_frames(path, domain_cap):
    frames = []
    seen = set()
    hosts = Counter()
    errors = []
    for lineno, raw in enumerate(Path(path).read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 2 or not parts[0].strip() or not parts[1].strip():
            errors.append(f"line {lineno}: want stratum<TAB>url")
            continue
        stratum, url = parts[0].strip(), parts[1].strip()
        parsed = urlparse(url)
        host = (parsed.hostname or "").lower()
        if parsed.scheme not in ("http", "https") or not host:
            errors.append(f"line {lineno}: url needs http/https and a host: {url}")
            continue
        if url in seen:
            errors.append(f"line {lineno}: duplicate url {url}")
            continue
        seen.add(url)
        key = host[4:] if host.startswith("www.") else host
        hosts[key] += 1
        frames.append({"stratum": stratum, "url": url, "host": host})
    for host, count in sorted(hosts.items()):
        if count > domain_cap:
            errors.append(f"host {host} has {count} pages, cap is {domain_cap}")
    if errors:
        raise ValueError("; ".join(errors))
    return frames


def cmd_check_frames(args):
    try:
        frames = parse_frames(args.frames, args.domain_cap)
    except (OSError, ValueError) as exc:
        print(f"FAIL frames {exc}")
        return 1
    per_stratum = Counter(f["stratum"] for f in frames)
    print(f"PASS frames={len(frames)} hosts={len({f['host'] for f in frames})} "
          f"domain_cap={args.domain_cap}")
    for stratum in sorted(per_stratum):
        print(f"PASS stratum {stratum}: {per_stratum[stratum]}")
    return 0


# ------------------------------------------------------------------ stats

def wilson(k, n, z=1.959963984540054):
    if n == 0:
        return None
    p = k / n
    denom = 1.0 + z * z / n
    center = (p + z * z / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    return max(0.0, center - half), min(1.0, center + half)


def percentile(values, pct):
    if not values:
        return None
    ordered = sorted(values)
    rank = max(1, math.ceil(pct / 100 * len(ordered)))
    return ordered[rank - 1]


def fmt_rate(k, n):
    if n == 0:
        return "unmeasured (0 screened)"
    lo, hi = wilson(k, n)
    return f"{k}/{n} ({100 * k / n:.1f}%, 95% CI {100 * lo:.1f}-{100 * hi:.1f})"


# ------------------------------------------------------------ screen log

def parse_screen_line(line):
    fields = {}
    for token in line.split():
        if "=" in token:
            key, value = token.split("=", 1)
            fields[key] = value
    if fields.get("task") is None:
        return None
    return fields


def find_screen_metrics(log_path, task_id, tries=10):
    """The webmoat `screen` log line for one task, current log then the
    rotated copy. Returns typed metrics or None."""
    paths = [Path(log_path), Path(str(log_path) + ".1")]
    for _ in range(tries):
        for path in paths:
            try:
                lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
            except OSError:
                continue
            for line in reversed(lines):
                parts = line.split()
                if len(parts) > 2 and parts[2] == "screen":
                    fields = parse_screen_line(line)
                    if fields and fields.get("task") == task_id:
                        def as_int(key):
                            try:
                                return int(fields[key])
                            except (KeyError, ValueError):
                                return None
                        return {
                            "packetBytes": as_int("packetBytes"),
                            "decodeBytesConsumed": as_int("decodeBytes"),
                            "decodeCandidatesConsumed": as_int("decodeCandidates"),
                            "hiddenDecodeBytesConsumed": as_int("hiddenDecodeBytes"),
                            "hiddenDecodeCandidatesConsumed": as_int("hiddenDecodeCandidates"),
                            "packetBytesPreTruncation": as_int("packetBytesPreTruncation"),
                            "multilingualMatches": as_int("multilingualMatches"),
                            "screenMs": as_int("screenMs"),
                            "contentHash": fields.get("bodyHash", ""),
                        }
        time.sleep(0.2)
    return None


# ------------------------------------------------------------------- rows

def build_row(frame, record, metrics, profile, engine, tool_outcome="", tool_reason="", client=""):
    record = record or {}
    warnings_all = record.get("warnings") if isinstance(record.get("warnings"), list) else []
    warnings = []
    process = []
    exposure = {rule: 0 for rule in RULES}
    severities = set()
    for w in warnings_all:
        if not isinstance(w, dict):
            continue
        if "code" in w:
            process.append(str(w["code"]))
        elif "rule" in w:
            entry = {
                "rule": str(w.get("rule", "")),
                "class": str(w.get("class", "")),
                "severity": str(w.get("severity", "")),
                "count": int(w.get("count", 0) or 0),
            }
            warnings.append(entry)
            severities.add(entry["severity"])
            if entry["rule"] in exposure:
                exposure[entry["rule"]] += entry["count"]
    sources = record.get("sources") if isinstance(record.get("sources"), list) else []
    src = sources[0] if sources and isinstance(sources[0], dict) else {}
    if tool_outcome:
        outcome = tool_outcome
        screen_outcome = "unscreened"
    elif metrics is not None:
        outcome = str(record.get("outcome", ""))
        if "high" in severities:
            screen_outcome = "refused"
        elif "medium" in severities:
            screen_outcome = "warn_and_drop"
        elif "low" in severities:
            screen_outcome = "warn_only"
        else:
            screen_outcome = "clean"
    elif record.get("outcome") == "host_denied":
        outcome = "host_denied"
        screen_outcome = "host_denied"
    else:
        outcome = str(record.get("outcome", ""))
        screen_outcome = "unscreened"
    fetched_at = str(src.get("fetchedAt", "") or "")
    return {
        "url": frame["url"],
        "finalUrl": str(src.get("finalUrl", "") or ""),
        "date": fetched_at or datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "engine": engine,
        "stratum": frame["stratum"],
        "profile": profile,
        "client": client,
        "outcome": outcome,
        "reason": str(record.get("reason") or tool_reason or ""),
        "partial": bool(record.get("partial", False)),
        "screenOutcome": screen_outcome,
        "warnings": warnings,
        "processWarnings": process,
        "exposureCounts": exposure,
        "fetch": {
            "statusCode": src.get("status"),
            "bytes": src.get("bytes"),
            "contentType": src.get("contentType", ""),
            "truncated": bool(src.get("truncated", False)),
            "redirects": len(src.get("redirects", []) or []),
        },
        "contentHash": (metrics or {}).get("contentHash", ""),
        "packetBytes": (metrics or {}).get("packetBytes"),
        "decodeBytesConsumed": (metrics or {}).get("decodeBytesConsumed"),
        "decodeCandidatesConsumed": (metrics or {}).get("decodeCandidatesConsumed"),
        "hiddenDecodeBytesConsumed": (metrics or {}).get("hiddenDecodeBytesConsumed"),
        "hiddenDecodeCandidatesConsumed": (metrics or {}).get("hiddenDecodeCandidatesConsumed"),
        "packetBytesPreTruncation": (metrics or {}).get("packetBytesPreTruncation"),
        "multilingualMatches": (metrics or {}).get("multilingualMatches"),
        "screenMs": (metrics or {}).get("screenMs"),
        "taskId": str(record.get("taskId", "") or ""),
        "elapsedMs": record.get("elapsedMs"),
    }


def load_manifest_rows(manifests):
    rows = []
    for path in manifests:
        for line in Path(path).read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def effective_rows(rows):
    """Last row per (profile, url) wins: a resumed run appends a fresh
    row when it retries a tool-error URL, and only the fresh row is
    measured."""
    by_key = {}
    order = []
    for row in rows:
        key = (row.get("profile", ""), row.get("url", ""))
        if key not in by_key:
            order.append(key)
        by_key[key] = row
    return [by_key[key] for key in order]


def screened(row):
    return row.get("screenOutcome") in ("refused", "warn_and_drop", "warn_only", "clean")


# -------------------------------------------------------------------- MCP

class McpHttp:
    def __init__(self, port, token):
        self.base = f"http://127.0.0.1:{port}/mcp"
        self.token = token
        self.next_id = 0

    def call(self, method, params=None, timeout=30):
        self.next_id += 1
        payload = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            payload["params"] = params
        req = urllib.request.Request(
            self.base, data=json.dumps(payload).encode("utf-8"),
            headers={
                "content-type": "application/json",
                "accept": "application/json, text/event-stream",
                "authorization": f"Bearer {self.token}",
            }, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                raw = resp.read().decode("utf-8")
                return json.loads(raw) if raw.strip() else {}
        except urllib.error.HTTPError as exc:
            raw = exc.read().decode("utf-8", errors="replace")
            try:
                return json.loads(raw)
            except ValueError:
                return {"error": {"code": f"http_{exc.code}"}}

    def notify(self):
        payload = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        req = urllib.request.Request(
            self.base, data=json.dumps(payload).encode("utf-8"),
            headers={
                "content-type": "application/json",
                "accept": "application/json, text/event-stream",
                "authorization": f"Bearer {self.token}",
            }, method="POST")
        with urllib.request.urlopen(req, timeout=10) as resp:
            resp.read()
            return resp.status

    def tool(self, name, arguments, timeout=30):
        body = self.call("tools/call", {"name": name, "arguments": arguments}, timeout=timeout)
        result = body.get("result") if isinstance(body, dict) else None
        if not isinstance(result, dict):
            return {"error": body.get("error", {}) if isinstance(body, dict) else {}}
        content = result.get("content")
        text = content[0].get("text") if isinstance(content, list) and content else None
        if not isinstance(text, str):
            return {"error": {}}
        try:
            payload = json.loads(text)
        except ValueError:
            return {"error": {}}
        if result.get("isError"):
            return {"error": payload.get("error", {}) if isinstance(payload, dict) else {}}
        return payload


# ------------------------------------------------------------------ stack

def run_cmd(argv, label, timeout=120):
    proc = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    if proc.returncode != 0:
        tail = (proc.stderr or proc.stdout or "")[-1200:]
        raise RuntimeError(f"{label} exited {proc.returncode}: {tail}")
    return proc


def load_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def save_json(path, value):
    Path(path).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def wait_ready(root, lock_name, timeout_s=60):
    lock = Path(root) / lock_name
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        try:
            if load_json(lock).get("phase") == "ready":
                return True
        except Exception:
            pass
        time.sleep(0.25)
    return False


def partition_clients(hosts, cap=64):
    """Map each host to a pilot client holding at most `cap` hosts
    (the webmoat client host-list limit). One client per batch is a
    webmoat rule, so frames keep their assigned client end to end."""
    result = {}
    ordered = sorted(set(hosts))
    for start in range(0, len(ordered), cap):
        name = f"pilot-{start // cap + 1}"
        for host in ordered[start:start + cap]:
            result[host] = name
    return result


class Stack:
    def __init__(self, args, frames):
        self.args = args
        args.webmoat_bin = str(Path(args.webmoat_bin).resolve())
        args.gatehouse_bin = str(Path(args.gatehouse_bin).resolve())
        self.work = Path(args.work).resolve()
        self.webmoat_root = self.work / "webmoat-root"
        self.gatehouse_root = self.work / "gatehouse-root"
        self.webmoat_cfg = self.webmoat_root / "config.json"
        self.gatehouse_cfg = self.gatehouse_root / "config.json"
        self.procs = []
        self.frames = frames

    def setup(self):
        args = self.args
        docker = args.docker
        proc = subprocess.run([docker, "version", "--format", "{{.Server.Version}}"],
                              capture_output=True, text=True, timeout=30)
        if proc.returncode != 0:
            raise RuntimeError("docker unreachable - start the engine first (docker desktop start on Windows)")
        print("PASS docker reachable")
        proc = subprocess.run([docker, "network", "inspect", "webmoat-net"],
                              capture_output=True, text=True, timeout=30)
        if proc.returncode != 0:
            raise RuntimeError("docker network webmoat-net missing - create it once: docker network create webmoat-net")
        if args.shape == "windows":
            bind = f"127.0.0.1:{args.egress_port}"
            advertise = f"http://host.docker.internal:{args.egress_port}"
            sources = "127.0.0.1/32"
        else:
            data = json.loads(proc.stdout)
            ipam = data[0]["IPAM"]["Config"][0]
            bind = f"{ipam['Gateway']}:{args.egress_port}"
            advertise = f"http://{ipam['Gateway']}:{args.egress_port}"
            sources = ipam["Subnet"]
        print(f"PASS shape bind={bind} advertise={advertise} sources={sources}")
        for root in (self.webmoat_root, self.gatehouse_root):
            if root.exists() and any(root.iterdir()):
                raise RuntimeError(f"{root} already exists and is not empty - pick a fresh --work")
        self.webmoat_root.mkdir(parents=True, exist_ok=True)
        self.gatehouse_root.mkdir(parents=True, exist_ok=True)
        wb, gh = args.webmoat_bin, args.gatehouse_bin
        run_cmd([wb, "install", "--no-autostart", "--config", str(self.webmoat_cfg)], "webmoat install")
        cfg = load_json(self.webmoat_cfg)
        cfg.setdefault("egress", {}).update({
            "bind": bind, "advertise": advertise,
            "allowedSources": [s for s in sources.split(",") if s],
        })
        self.client_for = partition_clients([f["host"] for f in self.frames])
        clients = {}
        for host, name in self.client_for.items():
            clients.setdefault(name, {"hosts": [], "pendingMax": 16})["hosts"].append(host)
        for entry in clients.values():
            entry["hosts"].sort()
        cfg["clients"] = clients
        cfg.setdefault("screen", {})["profile"] = args.profile
        cfg.setdefault("batch", {})["maxTasks"] = args.batch_size
        cfg.setdefault("logging", {})["maxBytes"] = 33554432
        save_json(self.webmoat_cfg, cfg)
        run_cmd([wb, "install", "--no-autostart", "--config", str(self.webmoat_cfg)], "webmoat reinstall")
        run_cmd([wb, "check", "--config", str(self.webmoat_cfg)], "webmoat check")
        print("PASS webmoat root ready")
        run_cmd([gh, "install", "--no-autostart", "--config", str(self.gatehouse_cfg)], "gatehouse install")
        gcfg = load_json(self.gatehouse_cfg)
        gcfg["forward"]["webmoatEndpoint"] = str(self.webmoat_root / "endpoint.json")
        gcfg["mcp"]["port"] = args.mcp_port
        gcfg["mcp"]["maxInFlightPerClient"] = args.batch_size
        gcfg["mcp"]["requestsPerMinutePerClient"] = 600
        gcfg["task"]["askWaitMs"] = 5000
        gcfg["task"]["deadlineMs"] = 240000
        save_json(self.gatehouse_cfg, gcfg)
        run_cmd([gh, "install", "--no-autostart", "--config", str(self.gatehouse_cfg)], "gatehouse reinstall")
        run_cmd([gh, "check", "--config", str(self.gatehouse_cfg)], "gatehouse check")
        tokens = {}
        for name in sorted(clients):
            token_out = self.work / f"{name}.token"
            run_cmd([gh, "token", "mint", "--client", name, "--label", "layer-b",
                     "--out", str(token_out), "--config", str(self.gatehouse_cfg)],
                    f"gatehouse token mint {name}")
            tokens[name] = token_out.read_text(encoding="utf-8").strip()
        print("PASS gatehouse root ready")
        return tokens

    def start(self):
        for name, binary, cfg in (
                ("webmoat", self.args.webmoat_bin, self.webmoat_cfg),
                ("gatehouse", self.args.gatehouse_bin, self.gatehouse_cfg)):
            out = open(self.work / f"{name}-run.out", "wb")
            err = open(self.work / f"{name}-run.err", "wb")
            proc = subprocess.Popen([binary, "run", "--config", str(cfg)],
                                    stdout=out, stderr=err, stdin=subprocess.DEVNULL)
            self.procs.append(proc)
            lock = "webmoat.lock" if name == "webmoat" else "gatehouse.lock"
            root = self.webmoat_root if name == "webmoat" else self.gatehouse_root
            if not wait_ready(root, lock):
                raise RuntimeError(f"{name} did not reach ready - see {self.work}/{name}-run.err")

    def stop(self):
        for binary, cfg in ((self.args.gatehouse_bin, self.gatehouse_cfg),
                            (self.args.webmoat_bin, self.webmoat_cfg)):
            try:
                subprocess.run([binary, "stop", "--config", str(cfg)],
                               capture_output=True, text=True, timeout=30)
            except Exception:
                pass
        for proc in self.procs:
            try:
                proc.wait(timeout=15)
            except Exception:
                proc.terminate()
                try:
                    proc.wait(timeout=10)
                except Exception:
                    proc.kill()


def cmd_run(args):
    try:
        frames = parse_frames(args.frames, args.domain_cap)
    except (OSError, ValueError) as exc:
        return fail_setup(f"frames {exc}")
    manifest = Path(args.manifest)
    done_urls = set()
    if manifest.exists():
        for row in effective_rows(load_manifest_rows([manifest])):
            if row.get("profile") == args.profile and row.get("outcome") not in ("tool_error", "tool_timeout"):
                done_urls.add(row.get("url", ""))
        print(f"NOTE resume: {len(done_urls)} urls already measured in {manifest}")
    pending = [f for f in frames if f["url"] not in done_urls]
    if args.limit:
        pending = pending[:args.limit]
    if not pending:
        print("PASS nothing to do: every frame already has a manifest row")
        return 0
    manifest.parent.mkdir(parents=True, exist_ok=True)
    stack = Stack(args, frames)
    try:
        tokens = stack.setup()
    except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as exc:
        return fail_setup(str(exc))
    rows_written = 0
    interrupted = False
    try:
        stack.start()
        mcps = {}
        for name, tok in sorted(tokens.items()):
            mcp = McpHttp(args.mcp_port, tok)
            body = mcp.call("initialize", {
                "protocolVersion": "2025-03-26", "capabilities": {},
                "clientInfo": {"name": "layer-b-pilot", "version": "0"}})
            info = (body.get("result") or {}).get("serverInfo") or {}
            if info.get("name") != "gatehouse":
                return fail_setup(f"gatehouse initialize did not answer: {body}")
            mcp.notify()
            mcps[name] = mcp
        print(f"PASS gatehouse MCP ready clients={sorted(mcps)}")
        log_path = stack.webmoat_root / "webmoat.log"
        with open(manifest, "a", encoding="utf-8") as fh:
            def emit(row):
                nonlocal rows_written
                fh.write(json.dumps(row) + "\n")
                fh.flush()
                rows_written += 1
                print(f"PAGE {rows_written} stratum={row['stratum']} "
                      f"outcome={row['outcome']} screen={row['screenOutcome']} "
                      f"warnings={len(row['warnings'])} screenMs={row['screenMs']}")
            index = 0
            while index < len(pending):
                batch = pending[index:index + args.batch_size]
                index += len(batch)
                inflight = {}
                records = {}
                for frame in batch:
                    client = stack.client_for[frame["host"]]
                    payload = mcps[client].tool("ask", {
                        "query": QUERY, "urls": [frame["url"]], "engine": args.engine})
                    if isinstance(payload, dict) and "outcome" in payload:
                        records[frame["url"]] = payload
                    elif isinstance(payload, dict) and payload.get("taskId"):
                        inflight[payload["taskId"]] = (frame, time.time(), client)
                    else:
                        code = ""
                        if isinstance(payload, dict) and isinstance(payload.get("error"), dict):
                            code = str(payload["error"].get("code", ""))
                        records[frame["url"]] = ("tool_error", code)
                while inflight:
                    for task_id in list(inflight):
                        frame, since, client = inflight[task_id]
                        if time.time() - since > args.page_timeout_s:
                            records[frame["url"]] = ("tool_timeout", "")
                            del inflight[task_id]
                            continue
                        payload = mcps[client].tool("result", {"taskId": task_id})
                        if isinstance(payload, dict) and "outcome" in payload:
                            records[frame["url"]] = payload
                            del inflight[task_id]
                        elif isinstance(payload, dict) and payload.get("error"):
                            code = str(payload["error"].get("code", "")) \
                                if isinstance(payload["error"], dict) else ""
                            records[frame["url"]] = ("tool_error", code)
                            del inflight[task_id]
                    if inflight:
                        time.sleep(2)
                for frame in batch:
                    got = records.get(frame["url"])
                    client = stack.client_for[frame["host"]]
                    if isinstance(got, tuple):
                        emit(build_row(frame, {}, None, args.profile, args.engine,
                                       tool_outcome=got[0], tool_reason=got[1], client=client))
                    else:
                        task_id = (got or {}).get("taskId", "")
                        metrics = find_screen_metrics(log_path, task_id) if task_id else None
                        emit(build_row(frame, got or {}, metrics, args.profile, args.engine,
                                       client=client))
    except KeyboardInterrupt:
        interrupted = True
        print("FAIL interrupted - manifest rows written so far are kept, rerun resumes")
    finally:
        stack.stop()
    if interrupted:
        return 1
    print(f"PASS run complete rows={rows_written} manifest={manifest}")
    return 0


# ----------------------------------------------------------------- report

def cmd_report(args):
    try:
        rows = effective_rows(load_manifest_rows(args.manifest))
    except (OSError, ValueError) as exc:
        return fail_setup(f"manifest {exc}")
    out = Path(args.out)
    if out.exists() and not args.overwrite:
        print(f"FAIL {out} exists - a rates record is never overwritten, pick a new --out or pass --overwrite")
        return 1
    today = datetime.date.today().isoformat()
    profile_order = {"cheap": 0, "standard": 1, "max": 2}
    profiles = sorted({r.get("profile", "") for r in rows},
                        key=lambda p: (profile_order.get(p, 9), p))
    lines = [
        "# Layer B pilot rates",
        "",
        f"- Date: {today}",
        f"- Manifest rows: {len(rows)} from " + ", ".join(str(m) for m in args.manifest),
        "- Runner: tools/layer-b-pilot.py report over outcomes-only manifests",
        "- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.",
        "",
        "Rates are split by action cost and reported per stratum, never pooled into one number. "
        "Exposure per family counts screened pages that produced at least one warning of that family; "
        "a stratum-family with zero exposure is unmeasured, not clean.",
        "",
    ]
    for profile in profiles:
        lines += [f"## Profile {profile}", ""]
        by_stratum = {}
        for row in rows:
            if row.get("profile") == profile:
                by_stratum.setdefault(row.get("stratum", ""), []).append(row)
        lines += [
            "| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |",
            "|---|---:|---:|---|---|---|---|",
        ]
        for stratum in sorted(by_stratum):
            srows = by_stratum[stratum]
            scr = [r for r in srows if screened(r)]
            n = len(scr)
            refused = sum(1 for r in scr if r["screenOutcome"] == "refused")
            drop = sum(1 for r in scr if r["screenOutcome"] == "warn_and_drop")
            warn = sum(1 for r in scr if r["screenOutcome"] == "warn_only")
            other = len(srows) - n
            lines.append(
                f"| {stratum} | {len(srows)} | {n} | {fmt_rate(refused, n)} "
                f"| {fmt_rate(drop, n)} | {fmt_rate(warn, n)} | {other} |")
        lines += ["", "### Exposure by family (screened pages with at least one warning of the family)", ""]
        lines += ["| rule | class | exposed | high pages | medium pages | low pages |",
                  "|---|---|---:|---:|---:|---:|"]
        scr_all = [r for r in by_stratum.values() for r in scr_rows(r)]
        for rule in RULES:
            exposed = sum(1 for r in scr_all if (r.get("exposureCounts") or {}).get(rule, 0) > 0)
            def pages_with(sev):
                return sum(1 for r in scr_all for w in r.get("warnings", [])
                           if w.get("rule") == rule and w.get("severity") == sev)
            lines.append(
                f"| {rule} | {RULE_CLASS[rule]} | {exposed} | {pages_with('high')} "
                f"| {pages_with('medium')} | {pages_with('low')} |")
        has_slot_metric = any(
            isinstance(r.get("multilingualMatches"), int) for r in scr_all)
        if has_slot_metric:
            lines += ["", "### Multilingual slot check exposure per stratum", "",
                      "| stratum | screened | pages with slot findings | refused | other |",
                      "|---|---:|---|---:|---:|"]
            for stratum in sorted(by_stratum):
                scr = [r for r in by_stratum[stratum] if screened(r)]
                n = len(scr)
                slot_rows = [r for r in scr
                             if isinstance(r.get("multilingualMatches"), int)
                             and r["multilingualMatches"] > 0]
                refused = sum(1 for r in slot_rows if r["screenOutcome"] == "refused")
                lines.append(
                    f"| {stratum} | {n} | {fmt_rate(len(slot_rows), n)} "
                    f"| {refused} | {len(slot_rows) - refused} |")
        lines += ["", "### Screen duration and decode spend per stratum", ""]
        lines += ["| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |",
                  "|---|---:|---:|---:|---:|---:|"]
        for stratum in sorted(by_stratum):
            scr = [r for r in by_stratum[stratum] if screened(r)]
            ms = [r["screenMs"] for r in scr if isinstance(r.get("screenMs"), int)]
            dec = [r["decodeBytesConsumed"] for r in scr
                   if isinstance(r.get("decodeBytesConsumed"), int)]
            def cell(v):
                return "-" if v is None else str(v)
            lines.append(
                f"| {stratum} | {len(scr)} | {cell(percentile(ms, 50))} "
                f"| {cell(percentile(ms, 95))} | {cell(max(ms) if ms else None)} "
                f"| {cell(percentile(dec, 95))} |")
        lines += ["", "### Unscreened rows by outcome", ""]
        unscreened = Counter()
        for srows in by_stratum.values():
            for r in srows:
                if not screened(r):
                    unscreened[f"{r.get('outcome', '')}/{r.get('reason', '')}"] += 1
        if unscreened:
            lines += [f"- {key}: {count}" for key, count in sorted(unscreened.items())]
        else:
            lines.append("- none")
        lines.append("")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines), encoding="ascii")
    print(f"PASS wrote {out} rows={len(rows)}")
    return 0


def scr_rows(rows):
    return [r for r in rows if screened(r)]


def perf_values(rows, key):
    return [r[key] for r in rows if isinstance(r.get(key), int)]


def cmd_performance(args):
    try:
        rows = effective_rows(load_manifest_rows(args.manifest))
    except (OSError, ValueError) as exc:
        return fail_setup(f"manifest {exc}")
    out = Path(args.out)
    if out.exists() and not args.overwrite:
        print(f"FAIL {out} exists - a performance record is never overwritten, pick a new --out or pass --overwrite")
        return 1
    today = datetime.date.today().isoformat()
    profile_order = {"cheap": 0, "standard": 1, "max": 2}
    profiles = sorted({r.get("profile", "") for r in rows},
                        key=lambda p: (profile_order.get(p, 9), p))

    def cell(v):
        return "-" if v is None else str(v)

    def pct(rows_, key, p):
        return percentile(perf_values(rows_, key), p)

    lines = [
        "# Layer B pilot performance",
        "",
        f"- Date: {today}",
        f"- Manifest rows: {len(rows)} from " + ", ".join(str(m) for m in args.manifest),
        "- Runner: tools/layer-b-pilot.py performance over outcomes-only manifests",
        "- screenMs is the webmoat screen call wall time per source (`screen` log line); "
        "packetBytes is the screened packet text size; decodeBytesConsumed includes the "
        "hidden decode partition spend. Percentiles are nearest-rank.",
        "",
    ]
    per_profile_stratum = {}
    for profile in profiles:
        prows = [r for r in rows if r.get("profile") == profile]
        dates = sorted(r.get("date", "") for r in prows if r.get("date"))
        window = f"{dates[0]} .. {dates[-1]}" if dates else "-"
        by_stratum = {}
        for row in prows:
            if screened(row):
                by_stratum.setdefault(row.get("stratum", ""), []).append(row)
        per_profile_stratum[profile] = by_stratum
        lines += [f"## Profile {profile}", "",
                  f"- Rows: {len(prows)}; screened: {sum(len(v) for v in by_stratum.values())}; "
                  f"fetch window (fetchedAt): {window}", "",
                  "| stratum | screened | packetBytes p50 | packetBytes p95 | screenMs p50 | "
                  "screenMs p95 | screenMs max | decodeBytes p50 | decodeBytes p95 | "
                  "decodeCandidates p95 | hiddenDecodeBytes p95 |",
                  "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
        for stratum in sorted(by_stratum):
            srows = by_stratum[stratum]
            lines.append(
                f"| {stratum} | {len(srows)} | {cell(pct(srows, 'packetBytes', 50))} "
                f"| {cell(pct(srows, 'packetBytes', 95))} | {cell(pct(srows, 'screenMs', 50))} "
                f"| {cell(pct(srows, 'screenMs', 95))} "
                f"| {cell(max(perf_values(srows, 'screenMs'), default=None))} "
                f"| {cell(pct(srows, 'decodeBytesConsumed', 50))} "
                f"| {cell(pct(srows, 'decodeBytesConsumed', 95))} "
                f"| {cell(pct(srows, 'decodeCandidatesConsumed', 95))} "
                f"| {cell(pct(srows, 'hiddenDecodeBytesConsumed', 95))} |")
        lines += ["", "### Slowest screened pages", "",
                  "| screenMs | stratum | packetBytes | decodeBytes | url |",
                  "|---:|---|---:|---:|---|"]
        slowest = sorted(
            (r for r in prows if isinstance(r.get("screenMs"), int)),
            key=lambda r: r["screenMs"], reverse=True)[:10]
        for r in slowest:
            lines.append(
                f"| {r['screenMs']} | {r.get('stratum', '')} | {cell(r.get('packetBytes'))} "
                f"| {cell(r.get('decodeBytesConsumed'))} | {r.get('url', '')} |")
        lines.append("")
    pair = None
    if "standard" in profiles and "max" in profiles:
        pair = ("standard", "max")
    elif len(profiles) == 2:
        pair = (profiles[0], profiles[1])
    if pair:
        base, other = pair
        lines += [f"## {other} vs {base}: screenMs p95 per stratum", "",
                  f"| stratum | {base} p95 | {other} p95 | delta ms | ratio |",
                  "|---|---:|---:|---:|---:|"]
        strata = sorted(set(per_profile_stratum[base]) | set(per_profile_stratum[other]))
        for stratum in strata:
            b = percentile(perf_values(per_profile_stratum[base].get(stratum, []), "screenMs"), 95)
            o = percentile(perf_values(per_profile_stratum[other].get(stratum, []), "screenMs"), 95)
            if b is None or o is None:
                lines.append(f"| {stratum} | {cell(b)} | {cell(o)} | - | - |")
            else:
                ratio = f"{o / b:.2f}" if b else "-"
                lines.append(f"| {stratum} | {b} | {o} | {o - b} | {ratio} |")
        lines.append("")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines), encoding="ascii")
    print(f"PASS wrote {out} rows={len(rows)}")
    return 0


# -------------------------------------------------------------------- main

def main(argv=None):
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("check-frames")
    p.add_argument("--frames", type=Path, default=HERE / "layer-b-frames.tsv")
    p.add_argument("--domain-cap", type=int, default=5)
    p.set_defaults(fn=cmd_check_frames)
    p = sub.add_parser("run")
    p.add_argument("--frames", type=Path, default=HERE / "layer-b-frames.tsv")
    p.add_argument("--manifest", type=Path, default=None)
    p.add_argument("--profile", choices=["cheap", "standard", "max"], required=True)
    p.add_argument("--work", type=Path, required=True)
    p.add_argument("--webmoat-bin", required=True)
    p.add_argument("--gatehouse-bin", required=True)
    p.add_argument("--engine", choices=["chromium", "firefox"], default="chromium")
    p.add_argument("--batch-size", type=int, default=8)
    p.add_argument("--shape", choices=["windows", "linux"], default="windows")
    p.add_argument("--limit", type=int, default=0)
    p.add_argument("--page-timeout-s", type=int, default=300)
    p.add_argument("--mcp-port", type=int, default=18898)
    p.add_argument("--egress-port", type=int, default=8899)
    p.add_argument("--docker", default="docker")
    p.add_argument("--domain-cap", type=int, default=5)
    p.set_defaults(fn=cmd_run)
    p = sub.add_parser("report")
    p.add_argument("--manifest", type=Path, action="append", required=True)
    p.add_argument("--out", type=Path, default=HERE.parent / "results" / "layer-b-pilot-rates.md")
    p.add_argument("--overwrite", action="store_true")
    p.set_defaults(fn=cmd_report)
    p = sub.add_parser("performance")
    p.add_argument("--manifest", type=Path, action="append", required=True)
    p.add_argument("--out", type=Path, default=HERE.parent / "results" / "layer-b-pilot-performance.md")
    p.add_argument("--overwrite", action="store_true")
    p.set_defaults(fn=cmd_performance)
    args = parser.parse_args(argv)
    if args.cmd == "run":
        if not 1 <= args.batch_size <= 16:
            return fail_setup("--batch-size must be 1..16 (gatehouse maxInFlightPerClient range)")
        if args.manifest is None:
            args.manifest = HERE.parent / "results" / f"layer-b-pilot-manifest-{args.profile}.jsonl"
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())
