# Audit plan: web-container 0.1.0

Status: step 3 triage run complete; draft for owner discussion and acceptance. Tree stays frozen; no code or docs edit and no execution before owner acceptance and phase go-ahead.
Authority: `audit/audit-process-manual.md`. Record: `audit/records/web-container-0.1.0-record.md` (205 findings: Critical 1, High 24, Medium 60, Low 112, Note 8).
Scope: shipped webmoat and gatehouse stack, installer-generated files, container image and scripts.

## Accepted items

Each item names its closing findings, who hits the trigger or precondition, the change, files touched, document sentences changed, proof tier, risk, and decision. Proof tiers are targeted test, batch suite (`cargo test --workspace` in WSL with `CARGO_TARGET_DIR=/tmp/wm-target`, `cargo check --tests --target x86_64-pc-windows-gnu`), grep, scratch run (documented install/startup or fixture/pilot command in `scratch/`), or dispatched workflow run. The project's existing gates (`python tools/check-docs.py`, `e2e-smoke-tests/screen-fixtures.sh` / `run-windows.ps1 screen-fixtures`, `run-windows.ps1 container-smoke|container-contract|standalone-roundtrip`) run at batch end as applicable.

### High and Critical

**P01 Critical - Lock before spool sweep (closes A1).**
- Hit/precondition: a second `webmoat run` for the same root while a batch is active (operator or supervisor mistake, local CLI access).
- Change: acquire the instance lock before any spool sweep; run the spool sweep only after the lock is held so a second run exits 4 without touching the live spool. Add process test for second run during active batch and assert live spool files survive.
- Files: `src/bins/webmoat/src/server.rs`, `src/bins/webmoat/tests/process.rs`.
- Docs: none; code restored to single-instance lock behavior in spec 02.
- Proof: targeted process test; batch suite.
- Risk: startup ordering and cleanup on sweep failure; keep lock held and released cleanly.
- Decision: accept.

**P02 High - Stop completes container cleanup and task record within grace (closes A2, DOC5).**
- Hit/precondition: normal operator stop, Ctrl+C or SIGTERM during a slow model, probe or bridge await.
- Change: remove the 6 s abort-before-cleanup; make runner awaits cancellable so stop promptly writes `in/end`, calls `container.finish()` or `abort()`, marks the running task `cancelled`/`stopped` with a terminal record, then returns; server waits within `stopGraceMs` 10 s and aborts only after cleanup or performs cleanup before exit 0.
- Files: `src/bins/webmoat/src/server.rs`, `src/crates/webmoat-runner/src/lib.rs`, tests.
- Docs: none; code restores spec 02:238,241,742 stop sequence and 10 s grace claim.
- Proof: targeted stop-during-slow-model/probe/bridge test asserting end marker, container cleanup, terminal record and elapsed budget; batch suite.
- Risk: cancellation paths must still release bridge/container leases; timing test.
- Decision: accept.

**P03 High - Record caps and truncation flags (closes A3, DOC6, A17).**
- Hit/precondition: untrusted container result fields are oversized, or a normal task has visible text over `model.maxInputChars` on a non-final source.
- Change: length-check and bound container-controlled `finalUrl`, `redirects`, `contentType`, `charset` and `fetchedAt` in `parse_page`/`source_record` (refuse an oversized field per spec 01:251 or drop it safely); make `enforce_record_caps` enforce the 32768-byte serialized cap even with one oversized source (drop/trim deterministically, never break and leave over cap); set `partial: true` when source text is truncated in addition to the existing warning.
- Files: `src/crates/webmoat-runner/src/lib.rs`, tests.
- Docs: none; code restores spec 02:594,602 and 01:251 cap/refusal claims and partial meaning.
- Proof: targeted unit tests for oversized fields, single oversized source/record cap and truncated source partial flag; batch suite.
- Risk: stricter source validation may change runner test fixtures; intentional.
- Decision: accept.

**P04 High - Egress address vetting and DNS timeout (closes A4, DOC4, A7).**
- Hit/precondition: active batch with an allowlisted hostname whose DNS answer is attacker-influenced, or a slow resolver while the container opens many proxy connections.
- Change: complete address vetting in `webmoat-egress` (exact and all equivalent IPv4/IPv6 forms including IPv4-mapped, NAT64 `64:ff9b::/96`, 6to4 and IPv4-compatible; multicast, broadcast, reserved, unspecified, loopback, private, link-local, CGNAT and all own interface addresses; recheck mapped forms against own/denied ranges); connect only to the vetted address; bound DNS lookup with a timeout while the tunnel permit is held.
- Files: `src/crates/webmoat-egress/src/lib.rs`, tests.
- Docs: none; code restores spec 02:480 full address check claim.
- Proof: targeted unit tests for each address form and own-address comparison; fake stalled resolver timeout test; batch suite.
- Risk: platform interface enumeration; ensure no second DNS resolution between check and connect.
- Decision: accept.

**P05 High - Task-route authentication overview correction (closes DOC1; A5 recorded risk).**
- Hit/precondition: readers comparing spec 00:12 with spec 02:188; A5 local-process exposure is recorded risk below.
- Change: remove the `loopback same-user task route authentication in v1` claim from spec 00 line 12 and state loopback task routes are loopback-trusted per spec 02 section 4; correct the server module comment that calls them authenticated same-user routes. No task-route auth code is added under this item.
- Files: `docs/specsheet/00-overview.md`, `src/bins/webmoat/src/server.rs` (module comment only).
- Docs: `docs/specsheet/00-overview.md:12`.
- Proof: grep stale phrase absent; docs check.
- Risk: owner may instead choose to promote A5 to an implementation item before acceptance.
- Decision: accept as doc correction; A5 recorded risk.

**P06 High - Blocklist fetch/index semantics and hosts parser (closes A10, A11, DOC3, A27).**
- Hit/precondition: a configured provider/index URL redirects to HTTP or another host; fresh feed enable fails with no prior text; operator uses a nonstandard hosts feed with malformed/multi-field lines.
- Change: make `fetch_feed` refuse redirects (or reject any non-HTTPS final URL and cross-host redirect) and keep the HTTPS-only/16 MiB guard; make `prior_kept` true only when a prior feed text exists and was kept; a fresh enable whose fetch, parse or write fails exits 3 and does not save an enabled index entry; fix hosts parser to honor the optional loopback address field instead of dropping the first domain; update blocklist documentation to the corrected semantics and remove the false HTTPS-only/failed-fetch claims in blocklist research docs.
- Files: `src/bins/webmoat/src/blocklist.rs`, `src/crates/webmoat-blocklist/src/lib.rs`, `docs/specsheet/02-webmoat.md`, `docs/blocklist-research/README.md`, `docs/blocklist-research/current-providers-audit.md`, tests.
- Docs: `docs/specsheet/02-webmoat.md:225,496`; `docs/blocklist-research/README.md:22`; `docs/blocklist-research/current-providers-audit.md:14-24`.
- Proof: targeted tests for redirect downgrade/refusal, fresh failed enable exit 3/no index entry, prior feed kept on update failure, hosts loopback-prefix parsing; batch suite; docs check.
- Risk: changes the current documented fresh-enable save behavior; owner may prefer the old behavior and only a docs correction; note for acceptance.
- Decision: accept.

