# 02-webmoat.md - webmoat specification

## 1. Place in the stack

webmoat is the Rust binary between gatehouse and the Firecrawl container. It owns model keys, the per-process control token, prompt injection defense, model calls, the spool, ad and malware blocker, the egress listener and the quotation-led record. In standalone mode it runs the container commands itself; in bridged mode it demands the container from the bridge, informs the bridge on traffic and state, and has no expiry of its own. It never reads a client token and never calls the bridge from gatehouse.

## 2. Root, lock and files

A root folder holds `config.json` (strict, installer-created once, operator-edited), `webmoat.lock` (readiness source: pid, canonical executable, started time, phase), `endpoint.json` (control endpoint pid, port and per-process token), `webmoat.log` with one rotated copy, `spool/in` and `spool/out`, `keys/` mode 0600 for model key files, `blocklist.json` and `blocklists/`, `bridge/webmoat.json`, `bridge/webmoat-container.json`, `logs/` for `ensure` child output and optional `webmoat-managed.json`. There is no state file; queue, batch state, screen counters and completed records live in memory and a restart loses them. Task metadata belongs to gatehouse. Full write inventory is in spec 09.

Lock ready requires pid, canonical executable, `started` within 30 s and phase `ready`. Commands: `install`, `remove`, `ensure`, `run`, `status`, `stop`, `reload`, `check`, `cancel`, `blocklist`, `version`. `run` exit codes: 0 clean stop, 2 config or usage, 3 startup failure, 4 lock held. `status` is plain text in fixed order and always exits 0; it is a report, never a readiness gate. Lock and endpoint writes are atomic; dead-pid or other-image locks are replaced once under the `.guard` sibling lock.

## 3. Config

Strict JSON with unknown fields rejected, `v` is 1. Representative fields and ranges:

| Field | Rule or template |
|---|---|
| `task.maxQueryChars`, `task.maxUrls` | 1-10000 template 2000; 1-10 template 5 |
| `task.minDeadlineMs`/`maxDeadlineMs`/`defaultDeadlineMs` | 1-86400000, min at most max; defaults 5000, 300000, 60000 |
| `task.minBodyBytes`/`defaultBodyBytes`/`maxBodyBytes` | max at most 16 MiB; defaults 1 MiB, 4 MiB, 8 MiB |
| `queue.maxPending` | 1-256, default 64 |
| `clients` | key `^[a-z0-9][a-z0-9_-]{0,63}$`; 1-64 host entries; `pendingMax` 1-64 default 16 |
| `batch.maxTasks`, `batch.maxMs` | 1-32 default 8; 60000-600000 default 600000 and at most container lifetime minus 60000 |
| `spool.path`, `spool.perFileBytes` | parent of `in/` and `out/`; 1-64 MiB and at least `maxBodyBytes` plus 4096 |
| `egress.bind`, `egress.advertise`, `egress.allowedSources`, `maxTunnels`, `connectTimeoutMs`, `idleTimeoutMs` | bind `host:port`; advertise `http://` host no path; 1-8 source CIDRs; templates 64, 10000, 60000 |
| `model.endpoint`, `model.key`, `model.maxInputChars`, `model.maxOutputTokens` | absolute https URL; secret reference (env or file); 4096-65536 default 24000; output cap min with `budget.answerTokens` |
| `container.definition` | path to owned `bridge/webmoat-container.json` |
| `container.memoryMiB` | required, no code default, 512-16384; installer template 4096 |
| `screen.profile` | prompt injection defense profile: `cheap`, `standard` or `max`, default `standard` |
| `logging.maxBytes` | 1-32 MiB |

Secret references are config-side only; webmoat never rewrites `config.json` and never self-edits model selection. `POST /v1/reload` and `webmoat reload` validate and apply host lists, pending caps, batch and task caps at the next batch boundary; a running batch keeps its list and limits. The definition cross-check requires `batch.maxMs + 60000 <= maxLifetimeMs`, the resolved spool mount pair read-only in and writable out, egress advertise host and port, and `container.memoryMiB` carried as `--memory` at start.

## 4. Local surfaces and CLI