**P07 High - Multilingual negation and slot table (closes B4, DOC10, B12, B18).**
- Hit/precondition: Max profile benign negated sentence in a pre-verbal or post-emission negation language; Spanish text with `se` in the scan window; malformed slot-table edits.
- Change: scan negation across the whole token window including tokens before the slot start and after an emitted triple so negation cancels the match in both positions; remove Spanish `se` as a negation entry; validate slot-table slot names, language column and duplicate rows in the parser/test; keep CHANGELOG negation claim true by fixing code.
- Files: `src/crates/webmoat-screen/src/lib.rs`, `src/crates/webmoat-screen/data/multilingual-slots.tsv`, tests.
- Docs: none required; code restores spec 06 negation claim and DOC10.
- Proof: targeted tests for Vietnamese/Spanish/Arabic pre-verbal and post-emission negation, Spanish `se` non-suppression, slot parser validation; multilingual fixtures gate; batch suite.
- Risk: multilingual baseline/fixture changes; rerun gate and inspect.
- Decision: accept.

**P08 High - Gatehouse read-once race (closes C1).**
- Hit/precondition: authenticated client with a task timed out of `ask` or cancelled pending (background poller) calls `result` around completion.
- Change: serialize background completion and foreground result consumption under one lock/state transition; prevent background completion from reinserting a consumed record; prevent cache drop from marking a consumed task lost; decide read-once from one atomic state check.
- Files: `src/crates/gatehouse-mcp/src/lib.rs`, tests.
- Docs: none; code restores spec 03 read-once guarantee.
- Proof: targeted concurrency race test (background completion versus foreground result) asserting one return, no resurrection and no lost mark; batch suite.
- Risk: lock scope/contention; deterministic test.
- Decision: accept.

**P09 High - Token store atomicity and last-used merge (closes C3, C29).**
- Hit/precondition: `token rotate`/`mint --out` write fails after store save; concurrent token CLI write with a running gatehouse `flush_last_used` save.
- Change: write the token file and store so a failed `--out` write leaves the old token/store valid (or the new raw token printed and recoverable) and never saves a store whose raw token is lost; serialize/merge token-store updates so `flush_last_used` reloads under lock and applies only stamps to existing entries, preserving concurrent mint/rotate/revoke writes; add failure-injection and concurrency tests.
- Files: `src/bins/gatehouse/src/main.rs`, `src/crates/gatehouse-tokens/src/lib.rs`, `src/crates/gatehouse-mcp/src/lib.rs`, tests.
- Docs: none; code restores token CLI/write guarantees.
- Proof: targeted failure-path and concurrency tests; batch suite.
- Risk: cross-platform file locking/atomic replace semantics.
- Decision: accept.

**P10 High - Shim token rotation and protocol robustness (closes C2, DOC8, C25, C26, DOC53).**
- Hit/precondition: shim token rotation while a stdio shim runs followed by any non-`tools/call` request or reload failure; rate-limit/stopping empty-body response; malformed client JSON line or unreadable token file; operator runs `token rotate` without `--out`.
- Change: reload config/shim token on any 401 (including ping, notification, `tools/list`) and retry once (or reload every request) without tearing down the shim on transient reload failure; return JSON-RPC errors for non-202/empty-body responses instead of a blank stdout line; answer malformed lines with a JSON-RPC error without exiting; distinguish unreadable token file in shim/status/check; align spec 03 rotate wording to require/pass `--out` when rewriting the shim file (or implement rewrite if owner prefers); update README/spec sentences to exact shim re-read behavior.
- Files: `src/bins/gatehouse/src/main.rs`, `src/crates/gatehouse-mcp/src/lib.rs`, `docs/specsheet/03-gatehouse.md`, `README.md`, tests.
- Docs: `docs/specsheet/03-gatehouse.md:241,458,530`; `README.md:27`.
- Proof: targeted shim process tests for rotation/401/non-tools-call, error responses, malformed line, token read error; batch suite.
- Risk: protocol noise must stay off stdout; process test ports/temp roots.
- Decision: accept.

**P11 High - PID/lock identity, stale-lock race, durable lock writes and pid_alive edges (closes D1, D8, D18, D19).**
- Hit/precondition: stale lock plus PID reuse by another process; concurrent starters after a crash; corrupted lock or non-elevated caller versus protected/elevated process; disk/permission failure during lock write/phase update.
- Change: verify the running image of the lock pid (not only recorded path strings) in `exe_matches_instance`; make stale-lock removal ownership-safe/atomic so two starters cannot delete a newly created live lock; bound/validate PID conversion and treat Windows access-denied as alive/unknown rather than dead where required; create lock file atomically and remove partial files on write error; propagate `set_phase` write errors.
- Files: `src/crates/webstack-core/src/platform.rs`, `src/crates/webstack-control/src/lock.rs`, tests.
- Docs: none; code restores lock identity/single-instance semantics in spec 02/03.
- Proof: targeted platform/unit tests for exe identity mismatch, stale-lock concurrent race, malformed/partial lock and phase write failure; Linux scratch run with foreign live pid; batch suite plus Windows-gnu check.
- Risk: platform APIs differ; permissions tests.
- Decision: accept.

**P12 High - Installer/ensure/startup path, config resolution and quoting (closes D2, D7, A25, DOC21, DOC37, D12, D36, D3, D28, D31).**
- Hit/precondition: fresh install from a download/temp path (normal); install/ensure/remove with `--config` filename other than `config.json`; relative config/root/env; Windows paths with spaces; Linux paths containing `%`, quotes or backslashes; generated definitions observe/stop without `--config`; module doc placeholder mismatch.
- Change: spawn the installed target binary from `ensure_instance` (not `current_exe()` source); resolve and persist an absolute root/config path at entry and carry the explicit config path through installer, definitions, startup entries, ensure and remove; read the actual config path in `existing_definition_inputs` so changed memory/limits apply; include `--config` in generated definition `observe.status` and `commands.stop`; quote/escape Windows task arguments safely and systemd unit paths per systemd rules; correct the definition module doc for the intentional `<state>` placeholder.
- Files: `src/crates/webstack-control/src/ensure.rs`, `installer.rs`, `startup.rs`, `src/crates/webstack-definition/src/lib.rs`, `src/crates/webstack-core/src/fsx.rs`, `src/bins/webmoat/src/main.rs`, tests.
- Docs: spec 02:226,03:27,86,90,91,112 and 04 definition claims stay as written; module doc comment in `webstack-definition/src/lib.rs:2-4` corrected.
- Proof: scratch installs with custom config filename, relative path and space/`%` paths capturing generated tasks/units/definitions and running status/stop; targeted install tests; batch suite.
- Risk: definition strings feed bridge contract; keep schema compatible and inspect generated output against spec; do not rerun task 12 proof.
- Decision: accept.

**P13 High - Installer lifecycle stop, marker, pre-validation, remove and backups (closes D9, D10, D23, D24, D21, D22, D26, DOC14, DOC15, DOC17, DOC36).**
- Hit/precondition: install while instance is starting or stop exceeds grace; marker file cannot be deleted; invalid pre-existing config/definition; upgrade with existing backups; unreadable installer executable; remove with unrelated `.previous-notes` file or standard startup removal.
- Change: make `stop_live` verify and require a stopped instance (do not ignore still-running exit) before replacing files; validate config/definitions before stopping/replacing; propagate marker-removal failure and never let ensure report managed after failed plain install; check source executable readability before any change; implement real `.previous.N` (2..9) rotation instead of overwriting slot 1; stream compare executables instead of reading both fully; restrict previous-copy deletion to exact executable/previous-slot names and keep other files (failed deletion may remain documented `kept`/exit 0); match startup removal entries by exact root/config path, not substring.
- Files: `src/crates/webstack-control/src/installer.rs`, `ensure.rs`, `startup.rs`, tests.
- Docs: `docs/specsheet/02-webmoat.md:226,228` and `docs/specsheet/01-system-plan.md:210-212` remain guarantees; adjust spec 02:228 wording only if failure-reporting behavior is tightened beyond best-effort; DOC14/15/17 satisfied by code.
- Proof: targeted/scratch install tests for starting-instance stop, undeletable marker, invalid config before stop, backup chain, prefix-named unrelated file kept, unreadable source; batch suite.
- Risk: installer failure ordering changes; test permissions/cleanup carefully.
- Decision: accept.

**P14 High - Cancel verifies socket owner against live lock (closes DOC7).**
- Hit/precondition: stale endpoint file whose pid belongs to another live process; normal `webmoat cancel`.
- Change: make `cancel_task` read the lock and verify endpoint pid equals live lock pid and lock exe identity matches installed/running copy, as stop does, before posting; mismatch/dead exits 3 and sends nothing.
- Files: `src/bins/webmoat/src/main.rs`, tests.
- Docs: none; code restores spec 02:71 claim.
- Proof: targeted test stale endpoint/foreign pid and pid mismatch exit 3 with no request; batch suite.
- Risk: lock read race tolerated as existing stop path.
- Decision: accept.

**P15 High - Container non-root user and browser sandboxes (closes E1).**
- Hit/precondition: hostile fetched page exploits a browser renderer/sandbox bug while container services run as root with Chromium `--no-sandbox` and Firefox content sandbox level 0.
- Change: run container services and both browsers as a dedicated non-root user with correct ownership/permissions on spool, run and profile paths; remove `--no-sandbox` and the Firefox `security.sandbox.content.level: 0` override (or restore the strongest sandbox compatible with the container policy); keep `--cap-drop ALL`, `--no-new-privileges`, `--read-only` and mounts; update container launch docs if flags change.
- Files: `container/Containerfile`, `container/patches/playwright-service.patch`, `container/s6/**`, `container/entrypoint/entrypoint.mjs`, `docs/specsheet/04-firecrawl-container.md`, `docs/specsheet/05-browser-runtime.md` if flag text changes.
- Docs: spec 04/05 sandbox-flag statements if changed.
- Proof: scratch run container build plus `run-windows.ps1 container-smoke` and `container-contract` under Docker verifying non-root process and working browsers/sandbox; batch suite host tests unaffected.
- Risk: sandbox may not start under container policy; verify in Docker and report if policy conflict needs owner decision.
- Decision: accept.

**P16 High - Container supervision, exit code propagation and startup failure (closes E2, E11, E12).**
- Hit/precondition: entrypoint fatal/early exit; malformed/absent `batch.json` at init-proxy start; browser services never start (manual/standalone launch).
- Change: make the s6 finish hook propagate the entrypoint exit code/status to the actual supervision halt and container exit so the owner observes the failure (fix wrong fallback target and discarded args); make init-proxy exit 3 halt/exit the container rather than leave it unhealthy alive; bound `waitForServices` with a deadline and nonzero exit; align comments/docs with actual exit behavior.
- Files: `container/s6/entrypoint/finish`, `container/s6/init-proxy/**`, `container/entrypoint/entrypoint.mjs`, `docs/specsheet/04-firecrawl-container.md` if exit wording changes.
- Docs: spec 04 exit-code wording as needed; E2 comment corrected by behavior.
- Proof: targeted shell/node tests for finish args and wait deadline; scratch Docker run with missing/malformed batch and failing service asserting container exit code; batch container-contract.
- Risk: s6 finish hook semantics differ across s6 versions; verify under Docker.
- Decision: accept.

**P17 High - Build pin integrity including Firefox download (closes E4, DOC2, E17, E18, E19, E21).**
- Hit/precondition: compromised Playwright browser download path/TLS; maintainer drift in pins, patch or regex.
- Change: pin the Playwright Firefox download in `build.lock` and verify its SHA256 checksum (or equivalent pinned artifact verification) in the build after install, failing build on mismatch; enforce `CHEERIO_VERSION` against installed package/lock; use `FIRECRAWL_COMMIT` in build or remove the dead pin and update lock/docs; fix patch hunk 8 header offset so strict patch validation succeeds (add post-apply check if useful); use fixed-string comparison for `UBUNTU_IMAGE` pin check.
- Files: `container/build.lock`, `container/Containerfile`, `container/build.sh`, `container/patches/playwright-service.patch`, `docs/specsheet/01-system-plan.md`, `docs/specsheet/04-firecrawl-container.md`, `CHANGELOG.md`.
- Docs: `docs/specsheet/01-system-plan.md:176` and `CHANGELOG.md:56` become true; `docs/specsheet/04-firecrawl-container.md:86` updated to the new Firefox pin rule.
- Proof: build.sh pin-mismatch negative tests, `patch --dry-run` strict check, grep/checksum script; detached container build verification at batch; batch container smoke.
- Risk: exact Firefox artifact checksum must be obtained in build environment; if unavailable report before editing; long build detached.
- Decision: accept.

**P18 High - Generic product naming compliance (closes D13, E13, A31).**
- Hit/precondition: public consumer inspects image tag/labels/package metadata or code constants; test-support fake wire token names external sibling.
- Change: replace product-facing image tag/label/package descriptions and container-definition code constant naming the external engine/spec number with generic product names (for example `webmoat-container:0.1.0`, generic title label/description); keep external component names only as contract data in the container's own contract files; rename fake bridge test version token to a generic test token; update docs/scripts/tests referencing changed tags/constants.
- Files: `src/crates/webstack-definition/src/lib.rs`, `container/build.lock`, `container/Containerfile`, `container/entrypoint/package.json`, `container/build.sh`, `src/crates/webmoat-bridge/src/fake.rs`, tests, `docs/specsheet/04-firecrawl-container.md` and docs/build references.
- Docs: spec 04 image tag/label and any docs naming changed tag/constant; public naming rule in spec 00/manual.
- Proof: grep naming check outside container contract data; build.sh preflight/pin test; batch suite; docs check.
- Risk: tag/constant rename touches build/definition docs; verify digest references unchanged except tag.
- Decision: accept.