| Route | Method | Auth | Purpose |
|---|---|---|---|
| `/v1/status` | GET | control token | JSON status snapshot |
| `/v1/stop` | POST | control token | graceful stop |
| `/v1/reload` | POST | control token | validate and apply config |
| `/v1/tasks` | POST | loopback only | submit a task |
| `/v1/tasks/{id}` | GET | loopback only | read state or record |
| `/v1/tasks/{id}/cancel` | POST | loopback only | cancel a queue or running task |

Control endpoints share `webstack-control` transport: one request per connection, `Connection: close`, 5 s deadline with 408 `timeout`, declared caps 32 KiB task submit, 4 KiB other webmoat routes, 16 KiB gatehouse; over-cap answers 413 `oversize` with the error envelope; no head byte cap.

The stop sequence: stop accepting, finish or cancel the in-flight batch, request container release, delete spool files, remove endpoint, phase `draining`, remove lock, exit 0. `check` validates config, secret references, definition cross-checks and spool directories. `install` writes the startup entry (ensure-only) and environment variable when unset; `ensure` starts a detached `run` when not running. `cancel` calls the task cancel route. `webmoat status`, `check`, `install` and `remove` behavior follows the shared lock and managed-marker rules in spec 09.

## 5. Task intake and schema (built)

`POST /v1/tasks` accepts a JSON body with `v: 1`, `taskId` matching `^[A-Za-z0-9_-]{8,64}$`, `client` (configured id, unknown is 403 `unknown_client`), `query` (1 to `task.maxQueryChars`, no NUL), `urls` (1 to `maxUrls`, http or https, no userinfo, max 2048 chars, no fragment), `engine` (`chromium` or `firefox`, default chromium), `budget.bodyBytes` (`task.minBodyBytes` to `task.maxBodyBytes`), `budget.answerTokens` (128-1024 default 512), `deadlineMs` (min to max, default), `schema` (`record-v1` required, anything else `invalid`), and `createdAt` ISO UTC. Unknown fields fail. Admission failures are refused with code and details; webmoat never creates a record for a refused task.

This schema is fetch-only and is the rejected v0.7.0 scope. The target schema adds capability selection and Firecrawl or browser-control fields, artifact requests, session references and uploads after the owner-approved architecture plan; field names and bounds must be specified, validated and tested before implementation.

## 6. Queue, batches and container lifecycle

Tasks queue per client. One batch runs at a time; the scheduler serves lanes round-robin and takes up to `batch.maxTasks` consecutive tasks from one lane, never mixing clients because the container's host list is the batch client's list. A batch takes only tasks whose `deadlineAt` is at or before the batch deadline. Task states are `queued`, `running` and `done`; every terminal outcome is a done record. Completed records stay in memory 300000 ms, at most 512, then expire. An unknown or expired id answers 404.

Cancel on a queued task removes it and completes `cancelled`; a running task is marked and its result is discarded with reason `cancelled_running`. Batch states include `forming`, container start/pending, running, finishing and done; container start failure is a named failure, and a task fails only when every page fails. In standalone mode webmoat starts the container against the pinned digest with `webmoat-net`, spool mounts, egress proxy environment, memory limit, `--dns 127.0.0.1`, read-only root and capability drop. In bridged mode the bridge owns start, probe, expiry and release; webmoat demands `webmoat-container` at batch start and releases it at batch end.

## 7. Spool (built) and target artifacts

The host spool has `in/` read-only to the container and `out/` writable. Webmoat writes `in/batch.json` (at most 1 KiB), `in/<task-id>.json` (at most 32 KiB) and the empty `in/end` marker atomically or directly at batch end; the container writes `out/<task-id>.json.part` then renames it to `out/<task-id>.json`; webmoat reads, validates and deletes every file in both folders after each batch and before retry. Request and result caps are enforced as UTF-8 bytes; result files up to 16 MiB; a malformed or oversized result becomes `failed` with reason `spool` or `oversize`.
One sweep cleans both folders at run start. The spool protocol currently carries one JSON file per task and budgets JSON text only.

Target: the spool and host stores must carry bounded binary artifacts and session data (screenshots, PDFs, downloads, traces, HAR, video) with declared manifest paths, per-file and per-task caps, TTL, cleanup and host-side validation. No manifest or hash from inside the container is trusted; webmoat produces and verifies the manifest outside the container. Exact layout and caps require owner-approved spec before code.