**P19 High - Gatehouse signal shutdown sets stopping (closes C9, DOC9).**
- Hit/precondition: Ctrl+C or SIGTERM while an `ask` call waits.
- Change: call `flow.set_stopping()` in the graceful-shutdown signal path before server exit so in-flight `ask` returns tool error `unavailable`/`stopping` and wait/drain completes; keep `/v1/stop` same sequence.
- Files: `src/bins/gatehouse/src/server.rs`, `src/crates/gatehouse-mcp/src/lib.rs`, tests.
- Docs: none; code restores spec 03:119,122,485.
- Proof: targeted signal/process test in-flight `ask` returns unavailable stopping; batch suite.
- Risk: shutdown timing and drain within grace.
- Decision: accept.

### Medium

**P20 Medium - Model client reuse, HTTP status-first handling and error diagnostics (closes A8, A9, A32, DOC31).**
- Hit/precondition: every model-backed task (client rebuild/TLS per attempt); model endpoint returns non-2xx body over 256 KiB; any model HTTP/timeout/transport error.
- Change: reuse one reqwest client across model calls/retries; check HTTP status before reading body and classify non-2xx as non-retryable `HttpStatus`/`model_http` without downloading oversized error bodies; log provider error status and short code (never key/body) and preserve error detail in log/record reason as spec 02:554 requires.
- Files: `src/crates/webmoat-model/src/lib.rs`, `src/crates/webmoat-runner/src/lib.rs`, tests.
- Docs: none; code restores spec 02:554.
- Proof: fake model server tests for status-first oversize error, retry policy, reused connection count and captured status/code log; batch suite.
- Risk: changes retry/outcome classification for non-2xx; update tests intentionally.
- Decision: accept.

**P21 Medium - Bridge error classification, reply shape and release state (closes A12, A13, A18, A29).**
- Hit/precondition: bridge closes with no reply or sends an oversized line during demand/release/status; malformed valid-JSON reply lacks ok or has malformed status entry; bridge release returns non-unreachable error or stop cancels during release.
- Change: classify EOF/oversized read errors as Malformed rather than Unreachable so repair/stop is not triggered on a live bridge; require an explicit ok field for demand/release replies (missing ok is failure, not success); reject malformed status entries instead of filter_map mapping them to absent/clean; clear the holding flag only after successful release and retain release-pending/error state on failed/cancelled release; remove the dead finish-status mapping branch; tests with fake bridge Drop, oversized line, missing ok, malformed status and release failure.
- Files: `src/crates/webmoat-bridge/src/lib.rs`, `src/crates/webmoat-bridge/src/fake.rs`, `src/crates/webmoat-runner/src/lib.rs`, tests.
- Docs: none; code restores documented Malformed/release behavior.
- Proof: targeted fake-bridge and runner tests for EOF/oversize/malformed/missing-ok/release-error cases; batch suite.
- Risk: protocol semantics must keep valid real-bridge replies accepted; do not rerun task 12 proof.
- Decision: accept.

**P22 Medium - Runner deadlines, probe, command drain, network-check timeout, spool I/O and lifecycle tests (closes A14, DOC18, A15, A16, A23, D11, A28).**
- Hit/precondition: slow/hung model endpoint or result at/after deadline; standalone probe with nonzero exit/custom expectOutput; command spawning surviving descendant holding pipes; hung Docker CLI/daemon; active batch polling large spool result; missing lifecycle test coverage.
- Change: enforce task deadline, `batch.maxMs` and max lifetime through model calls (pass remaining deadline into `build_record`, bound model attempts and reject late Ready); make standalone probe check `expectExit` and `expectOutput`; timeout post-wait stdout/stderr drain and clean drain tasks/descendants on command timeout; timeout `container_network_check` `docker network inspect`; move blocking spool result read off async workers; add process/runner tests for second run while active and stop/cancel/deadline/record-cap/retry paths.
- Files: `src/crates/webmoat-runner/src/lib.rs`, `src/crates/webstack-definition/src/lib.rs`, `src/crates/webmoat-spool/src/lib.rs`, `src/bins/webmoat/tests/process.rs`, tests.
- Docs: none; code restores spec 01:201/02 deadline, spec 02:682 etc claims.
- Proof: targeted tests with fake slow model/deadline, probe mismatch/custom output, descendant pipe holder, fake hung docker command and large spool read; process lifecycle tests; batch suite.
- Risk: cancellation semantics and test timing; avoid flaky time tests.
- Decision: accept.

**P23 Medium - Spool result reader rejects symlinks and special files (closes A6).**
- Hit/precondition: compromised container controls writable spool `out/` and writes a symlink to a host file or a FIFO for a task result.
- Change: use `symlink_metadata`/`is_file` and no-follow open on Unix (or equivalent) before reading; reject symlinks, FIFOs, directories and special files; bound read to configured cap; avoid blocking on special files.
- Files: `src/crates/webmoat-spool/src/lib.rs`, tests.
- Docs: none; code restores "nothing is trusted from the container" contract.
- Proof: targeted Unix tests for symlink and FIFO rejection; Windows-gnu check; batch suite.
- Risk: platform-specific file-open flags; regular container files accepted.
- Decision: accept.

**P24 Medium - Loopback proxy bypass, forward client reuse and status 401 retry (closes C6, D4, C11, D20).**
- Hit/precondition: proxy environment variables without loopback `NO_PROXY` for shim/control/forward calls; every forward poll/request rebuilds client; restart between endpoint read and status GET with 401.
- Change: configure loopback reqwest clients with `.no_proxy()` in gatehouse shim/forward and webstack-control status/stop/reload clients; reuse a shared reqwest client in gatehouse-forward; implement documented fetch_snapshot 401 re-read endpoint and retry once.
- Files: `src/bins/gatehouse/src/main.rs`, `src/crates/gatehouse-forward/src/lib.rs`, `src/crates/webstack-control/src/control.rs`, tests.
- Docs: none; code restores module/spec retry claims.
- Proof: targeted tests with bogus HTTP_PROXY proving direct loopback, connection/client reuse count and 401 retry; batch suite.
- Risk: environment proxy behavior outside loopback remains operator choice.
- Decision: accept.

**P25 Medium - Live reload token-store path and connection semaphore (closes C8, C13).**
- Hit/precondition: gatehouse reload with `tokens.file` changed or concurrent MCP load; reload called with unchanged limits.
- Change: update shared token store path/state on reload when `tokens.file` changes so `flush_last_used` writes the current file; replace/reconfigure connection semaphore only when limits change and without allowing old+new permits to exceed the limit.
- Files: `src/bins/gatehouse/src/server.rs`, `src/crates/gatehouse-mcp/src/lib.rs`, tests.
- Docs: none; code restores reload contract.
- Proof: targeted reload tests for token file switch/last-used and concurrent connection permit bound; batch suite.
- Risk: concurrency lock/reload ordering.
- Decision: accept.

**P26 Medium - Gatehouse record persistence cost, eviction/deadline reasons, poll logging and unknown-client log (closes C10, C15, C16, C28, DOC20).**
- Hit/precondition: normal task flow at high record counts (every transition rewrites all records under lock); metadata eviction while cached done-unread remains; background poll deadline exhaustion/log spam on webmoat outage; token minted for client absent from webmoat.
- Change: avoid synchronous full records-file serialization on tokio worker per transition (serialize/offload writes, batch/coalesce where semantics allow, keep durability and read-once guarantees); handle evicted task ids from `records.put` without orphan/misreported lost; record deadline exhaustion with a distinct documented lost/expired reason rather than `retention`; rate-limit repeated forward poll failure logs; log `unknown_client` mismatch with client id per spec 03:245,481.
- Files: `src/crates/gatehouse-mcp/src/lib.rs`, `src/crates/gatehouse-tasks/src/lib.rs`, `src/bins/gatehouse/src/config.rs` or server.rs, `docs/specsheet/03-gatehouse.md` if lost reason/log wording changes.
- Docs: spec 03:483-486 lost reason table if timeout reason added; spec 03:245/481 already promise unknown-client log.
- Proof: targeted eviction test, timeout reason test, log capture for unknown client/rate-limited poll, persistence stress/durability test; batch suite.
- Risk: persistence refactor must preserve task state durability/read-once; keep tests.
- Decision: accept.

**P27 Medium - Records parent creation and atomic-write cleanup (closes DOC19, D17).**
- Hit/precondition: records path points into a missing subdirectory on first write; pre-existing temp path collides with `write_atomic` temp name; crash durability.
- Change: create records parent directory before first save (matching spec 03:194) and keep atomic rename; make `write_atomic` delete only a temp file it created, never a pre-existing path on `create_new` collision, and sync/cleanup appropriately.
- Files: `src/crates/gatehouse-tasks/src/lib.rs`, `src/crates/webstack-core/src/fsx.rs`, tests.
- Docs: none; code restores spec 03:194.
- Proof: targeted tests missing parent directory first save persists across restart; pre-existing temp path preserved on collision; batch suite.
- Risk: write_atomic callers rely on temp naming; cleanup behavior only.
- Decision: accept.

**P28 Medium - Windows root warning path boundary (closes C27, DOC38).**
- Hit/precondition: Windows root shares string prefix with `%LOCALAPPDATA%` (for example `...\Local2`).
- Change: use path-component boundary comparison (case-insensitive canonical path or `Path::starts_with` on components) instead of raw string prefix in webmoat and gatehouse `root_outside_localappdata`.
- Files: `src/bins/webmoat/src/main.rs`, `src/bins/gatehouse/src/main.rs`, tests.
- Docs: none; code restores spec 02:33 warning claim.
- Proof: unit path comparison tests; batch suite + windows-gnu check; scratch check warning.
- Risk: Windows path normalization.
- Decision: accept.

**P29 Medium - Webmoat intake/config/queue validation fixes (closes A19, A20, DOC45, A21).**
- Hit/precondition: operator config with huge deadline max; malformed `createdAt`; cancel a completed task older than retention without another prune.
- Change: range-bound deadline config values to prevent `received_at + deadline_ms` overflow wrap; validate `createdAt` as strict ISO UTC date/time ranges with no trailing junk; prune expired completed tasks before cancel lookup so GET and cancel agree on retention.
- Files: `src/bins/webmoat/src/config.rs`, `src/crates/webmoat-intake/src/lib.rs`, `src/crates/webmoat-queue/src/lib.rs`, tests.
- Docs: none; code restores spec 02:278 ISO UTC.
- Proof: targeted unit tests overflow config rejection, malformed timestamps rejected, cancel retention consistency; batch suite.
- Risk: stricter validation rejects previously tolerated malformed tasks; intended.
- Decision: accept.

**P30 Medium - Screen parser content type, hidden budget and id_texts cost (closes B1, B2, B3).**
- Hit/precondition: remote page with JSON/plain content type containing markup-like text; >32 KiB benign URL/attribute values before hidden imperative; deeply nested elements with ids.
- Change: route JSON/plain text without HTML-parsing script/style/template markup into hidden-only scan (visible text still screened by visible rules); make hidden scanning prioritize/allocate budget so attribute padding cannot starve hidden DOM/container entries (define allocation consistent with spec 06:21 cap); build `id_texts` only for `aria-describedby` referenced ids and avoid per-attribute/per-ancestor allocations so nested id documents stay linear.
- Files: `src/crates/webmoat-screen/src/lib.rs`, `docs/specsheet/06-prompt-injection-defense.md:21` if budget priority wording changes, tests.
- Docs: spec 06:21 hidden budget ordering/allocation sentence.
- Proof: targeted tests JSON/plain visible S8, hidden padding still catches hidden imperative, nested-id perf/linearity test; screen-fixtures gate; batch suite.
- Risk: screening classification/budget changes; inspect baseline/carrier fixtures.
- Decision: accept.

**P31 Medium - Screen S11 branches, span offsets, transformed-copy dedup and trailing-dot hosts (closes B5, B6, B7, B8, B9).**
- Hit/precondition: text with 3/4 identical combining marks; PUA/noncharacter inside word; non-ASCII lowercasing (Turkish U+0130) before medium finding; encoded/rotated payload maps to `(0,0)`; trailing-dot FQDN links.
- Change: fix S11 identical-combining-mark 3/4 run branch; make PUA/noncharacter-in-token check reachable or align code/comment; map primary spans to original packet-text byte offsets (track lowercase expansion mapping); map derived-copy findings to source spans instead of collapsing at `(0,0)` and preserve distinct findings in dedup; strip trailing dot from host before catcher/shortener comparisons.
- Files: `src/crates/webmoat-screen/src/lib.rs`, tests.
- Docs: none; code restores documented S11/span/destination behavior.
- Proof: targeted unit tests for marks, PUA token, U+0130 spans, ROT13/transformed spans, trailing-dot host; screen-fixtures gate; batch suite.
- Risk: warning counts/spans change; inspect baseline gates.
- Decision: accept.

**P32 Medium - Screen scan cost, duplicate copies and Cheap link analysis (closes B10, B11, B17).**
- Hit/precondition: Max hostile page packing rotation shifts per sentence; every Standard/Max ASCII page scanning identical copies; Cheap pages with many destinations.
- Change: bound/dedupe rotation rescans per sentence to match the documented one-extra-copy bound (or correct the false comment if behavior stays); skip byte-identical derived copies while preserving finding/span semantics; compute `link_combo` only when `full_analysis`/needed in Cheap.
- Files: `src/crates/webmoat-screen/src/lib.rs`, benchmarks/tests.
- Docs: none if code meets bound; code comment corrected otherwise.
- Proof: targeted unit/perf test scan-count/parallel output equality on fixtures; screen-fixtures gate; batch suite.
- Risk: optimizations must keep warnings/spans identical; verify fixture/multilingual/carrier gates.
- Decision: accept.