## 8. Egress listener; ad and malware blocker

The egress listener is part of the webmoat process and is the container's only configured route out. It allows a per-client host list and refuses the rest, logging both outcomes. Client id is authenticated by the batch proxy credentials; gatehouse passes the client id unchanged. Names travel unresolved from the container; the listener resolves once and connects only to vetted addresses; private, loopback, link-local, CGNAT and interface addresses are denied; ports are restricted to 80 and 443 in the built version. No TLS interception: HTTPS is tunneled after hostname check. No published container ports and no host firewall writes.

Ad and malware blocker CLI: `webmoat blocklist providers|list|enable|update|disable|check` (see spec 09 files `blocklist.json`, `blocklists/<name>.txt`). Premade providers fit the shipped matcher; custom HTTPS feeds are operator-added; `fetch_feed` accepts HTTPS only, refuses redirects, rejects non-2xx, has a 30 second timeout, 16 MiB cap and no auth; the running process never fetches on a timer; failed refresh preserves prior text; fresh failed enable saves nothing. Research evidence is in `docs/blocklist-research/`.

## 9. Prompt defense call and outcome mapping

Every ok page passes the deterministic prompt injection defense of spec 06 in the `webmoat-screen` crate before any model input. The screen validates task id, result status, page count, caps, final and redirect hosts against the client list, and content type; accepted type is any `text/*`, `application/xhtml+xml`, `application/json` or `+json`. A final URL off the list is `host_denied`; unsupported type is `failed` reason `unsupported_type`; malformed result is `failed` reason `spool`; an internal screen error is `failed` reason `screen`. Unscreened text never passes onward.

Outcome mapping: high severity refuses the screened object (task failed with the matching refusal reason); medium warns and drops quotations overlapping internal spans; low warns. Warnings carry rule, class, severity, count and source indexes, never matched text; at most 32 warnings. Severities stay v1 in every screen tier. Settings come from `screen.profile`; the screen never calls a model, never fetches and never writes the screened JSON object.

## 10. Model call and record

The screened JSON object carries page text, links, hidden findings, warnings, source details and caps; it stays internal. The model call uses the single operator-configured `model.endpoint`/`model.name`/`model.key`, sending only screened visible text bounded by `model.maxInputChars` and capping output by the smaller of `model.maxOutputTokens` and `budget.answerTokens`. A missing key yields `failed` with reason `no_model_key`. There is no automatic model selection, fallback state or config self-editing; model coordination belongs to the bridge/operator if built, never webmoat.

`record-v1` is a short quotation-led record with fields `v`, `taskId`, `client`, `outcome`, `reason`, `answer`, `quotes` (text, url, source), `sources` (url, finalUrl, redirects, status, contentType, charset, bytes, fetchedAt, engine, truncated), `warnings`, `partial` and `createdAt`/`elapsedMs`. Quotations are verified against screened source text by code; record cap is 32 KiB; warnings never include matched text. Agent-facing delivery is gatehouse's job.

## 11. Status, logging and failure modes

Plain `status` prints fixed-order rows covering binary/version, root, config, lock, endpoint, listener, spool, queue, container, bridge, model, runtime, root cleanliness, log tail and result, always exits 0. `status --json` returns the snapshot. Logs rotate at `logging.maxBytes` to one `.1` copy and carry no page bodies, full hashes, tokens or secret values. Failures name their stage: config, lock, bind, spool, container start/readiness, container result, screen, model or bridge.

## 12. Bridge endpoint messages and target additions

In bridged mode webmoat runs as a supervised child with `--bridge-endpoint`; it informs the bridge on traffic and state, demands container start per batch, releases at batch end and asks permission for batches. Gatehouse `idleAfterMs` 900000 governs whole-group idle stop; webmoat has no expiry. The bridge reads no webmoat control token. The relay web route remains an agent MCP client, not an ingress.

Target additions must be specified and owner-approved before implementation: capability-aware task schema and validation; Firecrawl capability routing and browser-control task steps; artifact and session spool file formats, with caps and cleanup rules; prompt defense rules for markdown, documents, images and binary artifacts; egress policy for legitimate local targets or extra ports if required; model-call context changes for richer formats. Until approved, the built fetch-only JSON format above remains what the code does.