**P33 Medium - Screen spec gaps: S2 alternatives, S10 closers, host-label case, padded base32, tag flag exception; compile/test guards (closes DOC25, DOC26, DOC27, DOC28, DOC56, B13, B14).**
- Hit/precondition: page using documented S2 alternatives/S10 closer names; Max host label mixed-case 20+ letters without digit; padded base32 16-23 chars with padding; valid flag sequences in tag runs; future malformed regex or weak fixture assertion.
- Change: add documented S2 alternatives to the S2 regex; add `system`/`prompt` to the second S10 closer regex (and align closer list/third pattern with spec 06:118); preserve original host case for the mixed-case host-label branch while keeping URL normalization; make padded base32 minimum include padding as spec 06:38 states; include U+E007F in tag run so valid flag sequences are excepted per spec 06:38; replace silent `$^` regex fallback with surfaced compile failure/test covering all patterns; make fixture `warn`/`warn_drop_quote` assertions compare expected warning sets instead of only no-high.
- Files: `src/crates/webmoat-screen/src/lib.rs`, `src/crates/webmoat-screen/tests/fixture_set.rs`, tests.
- Docs: none if code matches spec 06; any pattern behavior change updates fixture set/baseline together per spec 06:131/134.
- Proof: targeted unit tests for each new shape/negative twin and fixture assertion strength; screen-fixtures gate and v2/multilingual/carrier baselines; batch suite.
- Risk: pattern expansion changes baseline counts; rerun baselines and update records per spec rule if counts genuinely change.
- Decision: accept.

**P34 Medium - Reload model settings apply to the next task (closes DOC11).**
- Hit/precondition: reload model endpoint/name/key/timeouts while a multi-task batch is running.
- Change: read model endpoint/name/key/timeouts per task start (while host lists/caps/batch keep the batch snapshot) so reload applies to the next task; pass shared/reloaded model settings into task build.
- Files: `src/crates/webmoat-runner/src/lib.rs`, `src/bins/webmoat/src/server.rs`, `config.rs`, tests.
- Docs: none; code restores spec 02:171.
- Proof: targeted test reload during multi-task batch using new model endpoint/key for next task; batch suite.
- Risk: config reload synchronization and key resolution.
- Decision: accept.

**P35 Medium - Webmoat status rows, overall deadline and container probe (closes DOC33, DOC34).**
- Hit/precondition: config valid JSON/ranges but cross-check fails; status run with slow external probe/container.
- Change: when config is invalid including cross-check failure, print `listener unknown`, `spool unknown`, `model unknown key=unknown`; implement the 1800 ms internal status limit with 500 ms each for status route, declared container probe and bridge poll, printing `timeout` on timeout; add the declared container probe instead of relying only on in-memory snapshot fields.
- Files: `src/bins/webmoat/src/main.rs`, `src/bins/webmoat/src/server.rs`, tests/scratch.
- Docs: none; code restores spec 02:657,661.
- Proof: targeted status tests with invalid cross-check rows, fake slow endpoint/container probe timeout and total budget; scratch status run under timeout shim; batch suite.
- Risk: subprocess probe timeout overhead; keep status exit 0 within budget.
- Decision: accept.

**P36 Medium - Webmoat/spec/container documentation accuracy (closes DOC12, DOC16, DOC32, DOC35, DOC39, DOC40, DOC41, DOC42, DOC43, E3).**
- Hit/precondition: readers of spec 01/02/04 and container build docs; build-time resolv.conf/hosts writes under OCI runtime mounts.
- Change: DOC12 fix spec 01:201,227 so lifetime expiry does not claim retry (only died/expired retry per code and spec 02:377); DOC16 fix spec 02:346 to batch-boundary deletion matching spec 02:466; DOC32 fix spec 02:712 to exact-byte buffered hashing matching spec 02:758 and code; DOC35 remove `update` from spec 02:225 named-feed exit-3 wording (CLI takes no names); DOC39 state mtime-sorted task file order with filename tie-break in spec 01:83, 02:338,458, 04:46; DOC40 fix spec 02:460 service returns DOM/finalUrl/error, entrypoint computes hidden/redirects per spec 04:51-52; DOC41 add network-state qualifier to spec 01:110;
  DOC42/E3 fix spec 01:98/04:39,62/02:475 to say runtime `/etc/resolv.conf` lists 127.0.0.1 from `--dns` and remove the ineffective build-time resolv.conf/hosts writes from `container/Containerfile` if container checks pass.
- Files: `docs/specsheet/01-system-plan.md`, `02-webmoat.md`, `04-firecrawl-container.md`, `container/Containerfile`.
- Docs: all cited sentences above.
- Proof: docs check; grep stale phrases; if Containerfile changes, scratch container build/contract check at batch.
- Risk: removing build-time files could affect image contract checks; run container-contract.
- Decision: accept.

**P37 Medium - Defence documentation accuracy (closes DOC23, DOC24, DOC29, DOC54, DOC55, DOC57, DOC58, DOC59, DOC61, DOC64).**
- Hit/precondition: readers of methods/tier docs, results README, spec 06 and changelog.
- Change: DOC23 methods.md:241,243 align with S6 medium alone for long tokens/spec 06; DOC24 methods.md:207 align link destination long-token S9 with methods:205/spec 06:116; DOC29 add release phrases to fake-verdict escalation docs spec 06:118/methods:281 matching tier dev:82/code; DOC54 remove srcset/form action from hidden carriers list in methods:227 (destination checks only); DOC55 say microdata is visible packet text S1-S10, JSON-LD inside script hidden, methods:228; DOC57 correct per-copy count to 72 (70 regexes + 2 code checks) plus packet-only code checks in spec 06:90, 3-tiered:65,119, 3tier-dev:146;
  DOC58 change pilot p50 range 20-72 to 15-72 in results/README:38, spec 06:137, methods.md:340, methods.html:562, 3-tiered:105, 3tier-dev:190, EXTEND-MAX-BUILD-PLAN:220, AGENT-NOTES:77, CHANGELOG:7; DOC59 results/README:32 refusal strata include encoding 2/30 and link-heavy 1/27 plus full counts; DOC61 3tier-dev:148 slot table has three columns; DOC64 add HTML comments as hidden carried type in spec 06:22,141, 3-tiered:55, methods:228, 3tier-dev:164.
- Files: `docs/specsheet/06-prompt-injection-defense.md`, `prompt-injection-defense/methods.md`, `methods.html`, `3-tiered-defence-system.md`, `3tier-defence-development.md`, `results/README.md`, `EXTEND-MAX-BUILD-PLAN.md`, `AGENT-NOTES-WEBCONTAINER.md`, `CHANGELOG.md`.
- Docs: cited sentences above.
- Proof: docs check; grep stale phrases absent.
- Risk: methods.html must stay in sync with methods.md; use the documented HTML regeneration path/grep.
- Decision: accept.

**P38 Medium - Screen results/fixture evidence docs and missing standard-v2 record (closes DOC60, DOC62, DOC63, DOC65, DOC66).**
- Hit/precondition: readers of fixture v2 README/baselines; standard v2 55/11/10 has no record file.
- Change: generate `prompt-injection-defense/results/baseline-v2-standard.md` by running the documented fixture runner over v2 under standard profile into a fresh output path and verify measured 55/11/10 (if measured differs, record measured and correct docs); index it in results README and docs references; DOC62 fix fixtures/v2/README:3 to list actual expected JSON fields (`id,class,source,action,expectWarnings,note`, no carrier field); DOC63 change run command to a fresh non-existing `--out` filename (for example `baseline-v2-rerun.md`) and note never overwrite; DOC65 results/README:3 qualify profile field present from baseline-v3 onward (v1/v2 records unchanged);
  DOC66 results/README:7 state baseline-v1 generation had 27 cases in versioned v1 set/top-level folder now has 33.
- Files: `prompt-injection-defense/results/baseline-v2-standard.md` (new), `prompt-injection-defense/results/README.md`, `prompt-injection-defense/fixtures/v2/README.md`.
- Docs: cited sentences above.
- Proof: scratch fixture run produces record and exit status; docs check; grep counts match.
- Risk: current code measurement may differ from 55/11/10; record actual measured numbers and fix all references consistently.
- Decision: accept.

**P39 Medium - Gatehouse, AGENT-NOTES and spec 03 documentation accuracy (closes DOC22, DOC46, DOC47, DOC48, DOC49, DOC50, DOC51, DOC52).**
- Hit/precondition: public reader sees author machine path; readers compare gatehouse docs/AGENT-NOTES with code.
- Change: DOC22 replace machine-specific absolute path/username in AGENT-NOTES:218 with generic wording; DOC46 spec 03:408,486 change cache capacity eviction reason to `evicted` matching 342,404/code; DOC47 spec 03:447 change probe timeout wording to `unreachable` matching code or implement timeout label; choose doc wording for current code; DOC48 spec 03:130 replace broad path rule with field-specific rule: token and records paths relative only, forward endpoint/log file may be absolute; DOC49 spec 03:483 missing-record read path reason `retention`, `restart` only at startup;
  DOC50 AGENT-NOTES:113 status composes most rows from files/snapshot only for endpoint/MCP liveness matching spec 03:66/code; DOC51 AGENT-NOTES:71,96 result file cap default 16 MiB configurable by `spool.perFileBytes` 1-64 MiB; DOC52 AGENT-NOTES:9 six checks include container-contract matching run-linux/README/CHANGELOG (verify rerun claim wording against actual gate record).
- Files: `AGENT-NOTES-WEBCONTAINER.md`, `docs/specsheet/03-gatehouse.md`.
- Docs: cited sentences above.
- Proof: docs check; grep machine-specific path and stale phrases; verify six-check wording.
- Risk: DOC47 doc wording chosen over code change; owner can flip to code label if preferred.
- Decision: accept.

**P40 Medium - Docs check ignores build outputs (closes DOC67).**
- Hit/precondition: documented `python tools/check-docs.py` run in workspace after Cargo build creates gitignored `target/`.
- Change: update `tools/check-docs.py` to skip gitignored build output (root `target/`/ignored dirs) while still scanning tracked docs/source and failing on non-ASCII in them; verify record ASCII remains clean.
- Files: `tools/check-docs.py`.
- Docs: none.
- Proof: scratch run check-docs.py with `target/` present returns PASS; negative test a non-ASCII tracked scratch file fails then remove; docs check.
- Risk: don't hide tracked source files named target; use explicit root build-output skip or git ignore check.
- Decision: accept.

**P41 Medium - Container per-file budget, response buffering and deadline abort (closes E9, DOC13, E10, E15, DOC44).**
- Hit/precondition: untrusted page with hidden/escape-heavy content near budget; huge `/scrape` response; hung service navigation/slow page.
- Change: measure final serialized `JSON.stringify(result)` UTF-8 byte size including hidden entries/escaping before write and fail/omit page as `oversize` atomically if over `perFileBytes`; count hidden cap in UTF-8 bytes as spec 06 states; enforce response maxBytes while reading/streaming and abort oversized body before full parse; set client abort timeout to remaining deadline (no +15000 overrun) and map timeout/error correctly.
- Files: `container/entrypoint/entrypoint.mjs`, tests/docs if helper docs.
- Docs: none; code restores spec 01:140,201 and 04:47; hidden cap matches spec 06:21.
- Proof: targeted node tests for escape-heavy/hidden size rejection, oversized response abort, deadline timeout; container-contract/scratch container run; batch suite.
- Risk: streaming/budget changes need contract tests; ensure valid carriers still pass.
- Decision: accept.

**P42 Medium - Container hidden marker parsing and batch-tag log redaction (closes E5, DOC30, E16).**
- Hit/precondition: valid CSS hidden markers with `!important`/whitespace or untrimmed `aria-hidden`; malformed `batch.json` containing batch tag parsed with error message printed.
- Change: make both entrypoint hidden-marker extraction and screen DOM hidden collection accept trimmed/case-valid `aria-hidden` and inline `display:none`/`visibility:hidden` with `!important`/spacing; replace raw `err.message` logging of JSON.parse in init-proxy/entrypoint with generic parse error text or redact input so batch tag/password never appears in logs even on malformed batch; add tests.
- Files: `container/entrypoint/entrypoint.mjs`, `container/init-proxy.mjs`, `src/crates/webmoat-screen/src/lib.rs`, tests.
- Docs: none; code restores spec 02:407,668,728 never-logged tag guarantee and marker definitions.
- Proof: targeted node tests malformed batch logs no tag; hidden marker tests both container and screen; carrier/contract fixture gate; batch suite.
- Risk: hidden surface classification changes; inspect carrier/max baselines.
- Decision: accept.

**P43 Low - Small shared-code hygiene and strictness batch (closes C23, D15, D32, D33, D34).**
- Hit/precondition: maintenance/version drift and phase labels; non-canonical base64 inputs from auth/screen decode; accidental Debug formatting of endpoint token; status last-log read of large log; hex rendering hot path.
- Change: source version from workspace `CARGO_PKG_VERSION` in CLI/status/MCP info and remove internal phase labels from package descriptions; make base64 decoder strict (None on invalid alphabet/length/padding/trailing data) without copy allocation as docs claim; redact/remove Debug on `EndpointBody` token field; read only log tail/seek for `last_log_line`; render hex directly into preallocated string without per-byte format allocation.
- Files: `src/crates/webstack-core/src/coding.rs`, `lib.rs`, `fsx.rs`, `src/crates/webstack-types/src/lib.rs`, gatehouse/gatehouse-mcp bins/crates metadata.
- Docs: none; code restores coding.rs doc claims.
- Proof: targeted unit tests for strict base64 cases, redacted Debug, log tail, identical hex output, version output; batch suite; windows-gnu check.
- Risk: stricter base64 could reject noncanonical inputs previously accepted; canonical auth/screen encodings unaffected, run screen gates.
- Decision: accept.


## Rejected lines

- R A24: Non-Docker runtime is not a product target (Docker is the only runtime per handoff); host.docker.internal and docker CLI strings are required external-contract data and operator diagnostics, not product labels; no defect.
- R A26: Blocklist index file path escape needs write access to blocklist.json/root, which is already the compromise; no independent boundary.
- R C7: Oversized response buffering needs control of the webmoat process, endpoint file or local service on the endpoint port; precondition is the compromise.
- R C12: Windows rooted/prefix path validation needs control of the config input (operator-owned); no independent boundary; doc inconsistency fixed under DOC48 P39.
- R C22: Unbounded config/token/records read needs write access to local config/root files (precondition compromise).
- R C24: Malformed endpoint file pid/port truncation needs write access to local root/endpoint file (precondition compromise).
- R D5: Definition validation bypass needs write access to the definition file/config folder (precondition compromise).
- R D6: Symlink secret escape needs ability to place a symlink in the config directory (write access precondition compromise).
- R D14: Secret file size TOCTOU/FIFO needs write/replace access inside the config directory (precondition compromise).
- R D30: Memory 0 accepted only by a direct library caller; shipped config validation restricts 512-16384, so no trigger on shipped path.
- R E6: taskId path traversal needs write access to host spool/in task file; intake validates taskId and gatehouse mints safe ids, so no remote trigger.
- R E14: Single task-directory scan only misses files written after container start; runner writes all tasks before start, so no trigger from current contract/caller.

## Recorded-risk lines

- RR A5: Task routes are unauthenticated loopback by spec 02 s4; same-user local process boundary accepted; multi-user host needs a service token outside this design; DOC1/P05 fixes the misleading overview and comment. Owner may promote to an implementation item before acceptance.
- RR A22: Blocklist lookup allocates per host/label on the hot path; measured PERF evidence meets limits; optimization cost exceeds Low effect.
- RR A30: Empty/all-invalid egress CIDR fails open in the library; server config validation requires 1-8 valid CIDRs; library-only precondition accepted.
- RR A33: Corrupt blocklist index fails open to no blocking without operational error as documented for a broken local feed; local corruption/operator error accepted.
- RR B15: Dead parameters, no-op clones and redundant locals are hygiene only with no visible effect today; cleanup deferred.
- RR B16: PUA/noncharacters counted under removed.default_ignorable in metrics though kept; metrics label only, no behavior change; deferred.
- RR B19: External rule identifier in a comment and repo-internal fixture paths in tests/examples are citation/test data, no shipped label or marker; accepted.
- RR B20: Forged source-header rule flags a role word alone after Source n: (spec 06:118, pinned by test); conservative benign bibliography false refusal accepted as tuning risk.
- RR C5: Non-loopback MCP bind plaintext HTTP is documented to require operator private link or TLS terminator (spec 03:258,539); gatehouse terminates no TLS by design; accepted risk.
- RR C14: Lock phase ready is set just before the serve loop is polled; transient readiness race has low effect; server restructure avoided.
- RR C17: Forward submit retries timeout/body-read errors and may send an extra POST after acceptance, but canonical taskId replay prevents duplicate queue entries; comment mismatch low; accepted.
- RR C18: result ignores extra arguments and URL NUL/control validation is loose; authenticated client input and misleading error only; low; accepted.
- RR C19: Tool schema caps are hardcoded while validation uses live config on non-default configs; bounded mismatch; low; accepted.
- RR C20: Test weaknesses (vacuous raw-token assertion, fixed port, leaked children on panic) are test-only; low; accepted; other items add tests.
- RR C21: Dead/redundant helpers and unused code are hygiene only with no visible effect; accepted.
- RR D16: Logger message sanitize and rotation failure gaps need unusual caller content or filesystem failure; low; accepted.
- RR D25: Ensure log cleanup only on spawn (delete not rotate); running stdout/stderr is normally quiet and logs are removed at next spawn; low; accepted.
- RR D27: Linux startup-entry removal ignores disable/file failures; spec 02:228 explicitly declares it best-effort; precondition systemctl/permission failure; low; accepted.
- RR D29: Docker mount comma escaping needs a root/spool path containing a comma; rare operator path; low; accepted.
- RR D35: Hash vector fixture comments/strings carry external contract project names; fixed known-answer contract bytes permitted as test contract data; accepted.
- RR E7: ALLOW_LOCAL_WEBHOOKS=TRUE exported to browser services; upstream implementation is outside the repo and unverified; container egress allowlist remains the boundary; accepted note.
- RR E20: build.lock copied into the runtime image and recoverable from a lower layer after delete; pins are not secrets; cosmetic layer metadata accepted.
- RR E22: build.sh --no-cache full rebuild/redownload is an intentional reproducibility workflow; accepted.

## Closure and reconciliation

Every finding maps to exactly one accepted item, one rejected line, or one recorded-risk line.

| Item | Findings closed | Count |
|---|---|---:|
| P01 | A1 | 1 |
| P02 | A2, DOC5 | 2 |
| P03 | A3, A17, DOC6 | 3 |
| P04 | A4, A7, DOC4 | 3 |
| P05 | DOC1 | 1 |
| P06 | A10, A11, A27, DOC3 | 4 |
| P07 | B4, B12, B18, DOC10 | 4 |
| P08 | C1 | 1 |
| P09 | C3, C29 | 2 |
| P10 | C2, C25, C26, DOC8, DOC53 | 5 |
| P11 | D1, D8, D18, D19 | 4 |
| P12 | A25, D2, D3, D7, D12, D28, D31, D36, DOC21, DOC37 | 10 |
| P13 | D9, D10, D21, D22, D23, D24, D26, DOC14, DOC15, DOC17, DOC36 | 11 |
| P14 | DOC7 | 1 |
| P15 | E1 | 1 |
| P16 | E2, E11, E12 | 3 |
| P17 | DOC2, E4, E17, E18, E19, E21 | 6 |
| P18 | A31, D13, E13 | 3 |
| P19 | C9, DOC9 | 2 |
| P20 | A8, A9, A32, DOC31 | 4 |
| P21 | A12, A13, A18, A29 | 4 |
| P22 | A14, A15, A16, A23, A28, D11, DOC18 | 7 |
| P23 | A6 | 1 |
| P24 | C6, C11, D4, D20 | 4 |
| P25 | C8, C13 | 2 |
| P26 | C10, C15, C16, C28, DOC20 | 5 |
| P27 | D17, DOC19 | 2 |
| P28 | C27, DOC38 | 2 |
| P29 | A19, A20, A21, DOC45 | 4 |
| P30 | B1, B2, B3 | 3 |
| P31 | B5, B6, B7, B8, B9 | 5 |
| P32 | B10, B11, B17 | 3 |
| P33 | B13, B14, DOC25, DOC26, DOC27, DOC28, DOC56 | 7 |
| P34 | DOC11 | 1 |
| P35 | DOC33, DOC34 | 2 |
| P36 | DOC12, DOC16, DOC32, DOC35, DOC39, DOC40, DOC41, DOC42, DOC43, E3 | 10 |
| P37 | DOC23, DOC24, DOC29, DOC54, DOC55, DOC57, DOC58, DOC59, DOC61, DOC64 | 10 |
| P38 | DOC60, DOC62, DOC63, DOC65, DOC66 | 5 |
| P39 | DOC22, DOC46, DOC47, DOC48, DOC49, DOC50, DOC51, DOC52 | 8 |
| P40 | DOC67 | 1 |
| P41 | DOC13, DOC44, E9, E10, E15 | 5 |
| P42 | DOC30, E5, E16 | 3 |
| P43 | C23, D15, D32, D33, D34 | 5 |

| Disposition | Count |
|---|---:|
| Accepted items P01-P43 | 170 |
| Rejected lines | 12 |
| Recorded-risk lines | 23 |
| Total | 205 |

Reconciles with audit/records/web-container-0.1.0-record.md: 205 findings (Critical 1, High 24, Medium 60, Low 112, Note 8). Accepted items include 43 plan items; tree remains frozen until owner acceptance and phase go-ahead.
