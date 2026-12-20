# Historical phase 0 discussion

Status: closed. Phase 0 is closed: steps 1 to 9 are decided and integrated into the specifications, the agent notes, the build plan and the map in the same pass per step. Building started at Phase 1 in BUILD-PLAN.md.

Superseded note added 2026-12-12 (history below unchanged): Phases 1-5 are built and the Phase 5 gate passed on 2026-12-12 in the earlier builds (superseded by the Docker-only change since; the Docker rebuild and gate are done);
the Phase 6 bridge line client is built fake-first (c5127cd), the real-bridge run passed (task 12, recorded bridge-side at 6e62ed6), the gate client is not built (task 13 moot; gate settled bridge-side), and the loopback hash field (task 14) has since shipped as `bodyHash` head fields (`webstack-hash`, spec 08), with keying per hop parked and the stream chunk and trailer shape and file attachment hashing deferred bridge-side.
Crates and bins now nest under `src/crates/` and `src/bins/`. Current container image pin: `sha256:58ff6bae41c9098f2342fe343d16602620c578b9052e23e9eb70ff58d13be489` at 539184737 bytes from the two-build proof run 49697486928 (spec 04).
Blocklist premade menu reworked (3f8c29b): URLhaus removed, StevenBlack unified hosts and HaGeZi TIF medium in, premade providers keyless only.

Historical record note: this discussion is closed and kept in `docs/` for the decision history only. It carries no normative force; the current rules live in `docs/specsheet/`. The text below is unchanged.

Correction (2026-12-20): the fetch-only decisions below are rejected by the owner verdict in `ARCHITECTURE-FAILURE-REPORT.md`. The claim that both browser sandboxes were enabled is false; Chromium runs with Playwright-injected `--no-sandbox` because the service never passes `chromiumSandbox: true`. Firefox keeps its sandbox. Firecrawl is the centre of the project and its full local platform plus direct browser control through Firecrawl's bundled Playwright are the current target in `docs/specsheet/00-overview.md` and `docs/firecrawl-info/`.

## How we use this document

1. We take the steps in order and we finish one step before we move to the next step.
2. Each item stays open until we record a decision under it in this document.
3. A decision names the chosen form and the items it affects, so a later item does not have to guess an earlier name.
4. When a step is closed, its decisions move into the specifications and the agent notes, and this document records that the step is closed.
5. Binding naming rule: no FRONTEND or FRONT- name, term, or title appears in any doc, code, or name in this stack. A candidate name that breaks this rule is withdrawn, not debated.
6. Call the binary gatehouse by that name. Do not call gatehouse a daemon in chat, docs, or code. Say what gatehouse does in plain words instead: gatehouse is a managed service process and the MCP server. The OS service manager starts gatehouse in standalone mode, and the bridge starts gatehouse on demand in bridged mode.

## Settled basis

The settled basis is not reopened in this discussion. The chain is agent to gatehouse to webmoat to the container in both modes. webmoat is the only outside link, the screen, the model caller, and the spool owner. The container holds no agent, key, credential, screen code, or task record. Standalone is built before bridged mode. No sibling UI project has any interface with this stack. The specifications in docs/specsheet/ are normative below the decisions we record here.

## Discussion order

1. Names and install layout, because every config path, definition file, lock file, and bridge registration depends on these names.
2. Workspace and technology choices, because these choices decide what the Phase 1 skeleton code looks like.
3. Common process shape for both binaries, because root, lock, endpoint, status, stop, and ensure are shared behaviour.
4. The gatehouse contract, because the MCP surface, token store, and forward client are one side of the loopback link.
5. The webmoat contract, because intake, queue, spool, egress, screen, model call, and record-v1 are the other side of the link.
6. The container interface and image, because the spool and egress interfaces from step 5 fix the entrypoint and the healthcheck.
7. Supervision and bridge-facing work, because TTL values, definition files, and the demand line client belong to bridged mode.
8. Deferred decisions, because hashing fields, screen severities, quota values, service trimming, and digest reproducibility wait for their JSON hash field pin or their measurements.
9. The build sequence, because BUILD-PLAN.md phases 1 to 6 each carry evidence that must exist before the next phase starts.

## Step 1: Names and install layout

Each item stays open until a decision is recorded under it. The current form in each item is the form the specifications use today. Confirming an item keeps that form, and renaming an item changes every document and contract reference to that name.

### 1.1 Binary names

The specifications name the two executables webmoat and web-agent. We decide whether both names stay, or whether either name changes before code, definitions, and installer layout fix them in place. This item affects the bridge definitions, the status rows, the log lines, and every command example in the specifications.

Decision: the name webmoat stays, and the name gatehouse replaces web-agent. The pair names one castle picture. webmoat is the moat and the trusted service behind it. gatehouse is where an agent is checked in, authenticated, admitted, entered in the task ledger, forwarded to webmoat, and handed back a result. A search of the bridge repo, the ntfy repo, and both foton UI project repos found no existing use of gatehouse, so the name conflicts with nothing in the related repos. Two disciplines carry into the specifications when this decision is integrated.
The bridge allow-or-forbid decision is always written as gate decision in full, and the name gatehouse is always written in full and never shortened to gate. The place definition in spec 03 states that screening, host lists, and model keys belong to webmoat, so gatehouse is never read as the screen. The rename pass covers the bridge definition id and file, the root variable and folder, the lock, log, and managed marker names, the MCP server name, and the bridge spec 02 placeholder.

### 1.2 Bridge definition ids and definition file names

The specifications use the ids webmoat, webmoat-container, and web-agent, with definition files webmoat.json, webmoat-container.json, and web-agent.json under each root bridge/ directory. We decide whether the ids and file names stay aligned with the binary names from item 1.1, because the operator registers each file with foton-bridge definitions add and a duplicate id is refused at load.

Decision: the ids are webmoat, webmoat-container, and gatehouse, with definition files webmoat.json, webmoat-container.json, and gatehouse.json under each root bridge/ directory. The container id keeps the webmoat-container form, so the id names the owner in the bridge registry and cannot collide with a plain container id from another stack.

### 1.3 MCP server name, MCP endpoint, and tool names

The specifications name the MCP server web-agent, the endpoint path /mcp, and the tools ask and result. We decide whether the server name, the endpoint path, and both tool names stay, because an agent client is configured with these names and the stdio shim uses the same tool schema.

Clarification: the MCP server is gatehouse itself. There is no separate MCP server binary and no installed third-party server program. The gatehouse binary serves MCP over Streamable HTTP on its fixed MCP listener, and the gatehouse mcp subcommand is a stdio shim in the same binary that proxies newline-delimited JSON-RPC to that listener. webmoat serves no MCP surface. Whether the MCP protocol code is hand-written in the workspace or taken from a Rust MCP library is a step 2 choice. Spec 03 section 6 fixes the JSON message behaviour either way: stateless JSON-RPC over HTTP POST /mcp, initialize, ping, tools/list, and tools/call with the tools ask and result.

Decision: the serverInfo name is gatehouse, the MCP endpoint path is /mcp, and the tool names are ask and result. Gatehouse itself is the MCP server.

Deployment constraint recorded with this decision: the whole web stack will live on an old laptop connected to a network for extra isolation, and gatehouse must be reachable from other machines. In the owner's case the data crosses machines and domains bridge to bridge: bridge to bridge passing the data when crossing machines and domains. The protocols and APIs that carry that reachability are MCP Streamable HTTP at POST /mcp with a per-client bearer token on the fixed MCP port, and the stdio shim for a local client on the laptop itself.
webmoat stays loopback only on that laptop, gatehouse forwards its task to webmoat over loopback, and neither webmoat nor the container is reachable from the network. Each machine domain has its own bridge, and cross-machine reachability rides the bridge to bridge path between those bridges, which is bridge project business outside the web definitions and clients. Gatehouse terminates no TLS under spec 03, so any direct non-loopback MCP listener the operator later chooses rides a private VPN link or an operator TLS terminator, and its bind and firewall treatment is settled with the step 4 config work under the ntfy spec 13 and spec 14 standards already cited in the specifications.
A direct remote MCP connection to gatehouse remains a supported option under that bind choice. The layout may switch, with OpenCode also living on the laptop, or with multiple OpenCode installs on multiple machines, and this public repository stays flexible across those layouts instead of fixing one topology in names or protocols.

### 1.4 Root folder names, environment overrides, and default locations

The specifications resolve the webmoat root from WEBMOAT_HOME, else %LOCALAPPDATA%\webmoat on Windows and ~/.local/share/webmoat on Linux. The specifications resolve the web-agent root from WEB_AGENT_HOME, else %LOCALAPPDATA%\web-agent on Windows and ~/.local/share/web-agent on Linux. We decide whether the folder names, the variable names, and the default locations stay, because the installer, both status commands, and the bridge definitions all carry these paths.

Owner comment recorded: the Windows habit of spreading one program's files across the system is not wanted, and the files of one binary stay together. Linux organization is not contested, provided the result is not a mess.

Revised proposal under discussion: one root folder per binary holds everything that binary owns, on both systems, with the executable installed in that same root folder. On Windows the defaults stay %LOCALAPPDATA%\webmoat and %LOCALAPPDATA%\gatehouse as single folders, with no Program Files split and no second config location. On Linux the defaults stay ~/.local/share/webmoat and ~/.local/share/gatehouse as single folders, with config, state, spool, locks, and logs kept together in the one root instead of spread across several XDG locations.
WEBMOAT_HOME and GATEHOUSE_HOME override the default root, so an operator can place each stack folder anywhere together, for example one visible folder tree on the old laptop.

Decision: one root folder per binary holds everything that binary owns, with the executable installed in that root folder. Defaults are %LOCALAPPDATA%\webmoat and %LOCALAPPDATA%\gatehouse on Windows, and ~/.local/share/webmoat and ~/.local/share/gatehouse on Linux. WEBMOAT_HOME overrides the webmoat default, and GATEHOUSE_HOME overrides the gatehouse default.

### 1.5 File names inside each root

The specifications place config.json, the lock file, endpoint.json, and the log file in each root, plus spool/ and keys/ for webmoat and tokens.json, tokens/local.token, and tasks.json for web-agent. The specifications also name the managed markers webmoat-managed.json and web-agent-managed.json and the ensure child logs under logs/. We decide whether each file name stays, because the installer writes these files once and the CLI reads them on every start.

Decision: every file name in the proposal stands, with gatehouse renamed in. The webmoat root holds config.json, webmoat.lock, endpoint.json, webmoat.log, spool/, keys/, bridge/webmoat.json, bridge/webmoat-container.json, webmoat-managed.json, and logs/webmoat-stdout.log plus logs/webmoat-stderr.log. The gatehouse root holds config.json, gatehouse.lock, endpoint.json, gatehouse.log, tokens.json, tokens/local.token, tasks.json, bridge/gatehouse.json, gatehouse-managed.json, and logs/gatehouse-stdout.log plus logs/gatehouse-stderr.log.

### 1.6 Client names, the shim client, and the token form

The specifications require a client id to match ^[a-z0-9][a-z0-9_-]{0,63}$, name the stdio shim client local by default, and form a token as wa_ plus 32 lowercase hex characters. We decide whether the pattern, the default shim client name, and the token prefix stay, because the webmoat clients map, the token store, and the shim token file all use these forms.

Decision: the client id pattern ^[a-z0-9][a-z0-9_-]{0,63}$ stands, the shim client name local stands, and the shim file tokens/local.token stands. The token form is gh_ plus 32 lowercase hex characters. The prefix gh_ replaces wa_.

### 1.7 CLI subcommand names for both binaries

The specifications give both binaries the run, status, stop, ensure, reload, check, and version subcommands, give webmoat a cancel subcommand, and give web-agent the mcp subcommand plus token mint, rotate, revoke, list, and status. We decide whether the verb list stays identical for both binaries where the behaviour is shared, because the bridge definitions declare the stop command by name and the operator scripts call these verbs.

Decision: the shared verbs run, status, stop, ensure, reload, check, and version stand identical on both binaries. Webmoat adds cancel. Gatehouse adds cancel, mcp, and token mint, rotate, revoke, list, and status.

### 1.8 Container, image, network, and spool names in the definition

The container definition carries the image reference by digest, the container name, the Docker network, the spool mounts, and the proxy environment. The spool uses in/, out/, batch.json, an end marker, and one <task-id>.json file per task in each direction. We decide whether these definition and spool names stay, because webmoat and the container entrypoint must agree on every name before any task runs.

Decision: the spool names in/, out/, batch.json, end, and one <task-id>.json file per task in each direction stand. The container name is webmoat-container, the network name is webmoat-net, and the definition carries the image by digest. Any local image tag is settled in the phase 3 build.

### 1.9 Fixed ports that belong to the layout

The web-agent MCP listener uses a fixed port from its config, 8898 in the specification example. The webmoat egress listener uses its bind and advertise values, with port 8899 in the specification example. The control endpoints use port 0 and carry their assigned port in endpoint.json. We decide the fixed port allocation here as layout, and we settle the config validation ranges for the ports in steps 4 and 5.

Decision: the gatehouse MCP port is 8898 and the webmoat egress port is 8899, each as a config value. The control endpoints use port 0. The container internal service ports stay as spec 04 defines them. Owner note recorded: the ports live in operator config and can always be changed later in a personal install.

### 1.10 Deploy shape, binary placement, and version form

The specifications speak of an installer but do not settle whether deploy is a separate installer binary or an install subcommand on each binary. The specifications also show each binary installed beside its root files, keep a previous copy on replacement, and print version 0.1.0 in the status rows. We decide the deploy shape, the on-disk placement of each executable, who writes the config, the definitions, and the managed marker, and the version form, because the screen crate isolation argument in BUILD-PLAN.md depends on the deploy shape.

Deferred clearly, by owner decision: a fancy human-facing CLI for basic operator actions on the web stack and the pod or container settings is a fun project for when the repository is finished, in the manner of the advanced container config options the owner notes in ntfy, even where those options are not the default on the owner's systems. It is not now, and no CLI option is woven into the deploy shape or process shape decisions in this phase. When the repository is finished, the CLI configures host-local operator settings only, writes secret references and never secret values, and does not turn bridged and standalone into a runtime switch.

Agreed future work: an install and deploy manual for agents in the README and docs. An agent follows the manual with the owner in a back-and-forth questioning exchange, scans the environment first, and only then runs install and deploy steps in order with dry runs and status checks. The manual is drafted after deploy shape in this item and process shape in step 3 are settled, so its paths, commands, and checks match the finished layout. The first layout question in the manual is the install mode: bridged under the bridge in this machine domain, as in the owner's case, or standalone with no bridge, which the owner may prefer for a direct install.
The owner's bridged case is an example in the manual, never the assumed answer for another user.

Decision: there is no separate deploy binary in version 0.1.0. Each binary carries installer subcommands that write its own root. The webmoat installer writes the webmoat config, keys/, spool/, bridge/webmoat.json, and bridge/webmoat-container.json. The gatehouse installer writes the gatehouse config and bridge/gatehouse.json. Each installer writes its own managed marker under --no-autostart, places its executable in its root folder, and keeps the previous copy on replacement. One workspace version, 0.1.0, is printed by both binaries and carried in the MCP serverInfo.

Step 1 status: all ten items are decided and integrated into the specifications, the agent notes, and the map, with the wording sweep, verified by the docs check and by grep proofs over tracked text. After integration, a message for the bridge agent is drafted in chat, listing the bridge-side renames for gatehouse and the definition, and it is left for the owner to pass on. Bridge side is done: commit 98783e1 in foton-bridge applies the gatehouse rename with zero occurrences of the old name in tracked files and every semantic rule unchanged, verified read-only from this repo.
The bridge judgment call is accepted: the container name webmoat-container stands in the remove, stop, repair, probe, and state argv targets and the network name webmoat-net stands in the start argv prose, because the definition carries the full argv that the bridge runs unchanged, so the names are definition contents and not record-only notes. No message is sent to the ntfy agent. A search of the ntfy repo found no web-agent reference and one cross-project line naming no binary, so the gatehouse rename breaks nothing there, and the owner avoids the noise. No file in the bridge repo or the ntfy repo is edited from this repo.

## Step 2: Workspace and technology choices

### 2.1 Crate layout and names

Decision: one Cargo workspace at the repository root, with the workspace files only at the root and every crate nested in its own folder under crates/ or bins/. No source files sit loose in the repository root. Shared library crates with no executables are webstack-core, webstack-control, webstack-types, and webstack-definition. The screen crate is webmoat-screen. Webmoat feature crates are webmoat-intake, webmoat-queue, webmoat-spool, webmoat-egress, webmoat-runner, webmoat-bridge, and webmoat-model. Gatehouse feature crates are gatehouse-tokens, gatehouse-tasks, gatehouse-forward, and gatehouse-mcp.
Two thin binary crates under bins/ produce the only installed executables, webmoat and gatehouse.

### 2.2 Async runtime

Decision: Tokio with the multi-thread runtime, using only the net, time, sync, io-util, signal, and fs features. Both binaries and the stdio shim use the same runtime.

### 2.3 HTTP and JSON

Decision: axum on hyper serves HTTP in gatehouse and webmoat, for the MCP listener, both control endpoints, and the webmoat task routes. The webmoat egress listener uses raw Tokio TCP for CONNECT tunnels. Reqwest with rustls serves every HTTP client call: gatehouse to webmoat over loopback, webmoat to the model provider over HTTPS, and CLI calls to control endpoints. Serde and serde_json carry all JSON. Exact methods, paths, headers, and body caps stay hand-checked in our handlers.

### 2.4 MCP implementation

Decision: gatehouse-mcp uses the official rmcp SDK, streamable HTTP server transport in stateless JSON response mode at /mcp. Bearer token check, body cap, and rate limits run in middleware before the SDK handler, and the handler holds ask and result logic over gatehouse-tasks. The stdio shim stays a hand-written newline JSON-RPC proxy to the gatehouse HTTP listener. Spec 03 section 6 is amended in step 4 only where SDK protocol negotiation differs, proven by interop tests against agent clients. Tool names ask and result and their schemas do not change.

### 2.5 Screen stack

Decision: webmoat-screen parses rendered HTML with scraper on html5ever. Unicode normalization uses unicode-normalization for the NFKC and marks-removed derived copies. Case folding, script and mark properties, default-ignorable ranges, and the confusable skeleton table are generated tables checked into webmoat-screen from one pinned Unicode version. Pattern matching uses the regex crate, one compiled set per rule class, with multi-slot word windows and equality comparisons in code. No backtracking regex crate is used in the screen crate.

### 2.6 Model adapter

Decision: webmoat-model owns one OpenAI-compatible chat completions client over reqwest with rustls, covering request build, timeout, response cap, JSON parse to answer and quotes, and typed errors carrying no key and no body. The one-retry policy and quotation verification stay in webmoat record code, which holds the screened packet. No provider SDK is used. The model key is resolved by webmoat at load and reload from its secret reference and handed to the adapter in memory only.

### 2.7 Common small pieces

Decision: the log line format and 5 MiB rotation are a hand-rolled writer in webstack-core. OS randomness comes from getrandom. UTC millisecond timestamps and civil date conversion are hand-rolled in webstack-core from system time, with unit tests. No other shared dependencies are added without a step 2 amendment recorded here.

Step 2 status: all seven items are decided and integrated into the build plan, agent notes, specifications, and map. Bridge side pasteback records step 2 noted with no contract change and no action taken there. Bridge lane, bridge:web suffix, and all bridge rules are unchanged there. Opens carried forward on the bridge side are the TTL number behind <gatehouse-ttl-ms>, webmoat and gatehouse start order on the first web ask, gate form and client identity, and the hash JSON field pin. The bridge alignment check of the spec 02 definitions stays queued until the settled step 3 common-process-shape text lands here.

## Step 3: Common process shape for both binaries

### 3.1 Installer subcommands and copy rules

Decision: each binary carries its own installer and checks only its own executable. Install refuses before any change when its own executable beside the installer is missing or unreadable. It stops a live instance before replacing the executable, accepting stop exits 0, 1 and 3. It copies the executable into its root only when the bytes differ, keeps the outgoing image as the canonical previous copy, or as .previous.N for N from 2 to 9 when a running image holds the name, and restores the backup on a failed copy.
It creates its working directories, writes config.json only when absent, rewrites its bridge definitions on every install, and validates the written config with the same validation as check. Webmoat creates spool/in, spool/out and keys, and never creates a key file. Gatehouse creates tokens, does not create tokens.json or tasks.json, and writes forward.webmoatEndpoint as the absolute resolved webmoat endpoint.json path. Plain install registers the ensure startup entries and starts the instance through ensure. Install --no-autostart removes the startup entries, writes the managed marker, stops a live instance and starts none.
The --dry-run flag prints the plan and changes nothing, and runs no stop and no start. Remove stops the instance, deletes the startup entries that name its root, deletes the executable and its previous copies, and keeps every other file in the root. A previous copy held by a running process is reported as kept and does not fail the remove. Install and remove exit 0 on success, 2 when refused or a file operation fails, and 4 when a platform command fails. On Windows the installer sets WEBMOAT_HOME or GATEHOUSE_HOME only when unset and warns when the variable names another root. On Linux the installer never sets the variable.

### 3.2 Root

Decision: one root per binary from step 1 stands. Resolution is the environment variable, else the platform default, with no fallback to the executable directory on Linux. Install creates the root. Run, status and ensure never create it. A missing config fails run with exit 2 before the lock is attempted. An explicit --config path makes its parent directory the root for that invocation. On Windows a root outside LOCALAPPDATA is reported by status and warned by check in both binaries. On Unix the installer creates the root with mode 0700.

### 3.3 Lock

Decision: the lock form in specs 02 and 03 stands with no change. The lock is created with create_new before the endpoint exists, carries v, pid, started, phase and exe, and is rewritten by temp sibling and rename. A live pid with a matching canonical exe exits 4 and logs the pid. A dead pid or another image is replaced once. An unreadable lock fails closed with exit 4. The lock is removed on clean exit only by its own pid. The bridge reads it for readiness with the 30 second started tolerance. The file names webmoat.lock and gatehouse.lock stand.

### 3.4 Endpoint

Decision: the control endpoint form in specs 02 and 03 stands. One shared endpoint.json shape carries pid, port, per-process token and started, bound on 127.0.0.1 port 0, fresh token per process, mode 0600, replaced atomically and removed on clean exit. The CLI re-reads it once on a 401 and retries once. The bridge never reads the token. A stale endpoint file is accepted only when its pid is alive and the request is answered. Routes and body caps stay per binary, because webmoat serves task routes on the same listener and gatehouse serves control routes only.

### 3.5 Strict config

Decision: the strict config rules in specs 02 and 03 stand. Version 1 is required, unknown fields and missing required fields fail, the document cap is 8 MiB, and check names the field. Missing or invalid config exits run with 2. Neither binary rewrites config.json. The generic reload rule stands: validate fully first, a failure keeps the old values, and structural changes return restart_required and apply nothing. The per-field restart lists stay in specs 02 and 03 for steps 4 and 5.

### 3.6 Status rows

Decision: plain status keeps the fixed rows in spec 02 section 11 and spec 03 section 10, always exits 0, bound at 1800 ms, composed from files and the JSON snapshot, with no --json flag on plain status. The config row reads ok, missing, or invalid with the field name. The lock row reads alive with its phase when live, absent when stopped, or stale with the pid when the pid is dead or holds another exe. The result row reads ok only when every row resolved, and incomplete otherwise. Exit stays 0 in all three cases.

### 3.7 Stop

Decision: the stop CLI table in both specs stands: exit 0 stopped, 1 still running, 3 no instance, 4 failed request, with a 10 second wait and the bridge mapping unchanged. Before posting, the CLI verifies that the endpoint pid equals the lock pid and that the lock exe matches this binary in its root. A mismatch or a dead pid is exit 3, sends nothing and kills nothing. SIGTERM and Ctrl+C run the same stop sequence as /v1/stop in both binaries.

### 3.8 Ensure

Decision: the ensure lines, 60 second lock wait, detached start and exit 1 naming the log stand as written. Plain install registers startup entries that run ensure only, never run directly, one set per binary. On Windows one task named webmoat-startup or gatehouse-startup carries a logon trigger and a five-minute repeat trigger, with the interactive token, least privilege, IgnoreNew, StartWhenAvailable, a ten minute limit and no console window. On Linux a oneshot user unit named webmoat-startup.service or gatehouse-startup.service wanted by default.target runs ensure, and a timer named webmoat-ensure.timer or gatehouse-ensure.timer with its service runs ensure every five minutes.
When no systemd user session answers, install writes no unit, warns that there is no autostart, and still installs and starts once. Entry names are global per binary, so installing a second root rewrites the entries to that root. An OS service unit running run directly is an operator choice outside the installer. Never run both.

### 3.9 Managed marker

Decision: the managed marker rules in both specs stand. Presence of webmoat-managed.json or gatehouse-managed.json is the whole test for ensure. The content is exactly {"version":1,"mode":"managed"} and only the installer writes or deletes it. Install --no-autostart writes it, removes the startup entries, stops a live instance and starts none. Plain install deletes it, restores the startup entries and starts through ensure. The bridge never reads it. Corrupt marker content still prints managed.

### 3.10 Log

Decision: the log rules from step 2 and both specs stand: hand-rolled writer in webstack-core, UTC timestamp, level, message and key=value fields, 5 MiB default rotation to one .1 copy, a write failure never stops the process or a task, a logging.maxBytes change needs a restart, and the ensure child logs keep 1 MiB rotation in logs. Run writes to the log file only and writes nothing to stdout or stderr.

### 3.11 Exit codes

Decision: the run exit table in both specs stands: 0 clean stop, 2 config or usage, 3 startup failure, 4 lock held. Install and remove exit 0 on success, 2 when refused or a file operation fails, and 4 when a platform command fails. An unknown subcommand, an unknown flag, or a bad argument on any verb exits 2 and prints one usage line to stderr. The version verb prints the binary name and 0.1.0 and exits 0 in both binaries.

Step 3 status: all eleven items are decided and integrated into specs 01, 02 and 03, the agent notes, the build plan and the map. The bridge alignment check of the spec 02 definitions, queued at the end of step 2 until the settled step 3 text lands, is unblocked by this integration.

## Step 4: The gatehouse contract

### 4.1 MCP messages

Decision: spec 03 section 6 message form stands. POST /mcp only, stateless, JSON responses, no session authority, GET and DELETE return 405, notifications get 202 with no body. Tools ask and result keep the section 6 schemas unchanged. initialize, ping, tools/list and tools/call stand as tabled, with unknown method -32601, bad params -32602, and parse error -32700. A record outcome such as answered, refused_screen, host_denied, busy or failed is a successful tool result. Only transport, admission and lookup failures are tool errors, with codes invalid, busy, host_denied, not_found, lost, unavailable and internal.
The one allowed amendment is rmcp protocol negotiation where it differs, proven by interop tests in phase 2, with tool names and schemas unchanged.

### 4.2 MCP entry rules

Decision: every POST needs a bearer token. Missing, malformed, unknown or revoked gets 401 with WWW-Authenticate Bearer and no detail. The hash compare is constant time and yields the client id. Auth, the 32 KiB body cap default and the rate limits run before the SDK handler and before JSON-RPC parsing. Per client limits are 4 in flight and 60 requests per minute, plus 64 connections overall. Over a limit is 429 with Retry-After 1, or a refused connection above the cap. One JSON-RPC object per body, no batch, 64 KiB response cap. Timeouts are 10 s read, askWaitMs plus 5 s for ask, and 10 s for other calls. Gatehouse terminates no TLS and sets no CORS headers.
The bind defaults to loopback, and an operator may set 0.0.0.0 behind a private link or a TLS terminator.

### 4.3 Token store

Decision: spec 03 section 5 store form stands. One active token per client. Token is gh_ plus 32 lowercase hex from OS randomness, 128 bits. Hash is SHA-256 over the 16 salt bytes followed by the UTF-8 token string, hex, compared in constant time. Entries carry client, label, prefix, salt, hash, createdAt and lastUsedAt. The store is 0600 on Unix and owner-only under the root ACL on Windows, written through a temp sibling and a rename. Unknown fields and duplicate client ids fail the load. lastUsedAt is updated in memory and flushed at most once per minute and on stop. A missing store starts empty and refuses every token until the first mint.
An invalid store or a store that is not owner-only on Unix fails the start with exit 3.

### 4.4 Token CLI

Decision: the section 5 token table stands. mint refuses an existing client with exit 4 conflict. rotate replaces token and salt and the old token fails at the next request. revoke deletes the entry and deletes the shim file when the client is the shim client. list prints client, label, prefix, created and last used, never a token, with --json allowed. status prints store path and mode, entries, shim state present, missing or stale, and result ok or incomplete, exiting 0 or 3. --dry-run prints the plan, writes nothing and prints no token. --out writes the raw token 0600 through a temp sibling and a rename and prints only path and prefix.
After a successful store write the CLI tries one reload of a running gatehouse, prints reload: skipped when none runs, and prints FAIL reload on failure while the store write stands. The raw token is never accepted as a CLI argument or read from the environment by the CLI. Token verb exits stay 0, 2, 3 and 4. Shim provisioning is mint or rotate for the shim client with --out to the shim file. Gatehouse does not read webmoat clients map. A token whose client webmoat does not know gets 403 unknown_client at the first task, mapped to internal with metadata lost reason auth, and logged as a configuration mismatch.

### 4.5 Gatehouse config block

Decision: the section 4 config block stands with no new v1 fields: mcp bind, port 8898 and limits, forward.webmoatEndpoint required, task askWaitMs, pollMs, deadlineMs, bodyBytes, answerTokens, maxUrls and maxQueryChars, tokens file, shimClient and shimFile, records file and maxRecords, results retentionMs and maxRecords, and logging. Reload applies task, results and the token store. Changes to mcp, forward, records.file and logging return restart_required and apply nothing. The section 4 cross-checks stand, including a missing shim file and a missing token store reporting without stopping gatehouse. The configured defaults stand as initial values to measure in phase 2.

### 4.6 Forward client and task flow

Decision: spec 03 section 7 stands with one seam stated plainly here. Gatehouse validates ask shape and caps only. URL normalization and host rejection are webmoat intake rules settled in step 5, so the gatehouse envelope carries urls as supplied. Gatehouse mints the task id as 16 lowercase hex collision-checked against task metadata, builds the envelope with client from the token, budget from task.bodyBytes and task.answerTokens, deadline from task.deadlineMs, schema record-v1 and createdAt, persists queued, then submits with a 5000 ms timeout. On 202 it polls every task.pollMs up to task.askWaitMs. A done record is fetched, cached, consumed and returned.
Wait expiry returns the task id with state running, and the background poll keeps fetching until done, lost, or the task deadline plus 5000 ms passes. The forward client reads only pid and port from webmoat endpoint.json in both modes, uses 5000 ms submit and 2000 ms get and cancel timeouts, retries once after re-reading the endpoint file on a refused connection or pid mismatch, sends no host list and no control token, and never calls the bridge or a container runtime.
The admission mapping table in section 7 stands: 400 is internal with lost forward as a contract error, 403 host_denied is a tool error with done metadata and no record, 403 unknown_client and 401 are internal with lost auth, 429 is busy with retryAfterMs and done metadata, and 5xx, refusal or timeout is unavailable with lost forward. There is no cancel tool. Cancel stays operator-only through the control endpoint and CLI as section 7 states.

### 4.7 Task records and result cache

Decision: spec 03 section 8 stands. tasks.json holds metadata only: task id, client, state, outcome, reason, created, updated, cancelRequested and read. No query, URL, answer, quotation, warning, source or page text enters tasks.json or a log. The cap is records.maxRecords, default 1000, with the oldest by createdAt dropped on overflow. Writes are atomic through a temp sibling and a rename, and a write failure logs, keeps the in-memory map and retries on the next write. At start, queued and running records and done records with read false become lost with reason restart. Done records with read true stay.
The result cache is memory only, default 512 records retained 300000 ms after fetch, oldest evicted first. Evicting an unread record marks it lost with reason retention. A record is consumed by the first successful ask or result that returns it. A second read is not_found with reason consumed. Unknown ids and ids owned by another client are not_found with no detail.

### 4.8 Quotas

Decision: gatehouse owns transport limits only, from item 4.2. Task queue quotas stay webmoat per-client values keyed by the client id gatehouse supplies, and gatehouse does not duplicate them. Gatehouse holds no daily quota in v1. A future daily quota belongs in webmoat client config with the host list.

### 4.9 Stdio shim

Decision: spec 03 section 11 stands with one change from its current text. The shim is spawned per client directory, holds no state and no lock, resolves the root like run including the step 3 --config parent rule, and proxies newline-delimited JSON-RPC to POST /mcp on loopback with the shim token. A 0.0.0.0 mcp bind is reached on 127.0.0.1. HTTP timeout is task.askWaitMs plus 10 s for ask and 10 s for other calls. Stdout carries protocol messages only, a notification 202 writes nothing, and errors are one FAIL line on stderr. Missing config or shim token exits 3, and a refused connection or a 401 exits 1. The shim writes no file and logs no token.
The change: the config and the shim token file are re-read on every tools/call, following the ntfy shim behaviour, instead of once at start as section 11 states now. A rotated shim token therefore applies without restarting the client shim. This supersedes the read-at-start sentence in section 11. The section 12 log field lists stand unchanged.

Step 4 status: all nine items are decided and integrated into spec 03, the agent notes, the build plan and the changelog. The map shim and gatehouse labels already match this contract, so no map text changes. Two stale gatehouse-name occurrences in BUILD-PLAN phase 2 were corrected in this pass. Step 3 text landing already unblocked the bridge alignment check of the spec 02 definitions, and the step 4 text now lands on the gatehouse side of that same loopback seam. No message was sent to the bridge or to ntfy this session.

## Step 5: The webmoat contract

### 5.1 Webmoat config block and reload

Decision: spec 02 section 3 stands with no new v1 fields: spool, egress, queue, clients, batch, task, model, container and logging. Reload applies host lists, per-client `pendingMax`, `queue.maxPending`, `batch` and `task` caps at the next batch boundary, and model endpoint, name, key and timeouts at the next task. Changes to spool, egress bind, advertise and allowedSources, container or logging return `restart_required` and apply nothing, and a validation failure keeps the old values. The section 3 cross-checks stand, including the container definition checks and `batch.maxMs` plus 60000 at most `maxLifetimeMs`. Configured defaults are initial values to measure in phase 2.

### 5.2 Task intake and envelope validation

Decision: the spec 02 section 5 field table and admission order stand. Webmoat validates every field: out-of-range budget and deadline numbers clamp into the table ranges, a missing engine takes chromium, and a wrong type, a missing required field, an unknown field or a non-enum engine is 400 `invalid`. A repeated task id is idempotent only when its canonical body, the normalized and clamped envelope, equals the first; a different canonical body is 409 `conflict`. The wide task id pattern stands for direct loopback callers, and the gatehouse 16 lowercase hex mint from item 4.6 sits inside it.
Task routes stay unauthenticated loopback same-user for v1 with no service token, recorded as an open security decision. Read and cancel semantics in section 5 stand.

### 5.3 URL normalization and host rejection

Decision: webmoat alone normalizes, closing the seam left in item 4.6. Lowercase scheme and host, strip a default port and the fragment, convert an IDN host to punycode, reject userinfo; a non-http(s) scheme and an empty urls list are 400 `invalid`. A `*.suffix` client entry matches subdomains only, never the apex. The normalized URLs are what the spool files, provenance and record sources carry, while gatehouse passes urls as supplied. A denied host at intake is 403 `host_denied` with `deniedHosts`, nothing queued and no record. A fetched page whose final URL or redirect host is off the client's list completes later as a `host_denied` record with reason `final_url`.

### 5.4 Queue and batch formation

Decision: spec 02 section 5 queue and fairness rules stand. One queue with one FIFO lane per client, served round-robin starting after the lane last served. A batch takes up to `batch.maxTasks` consecutive tasks from one lane only, serial with one task in flight at a time, and never mixes clients. A task whose `deadlineAt` passes while queued completes `expired` with reason `queued_deadline`. `pendingMax` 16 and `queue.maxPending` 64 stand as initial values to measure in phase 2. Completed records live in memory only, at most 512 and 300000 ms, and a restart drops the queue and every record.

### 5.5 Spool writes and caps

Decision: spec 02 section 7 stands. Files are written before the container starts: sweep `in/` and `out/`, write `batch.json` and one task file per selected task atomically in execution order, and only then demand or start the container. Both sides write `.part` then rename, and webmoat ignores and deletes any `.part` it finds. Caps stand: request file 32 KiB, batch file 1 KiB, result file `spool.perFileBytes` at 16 MiB default, body `budget.bodyBytes`. Task file fields stand with no client id, host list, key or token amounts, and the batch tag stays a per-batch selector that is never logged. The spool is swept on start and at batch end.
The result example gains `fetchedAt`, which spec 04 already writes.

### 5.6 Multi-page spool result

Decision: the section 7 result envelope is amended, because a task carries 1 to 5 URLs and the current envelope holds one page. The result file keeps `v`, `taskId` and `engine` and carries `pages`, one entry per requested URL in spool order, each entry with status, finalUrl, redirects, statusCode, contentType, charset, bytes, truncated, body, hidden, fetchedAt and error. The entrypoint fetches the URLs serially and writes the one result file atomically when the task finishes. A per-page error drops that page from the packet, sets `partial: true`, and the other pages proceed.
When every page fails, the task completes `failed` with the first page error code as its reason (timeout, nav, blocked, engine, oversize), except expired pages, which give `expired` with reason `task_deadline`. A result file over `perFileBytes` at webmoat read still fails the whole task `failed` with reason `oversize`. The spec 04 entrypoint fetch-loop wording follows in step 6.

### 5.7 Egress listener and destination policy

Decision: spec 02 section 8 stands wholesale. A source outside `egress.allowedSources` is closed with no response. Only ports 80 and 443 and the http and https schemes pass, by CONNECT or absolute-form. A missing or wrong batch tag gets 407, the tag is compared in constant time against the active batch, and every request is denied when no batch is active. The requested host is normalized and matched against the active batch client's list only.
The host is resolved on the host and refused when any resolved address is loopback, private, link-local, CGNAT, multicast, unspecified or one of the host's own interface addresses; webmoat connects only to the vetted address and never resolves a second time. Limits stand at 64 tunnels, 10 s connect, 60 s idle and 16 MiB per tunnel, closed at batch end. The log line carries host, port, result and byte counts only, and the listener never reads a page body and never intercepts TLS.

### 5.8 Screen seam

Decision: spec 02 section 9 stands as the screen seam. Screening is deterministic code in `webmoat-screen` per item 2.5: validate, strip, separate hidden text, remove format characters, normalize, extract links, then apply S1 to S11 over visible text, derived scan copies and structural and link surfaces, with hidden text scanned only for S7. High refuses the task `refused_screen` with no answer and no quotations, medium attaches a warning whose internal spans drive quotation dropping in item 5.10, and low warns. Warnings carry rule, class, severity, count and sources, never matched text.
The validate stage outcomes stand: off-list final URL is `host_denied` with reason `final_url`, unsupported content type is `failed` with reason `unsupported_type`, and a malformed field is `failed` with reason `spool`. An internal screen error is `failed` with reason `screen`, and unscreened text never goes onward. Severities stay the v1 proposal until the phase 4 fixture baseline tunes them.

### 5.9 Packet assembly and model call

Decision: spec 02 section 10 packet and model call rules stand. The packet lives in memory only and is never returned to gatehouse and never written to a log or the spool. Sources come from the ok pages with provenance attached by code, the input is capped at `model.maxInputChars` allocated across sources, and the model sees visible text only: no hidden text, no warnings, no URLs, no client id and no task id. Item 2.6 stands: `webmoat-model` owns request build, timeout, response cap and JSON parse to answer and quotes, while the one-retry policy, temperature 0 and the smaller of `budget.answerTokens` and `model.maxOutputTokens` stay in webmoat record code.
A missing key completes the task `failed` with reason `no_model_key`, and the key is held in memory only.

### 5.10 Quotation verification and process warnings

Decision: spec 02 section 10 quotation rules stand. A quote is accepted only when its text appears in the named source visible text after whitespace normalization, and a quote is never taken from hidden text. Not-found quotes and quotes overlapping a medium-severity span are dropped and counted, then deduplicated and capped at 5 quotes of 400 characters, mapped to source URLs. An answer with no verified quotation is kept with `partial: true`, and an empty answer or unparsable output after the retry is `failed` with reason `model_output`.
One amendment: the process warnings `unquoted`, `source_truncated` and `source_dropped` join `warnings` as code-shaped entries `{code, sources}` beside the screen warnings, all under the 32 entry cap. Gatehouse passes the record through unchanged, so no gatehouse change follows.

### 5.11 Record-v1 outcomes and caps

Decision: the record-v1 shape, caps table and outcome table in spec 02 section 10 stand, with the item 5.6 amendment adding timeout, nav and blocked to the `failed` reasons. Admission refusals create no record: 400 `invalid`, intake 403 `host_denied`, 403 `unknown_client`, and 429 `client_pending` or `queue_full` are error envelopes only. A refused bridged demand arrives instead as a done `busy` record. Gatehouse maps these codes to its MCP result and does not re-screen and does not apply a host list.

### 5.12 Standalone container lifecycle

Decision: the spec 02 section 6 standalone lifecycle stands. The same declared definition, states, caps and files-before-start serve both modes, and webmoat runs only the declared start argv and never composes a runtime command. Probe and state poll every 500 ms with `healthy` expected within 15000 ms. The end sequence stands: write `in/end`, poll state up to 10 s for `exited` with its code, run remove, and a miss runs stop and records forced. The 15 minute lifetime timer and the 10 minute batch cap stand with reasons `lifetime` and `batch_cap`.
A task with no result may be retried once on a fresh container when its deadline has not passed and the end was not a lifetime expiry, and a second failure is final. A container end is never `failed`, which stays reserved for start and readiness failure before a batch. The bridged demand, release, status poll and repair-once mapping stays step 7.

Step 5 status: all twelve items are decided and integrated into spec 02, the agent notes, the build plan and the changelog. The map result-file and record labels are generic and already match this contract, so no map text changes. The spec 04 entrypoint fetch-loop wording follows in step 6, and the bridged lifecycle mapping stays step 7. Two present-tense stale old-name lines in this document, the settled basis chain and discussion order item 4, are corrected to gatehouse in this pass; the step 1 item texts keep the old name as decision history. No message was sent to the bridge or to ntfy this session.

## Step 6: The container interface and image

Superseded note added 2026-12-12 (decisions below unchanged): Phase 3 trimming superseded the full-service parts of 6.1, 6.2, 6.4, 6.5 and 6.10 - no Firecrawl API, worker, PostgreSQL, RabbitMQ or Redis; both Playwright services are called direct on ports 3000 and 3001 and the healthcheck checks those two ports only. The `--host-resolver-rules` clause in 6.9 is superseded (no such rule; the image carries no resolver config, the runtime `resolv.conf` lists `127.0.0.1` from `--dns 127.0.0.1`, and the proxy context completes the isolation). Direct-route handling is now proxy-only configuration on a regular container network (see spec 02 section 8), not an internal-network route lock.
The `rootless` and `user mapping` wording in 6.9 is superseded: the image creates a dedicated non-root user `webmoat` (uid 10001) for the entrypoint, init-proxy and both Playwright services, with the s6-overlay init and supervisor staying root to drop privileges and both browser sandboxes enabled (`--cap-drop ALL` with only SETUID, SETGID and KILL returned; spec 04). The build-time smoke in 6.11 is the container smoke run after the build, not a build stage.

### 6.1 Image and pins

Decision: the spec 04 image table stands: Ubuntu 26.04 by digest, Firecrawl v2.11.162 built from release source, Node.js 22 LTS pinned patch, pinned pnpm, Playwright 1.58.1, pinned portable ungoogled Chromium at `CHROMIUM_PATH`, Playwright's Firefox build, Redis 7.4, RabbitMQ 4.0, PostgreSQL 17, s6-overlay 3.2.1.0 and pinned cheerio, with exact patch versions and checksums in `build.lock` and the build failing on any missing pin. Owner query recorded: no Python needed? Answered and decided: no Python runs in the image at runtime, because the Firecrawl API, worker, Playwright service and entrypoint are Node.js and the rest are packaged binaries.
A build stage may use python3 only to compile a pinned native Node module when the phase 3 build shows one needs it; build tooling does not ship in the runtime image, and a proven runtime Python need would be a spec change with evidence. The `build.lock` format lands with the phase 3 build; this step fixes the pin list.

### 6.2 Services and start order

Decision: the spec 04 service table and s6 start order stand: `init-proxy` runs once and exits, then PostgreSQL, RabbitMQ and Redis, both Playwright services, the Firecrawl API and worker, then the entrypoint. The Playwright service is patched only at the launch call: `BROWSER=chromium` launches `CHROMIUM_PATH` through the launcher's `executablePath` mapping, and `BROWSER=firefox` launches Playwright's own Firefox build, which a stock Firefox cannot replace.
Whether the synchronous entrypoint path can drop the API, worker, PostgreSQL, RabbitMQ and Redis stays a phase 3 measurement, not a step 6 guess, and any trimming lands later as a spec 04 change with the healthcheck port list updated to match.

### 6.3 init-proxy and the proxy environment

Decision: `init-proxy` reads `in/batch.json` for the batch tag and writes `/run/proxy.env` on tmpfs before the Playwright services start and read it. `PROXY_SERVER` is read from the container environment the definition carries, which is the advertised egress host and port cross-checked in spec 02 section 3; `init-proxy` adds `PROXY_USERNAME=batch` and `PROXY_PASSWORD` from the tag. A missing `batch.json` after 15 s is exit 3, as written. The tag stays readable in the spool by design and is never logged.

### 6.4 Entrypoint waits and task reading

Decision: the entrypoint waits for the Firecrawl API and both Playwright services to answer on their ports, with no entrypoint-side bound added: the definition's 15 s readiness probe governs, and the owner releases and removes the container on timeout. It then reads tasks in batch order from the spool files, checking each task's `deadlineAt` before its first fetch and again before each URL fetch. The spec 02 bound stands beside it: `in/batch.json` missing after 10 s is exit 3.

### 6.5 Fetch loop per URL

Decision: for each task the entrypoint fetches the URLs serially, one scrape call per URL, and each call runs in a fresh browser context, so cookies and storage from one page never carry into the next page of the same task; this amends the spec 02 section 7 wording from a fresh context per task to a fresh context per fetch. Chromium calls `POST http://127.0.0.1:3002/v2/scrape` on the Firecrawl API, which points at the Chromium Playwright instance, and Firefox calls `POST http://127.0.0.1:3001/scrape` on the Firefox Playwright service directly, because the API has no Firefox upstream.
The scrape body stands as written in spec 04: html format, `onlyMainContent` false, `waitFor` 1000, timeout at most 30000 ms and at most the task's remaining time. Scripts run with no per-task switch.

### 6.6 Per-page result mapping

Decision: each fetch maps to one step 5 `pages` entry. `body` is the returned HTML string with charset recorded as utf-8 because the browser already decoded the response, `finalUrl` and `statusCode` come from Firecrawl metadata, `bytes` is the HTML byte count, `fetchedAt` is the fetch time, and hidden text is extracted from the HTML with cheerio into `hidden`. `redirects` holds the one final URL Firecrawl reports, since Firecrawl does not return the chain; the full redirect chain stays unavailable in v1 and the screen's redirect-host check runs on that one URL.

### 6.7 Caps and errors per page

Decision: `budget.bodyBytes` applies per page: a body over the cap is that page's `oversize` error entry. `batch.json` gains `perFileBytes` from webmoat's spool config, and the entrypoint keeps a running size estimate over the `pages` entries (body bytes plus a per-page allowance) at or under it; a page that would cross it becomes an `oversize` entry with its body dropped, and later pages are still tried. Webmoat's read-side file rejection stays as the backstop.
The error mapping stands per page: Firecrawl timeout to `timeout`, refused or blocked main frame to `blocked`, browser launch failure to `engine`, any other response failure to `nav`, deadline passed before fetch to `expired` with no fetch made, and a subresource denial logged without failing the page.

### 6.8 Result write and batch end

Decision: the entrypoint writes the one result file per task atomically (`.part` then rename in `out/`) when the task's pages finish, updates `/run/webmoat/heartbeat` on tmpfs every 2 s from an independent timer that runs through idle waits and in-flight fetches alike, and never deletes request or result files. When `in/end` appears and no task is pending it stops the services and exits 0.

### 6.9 Network, mounts and isolation

Decision: services bind `127.0.0.1` inside the container and nothing is published. There is no resolver and no nameserver: `/etc/resolv.conf` lists none, Chromium launches with `--host-resolver-rules` mapping every name to NOTFOUND and DNS over HTTPS disabled, and Firefox runs with the proxy set for every protocol and an empty no-proxy list, as spec 01 states. Direct 80 and 443 drops are a property of the definition's network, not firewall rules the image installs, and the phase 5 egress smoke proves them. Mounts stand: spool `in/` read-only and `out/` writable, nothing else from the host.
The spec 01 runtime isolation flags (rootless, all capabilities dropped, `no-new-privileges`, read-only root filesystem with tmpfs for service data and browser profiles) are carried by the definition's start argv in both modes; user mapping is definition content proved at the phase 3 build, where webmoat must be able to read and delete results and the container must not be able to write `in/`.

### 6.10 Readiness and healthcheck

Decision: the timings stand: interval 5 s, timeout 2 s, start period 10 s, retries 3, against the definition's 15000 ms `readyTimeoutMs`. The check exits 0 only when the heartbeat is at most 15 s old, `/spool/in` exists and is readable, and TCP connects succeed to 5432, 5672, 6379, 3000, 3001 and 3002; it never renders a page. Phase 3 must prove the container reaches `healthy` inside the 15 s ready timeout on the target hardware; if it does not, the start period and the ready timeout change together as a spec change, not by tuning one alone.

### 6.11 Build

Decision: the spec 04 build steps stand: digest-pinned Ubuntu base, dated apt snapshot, checksum-pinned downloads for every part, `--source-date-epoch` and `--rewrite-timestamp`, detached build with logs, and two builds producing one digest as the phase 3 evidence. Any local image tag is settled in phase 3, already recorded in step 1. The build-time smoke test renders a local page on each engine, writes one PNG per engine compared against a size threshold, checks the spool result and the health status, and fails the build on any miss.

### 6.12 Verification

Decision: the spec 04 verification list stands, extended by the step 5 loop: a multi-URL task writes one `pages` entry per URL, a blocked page does not fail the task's other pages, `init-proxy` writes the batch tag before the Playwright services start, the healthcheck fails on a stale heartbeat, and the container reaches no host except through webmoat's listener. These checks run in the phase 5 spool and egress smokes against the built image.

Step 6 status: all twelve items are decided and integrated into spec 04, the spec 02 section 7 batch file and entrypoint lines, the spec 01 entrypoint and result-envelope lines, the agent notes, the build plan and the changelog. The map container labels are generic and carry no port, healthcheck or PNG specifics, so no map text changes. Service trimming, digest reproducibility and reaching `healthy` inside the 15 s ready timeout stay phase 3 measurements.

Bridge alignment pasteback: a message covering steps 3 to 6 was drafted in chat and passed by the owner to the bridge agent after step 6. Bridge side answered at commit 8cd1e84 (master, local there): the alignment check queued since step 3 is done, and the definitions match the step 3 forms and the step 4 to 6 seams after three bridge-side corrections (gatehouse observe log path in spec 02, ensure-only standalone startup entries per binary stated in spec 06 with bridged run never invoking ensure and no marker read, and container argv lists in specs 02 and 06 now carrying the runtime isolation flags and nothing else from the host).
Definitions add on an existing directory still reloads, so installer-rewritten definitions are picked up. Every value in the message reading is confirmed: launches, stop 20000 against stopGraceMs 10000 with exits 0 clean, 1 forced terminate and 3 kills nothing, readyTimeoutMs 10000 and 5000 with restartLimit 2, container delegated with restartLimit 0, probe healthy, maxLifetimeMs 900000 and readyTimeoutMs 15000, lock readiness with the 30 second tolerance and staleAfterMs 5000, and plain status display only at 2000 ms, never a gate. The bridge calls no web /v1 route, reads no endpoint token, and touches no spool, task data, host lists or keys, with planned-stop handoff and nothing adopted.
Gatehouse and webmoat seams are confirmed compatible with the bridge:web first-ask expectations unchanged, and a held or exhausted demand arriving as a done busy record, never an MCP error, is accepted. No mismatches remain. Verified read-only from this repo at the cited lines (spec 02 isolation argv and definitions add reload, spec 06 isolation argv). Kept open for the step 7 follow-up message: the TTL number behind `<gatehouse-ttl-ms>` with loader refusal specified, webmoat and gatehouse start order, gate form and client identity, and the hash JSON field pin with hooks only. No message was sent to ntfy.

## Step 7: Supervision and bridge-facing work

### 7.1 TTL duration and activity

Decision: gatehouse `idleAfterMs` is 900000, the whole-stack TTL in bridged mode. It counts from the last bridge-visible activity: the stack start, a webmoat demand, a webmoat release, or a webmoat status line. At expiry the bridge shuts down the container, webmoat and gatehouse alike, back to bridge and relay only. Webmoat carries no expiry of its own (`idleAfterMs` null), replacing the separate 60000 ms webmoat idle stop, because with gatehouse still running a stopped webmoat would leave the MCP listener pointing at a process gatehouse cannot restart. The container keeps `maxLifetimeMs` 900000 per batch, counting from the demand edge and never renewing, beside the 600000 ms batch cap.
After expiry the next episode starts again with a `bridge:web` lane ask; a direct MCP ask to a down stack is unavailable and gatehouse never starts the stack itself. The placeholder in bridge spec 02 is replaced by this number bridge-side.

### 7.2 Start and stop order

Decision: on a `bridge:web` cold-start ask the bridge starts webmoat first and waits for lock phase `ready`, then starts gatehouse and waits for lock phase `ready`, then the final lane answer releases the agent. No `dependencies` field is added to either definition; gatehouse calls webmoat over loopback at task time and retries a refused submit once. The container starts only at the demand edge, after webmoat's listener is bound. Stop runs in reverse order: the container first, then webmoat, then gatehouse.

### 7.3 Demand mapping

Decision: the spec 02 section 6 bridged demand mapping stands. Files are written before the demand. Refusals map as: `held`, `exhausted` and `stopping` to a done `busy` record with the reason; `dependency`, `not-allowed`, `unknown` and `version` to `failed` with reason `container_start`; `duplicate` and `unowned` to one release attempt and one new demand, then `busy` if the demand is still refused. A repeated demand while a batch is active returns the current phase and never reruns the declared start command. The Docker host prerequisite runs before the first container dependent in each mode: bridge configuration in bridged mode, webmoat's own start path in standalone.

### 7.4 Readiness poll

Decision: after an ok demand, webmoat polls the bridge status line every 500 ms for a `webmoat-container` entry with observed probe `healthy` and phase `ready`, up to `readyTimeoutMs` 15000. A missing container is absent; `unhealthy` and `exited` are not ready. On timeout webmoat releases and completes the tasks `failed` with reason `container_ready`.

### 7.5 Release and container end

Decision: the spec 02 section 6 release sequence stands. Webmoat writes `in/end` and calls release with the same process instance. The bridge stops accepting demands, waits 10 s for the exit, reads the code and runs the declared remove command; a missed exit runs stop and records forced. Webmoat polls every 500 ms up to 15 s for `exited` or `idle`, treats a forced end as the batch ending rather than a failure, and forms the next batch only when the container record is no longer active. Every container end is an `exited` record with `exitCode`, `exitedAt` and `forced`; `failed` stays reserved for a start or readiness failure before a batch.

### 7.6 Repair once

Decision: the last-resort repair stands as written in spec 02 section 6. Webmoat runs the declared `repair` command itself only when the bridge is unreachable while a container is known to be running. It happens once, is logged with the service id, and a release attempt precedes the next demand so the bridge reconciles its record before anything starts. No other runtime command is composed or run by webmoat in bridged mode.

### 7.7 Bridge line client

Decision: the spec 02 section 6 bridge client surface stands. Webmoat reads the discovery file (version, port, generation), connects to `127.0.0.1` on that port, sends one newline-terminated line and reads one newline-terminated response. Timeouts are 5 s for demand and release and 2 s for status. The process instance is 16 random hex characters made at process start and carried on every demand and release; a restart makes a new one. A refused connection or a generation mismatch re-reads the discovery file and retries once. A version mismatch, malformed JSON or an unknown error is a typed failure, logged with the service id and never retried blindly.
A release from a foreign instance gets `duplicate` and no stop command runs.

### 7.8 Definitions: webmoat and gatehouse

Decision: the bridge spec 02 definition forms for webmoat and gatehouse stand with the 7.1 expiry change. Webmoat: managed, launch `webmoat run --config <root>/config.json --bridge-endpoint <state>/endpoint`, stop `webmoat stop` at 20000 ms against `stopGraceMs` 10000, observe status 2000 ms and lock with `staleAfterMs` 5000 and ready by lock phase, demand `[webmoat-container]`, no dependencies, `readyTimeoutMs` 10000, `restartLimit` 2 with backoff 1000 capped at 4000, `maxLifetimeMs` null and `idleAfterMs` null.
Gatehouse: managed, launch `gatehouse run --config <root>/config.json`, stop `gatehouse stop` at 20000 ms against `stopGraceMs` 10000, the same observe form, no demand and no dependencies, `readyTimeoutMs` 5000, `restartLimit` 2 with the same backoff, `maxLifetimeMs` null and `idleAfterMs` 900000. The stop exit mapping stays as settled in step 3: 0 clean reap, 1 still running so the bridge terminates and records forced, 3 no instance and nothing is killed. No definition carries a secret, host list, credential or task data.

### 7.9 Definition: webmoat-container

Decision: the delegated container definition stands with the step 6 contents. Commands `start`, `remove`, `stop` and `repair` at 30000 ms each under `docker` as written by the installer; probe by inspect expecting exit 0 and output `healthy`; state by inspect reading status and exit code; `readyTimeoutMs` 15000, `stopGraceMs` 10000, `restartLimit` 0, `maxLifetimeMs` 900000 and `idleAfterMs` null, and a delegated service is never restarted by the bridge.
The start argv carries the image by digest, the fixed name `webmoat-container`, network `webmoat-net`, the spool mounts (`in/` read-only and `out/` writable, nothing else from the host), the proxy environment with the advertised egress host and port, runtime limits, and the step 6 isolation flags (rootless, all capabilities dropped, `no-new-privileges`, read-only root filesystem, tmpfs for service data and profiles). The loader refusing the `<gatehouse-ttl-ms>` placeholder is superseded by the 7.1 number once the bridge lands it; a duplicate definition id stays refused at load.

### 7.10 Gate seam and mode switch

Decision: the gate seam stands as written in specs 01, 02 and 03. The bridge decides allow or forbid before webmoat starts, records the owner, decision, time and expiry, keeps no URL, query or result content and reads no control token; webmoat still screens and owns the batch. The gate form stays open bridge-side (a static allow list or a per-request grant, and how the bridge sees client identity), so no gate client is built here until it settles and the batch and host-list rules do not change either way.
A mode switch is never a runtime switch: finish or cancel the batch, let the container end or force it, clear the records, then start the other owner, with nothing adopted and one owner of the container at a time. The managed handoff stays a planned stop with `install --no-autostart` while the bridge is stopped.

### 7.11 Status aggregates

Decision: the status channel stands with the aggregate list stated in full. Webmoat reports to the bridge only aggregates: process instance, phase, queue pending counts, batch state, container present, health and state with observed probe, state and exit code, outcome and byte counts, and last error code; never content, URLs, host lists, keys or tokens. The bridge reports phase, deadline, reason and retries back. Plain `status` stays a separate display command that always exits 0 and is never used for readiness, the bridge reads the lock for readiness, and the bridge calls no web `/v1` route and reads no web control token.

Step 7 status: all eleven items are decided and integrated into spec 02 sections 5, 6 and 13, spec 01 start and stop order, lifetime, deployment and open-items lines, spec 03 sections 1, 13 and 15, spec 00, the agent notes, the build plan and the changelog. The map carries no TTL number, idle value or start-order specifics, so no map text changes. A step 7 bridge message is drafted in chat carrying the TTL number, the start order, the webmoat expiry removal and the definition values, and is left for the owner to pass on; nothing is sent from this repo and no bridge file is edited here.
Gate form and client identity and the hash JSON field pin stay open bridge-side and block only their own features. Steps 8 and 9 remain before Phase 0 closes.

Bridge step 7 pasteback: the step 7 message was drafted in chat after the step 7 integration and passed by the owner to the bridge agent. Bridge side answered at commit 3b37d6c (master, local there): step 7 is applied with no mismatches. Spec 02 carries gatehouse `idleAfterMs` 900000 counting from the last bridge-visible activity (stack start, webmoat demand, webmoat release, webmoat status line) as the sole process expiry for both binaries, webmoat `idleAfterMs` null replacing 60000 because gatehouse cannot wake a stopped webmoat, and the container `maxLifetimeMs` 900000 per batch unchanged.
Spec 06 carries the TTL closing the whole stack to bridge and relay only with the next episode by a fresh `bridge:web` ask, and the start order gate decision, webmoat started and lock ready, gatehouse started and lock ready, final lane answer, no dependencies field added, container only at the demand edge, stop in reverse. The gatehouse record poll stays in spec 06 with the 60 second webmoat idle stop clause removed. Spec 04, spec 00 and spec 09 carry the closed TTL item with this repo's step 7 commit a981449 cited in spec 09. Every item 4 definition value is verified unchanged.
Verified read-only from this repo at the cited lines (spec 02 expiry paragraph and the webmoat and gatehouse policies, spec 06 TTL, start order and record poll lines, spec 04 expiry line, spec 09 settled step 7 item). Gate form and client identity and the hash JSON field pin stay open bridge-side and block only their own features. No message was sent to ntfy.

## Step 8: Deferred decisions

### 8.1 Gate form and client identity

Decision: the gate form stays open bridge-side: a static allow list or a per-request grant, and how the bridge sees client identity. Webmoat stays the asking correspondent as settled in 7.10, and no gate client is built here until the bridge settles the form. This blocks only the gate client in bridged mode (phase 6). The batch and host-list rules do not change either way, and no definition or standalone build waits on it.

### 8.2 Hash JSON field pin

Decision: the traffic-integrity JSON hash field pin stays open bridge-side: algorithm (candidate BLAKE3), field names and tag, keying per hop, stream chunk and trailer form, and the absent-field policy. No hash field ships in v1. The hooks are designed into the spool read and write loops and the buffered task and record handlers during phase 2, with no JSON hash fields. This blocks hash fields only.

### 8.3 Screen severities

Decision: the v1 severities and actions in spec 02 section 9 stand as a policy proposal until the phase 4 fixture baseline in prompt-injection-defense/ tunes them. Tuning lands only as a spec change with a new baseline, never as a runtime knob. English-only v1 patterns stand as a stated miss class. Owner: this repo, phase 4.

### 8.4 Quota values and parallel pages

Decision: the spec quota values stand as initial values for the phase 1 and phase 2 build: gatehouse transport limits (4.2), gatehouse task defaults (4.5) and webmoat per-client pending, queue and batch values (5.4). Phase 2 evidence measures them and fixes them by spec change. Parallel pages stay out of v1: the batch stays serial until the phase 2 memory measurements support a per-batch concurrency cap. Owner: this repo, phase 2.

### 8.5 Service trimming

Decision: the full spec 04 service list ships in the first image build. Whether the synchronous entrypoint path can drop the Firecrawl API, worker, PostgreSQL, RabbitMQ and Redis is a phase 3 measurement only, with no trimming guessed in Phase 0. Any trimming lands later as a spec 04 change with the healthcheck port list updated to match, here and in bridge spec 06.

### 8.6 Image proofs

Decision: three items are phase 3 evidence. Two builds from the same pins produce one digest. The container reaches healthy inside the definition readyTimeoutMs of 15000 (6.10). The definition user mapping holds: webmoat can read and delete results and the container cannot write in/ (6.9). Pins, timings and isolation flags stand until the proof. A healthy-timing miss changes the healthcheck start period and the definition readyTimeoutMs together as a spec change on both sides; this is the one phase 3 trigger that touches bridge definition values.

### 8.7 Task route caller authentication

Decision: task routes stay unauthenticated loopback same-user for v1 as settled in 5.2, with the root ACL protecting files. A multi-user host needs a service token, which v1 does not provide; that token stays an open security decision owned here and blocks nothing in v1.

### 8.8 Decisions outside this stack

Decision: the wake producer for non-web scenarios and the bridge-to-sibling snapshot (payload, port, cadence and authentication) stay bridge-and-relay and bridge-and-sibling decisions, wholly outside the web definitions and clients. Nothing in this stack waits on either one. The operator CLI deferred in 1.10 until the repository is finished stays as decided there and is not a Phase 0 open item.

Step 8 status: all eight items are decided as deferred records with owners named and integrated into spec 01 open items, spec 02 sections 13 and 15, spec 03 section 15, spec 04 services and readiness lines, the agent notes, the build plan and the changelog. Gate form and the hash pin stay open bridge-side and block only their own features. Screen severities, quota values, service trimming, the image proofs and task route caller authentication are web-owned measurements or decisions with no bridge conflict, apart from the readyTimeoutMs trigger in 8.6 and the healthcheck port list in 8.5.

## Step 9: The build sequence

### 9.1 Sequence

Decision: the BUILD-PLAN.md sequence stands: phase 1 workspace skeleton, phase 2 standalone stack (gatehouse, then webmoat), phase 3 container image, phase 4 screen fixtures and tuning, phase 5 end-to-end smoke, and phase 6 bridged mode. Standalone is proven before bridged mode is built.

### 9.2 Evidence gates and parallel phases

Decision: each phase produces the evidence BUILD-PLAN.md names for it before the next phase starts. Phases 3 and 4 are independent and may run in parallel: phase 3 needs the image pins from step 6 and phase 4 needs the screen rules from spec 02 section 9, and neither needs the other product. Phase 5 waits for both the built image and the fixture baseline, and phase 6 waits for the standalone proof in phase 2 and the phase 5 smokes.

### 9.3 Phase 6 order

Decision: inside phase 6, the webmoat bridge line client is built and tested against a fake behind the spec 02 section 6 interface first, then against the real bridge when its loader ships. The gate client is built only when the bridge settles item 8.1. The fake carries no dependency on the loader.

### 9.4 Closing Phase 0

Decision: Phase 0 closes with this step. The decisions in steps 8 and 9 move into spec 01 open items, spec 02 sections 13 and 15, spec 03 section 15, spec 04 services and readiness lines, the agent notes, BUILD-PLAN.md and the changelog in the same pass; the map is checked by grep and carries generic labels only, so no map text changes. The integration commit lands in this repository only. Nothing is sent to the bridge or to ntfy from this repository and no sibling file is edited here. Building starts at phase 1 in the next session.

Step 9 status: all four items are decided and integrated as item 9.4 states, and Phase 0 is closed. The next build step is phase 1, the workspace skeleton.

Bridge steps 8 and 9 pasteback: the step 8 and 9 proposals were drafted in chat, passed by the owner to the bridge agent, and answered bridge-side at commit 50934c3 (master, local there) before the owner approved all items here. Bridge side records steps 8 and 9 with Phase 0 closed on this side, narrows the gate blocker to the phase 6 gate client only (webmoat stays the asking correspondent, no gate client built on either side until the bridge settles the gate form and client identity), and keeps the hash pin open with hooks only and hash fields blocked only.
Screen severities, quota values, service trimming and loopback-local task routes without caller authentication are recorded web-owned with no bridge conflict. The three phase 3 image proofs are recorded in bridge spec 09 as the one trigger touching bridge values: a healthy-timing miss changes the start period and the definition readyTimeoutMs together by spec change. The wake producer and the bridge-to-sibling snapshot stay bridge-side decisions outside this stack, and the phase 6 order is confirmed: webmoat line client against a fake first, then the real bridge when the loader ships.
Verified read-only from this repo at commit 50934c3 (bridge AGENT-NOTES-BRIDGE.md steps 8 and 9 record, CHANGELOG.md, spec 09 gate line, build sequence item 8 and container probes line). No mismatches remain. No message was sent to ntfy.

## Wording scan

Status: applied in the step 1 integration pass. Specifications, agent notes, map, audit, and changelog are swept. Defined names stay exact, and the relay JSON field frontAsleep stays exact where a sentence quotes that field.

1. The word daemon appears on 76 markdown lines and 7 html lines, concentrated in spec 03, then spec 00, spec 02, AGENT-NOTES-WEBCONTAINER.md, audit/architecture-audit.md, BUILD-PLAN.md, CHANGELOG.md, and docs/index.html. The sweep replaces the word with the binary name gatehouse or webmoat where a sentence means one binary, and with the two service processes where a sentence means both binaries. The description of what gatehouse does is written once, in rule 6 above, as a managed service process and the MCP server.
2. FRONTEND and FRONT- appear on 1 markdown line, which is rule 5 in this document, and on 0 html lines. No part of this stack uses either form as a name, term, or title.
3. The standalone word front and the relay JSON field frontAsleep appear on 13 markdown lines and 2 html lines. The JSON field stays exact when a sentence quotes the ntfy relay stats response, because the identifier belongs to that response and is not a name in this stack. The word sleeper is acceptable only together with a real name, as in relay sleeper. The phrase sleeper front in our own prose becomes relay sleeper, with the real name relay attached. The phrase loopback front becomes loopback listener. The phrase in front of this stack becomes outside this stack.
4. The phrase trusted service appears on 26 markdown lines in spec 00, spec 01, the agent notes, the audit, the changelog, and this document. The sweep replaces the phrase with webmoat where a sentence means the webmoat binary.
5. The word resident appears on 5 markdown lines and 14 html lines. The audit resident question is superseded by the TTL decision, and the map resident labels for webmoat and gatehouse conflict with bridged on-demand start. The sweep states the start owner per mode instead of the word resident.
6. The word runtime appears as an adjective in a small number of places, meaning the running container or the Docker host. The sweep keeps the adjective where it means at run time, and writes Docker socket where a sentence means the container runtime socket.
7. Exact phrases the sweep replaces with plain sentences: webcontainer becomes webmoat container or Firecrawl container, written in full. off the loop becomes a separate status command that the bridge runs for display and never uses for readiness. fan-out order becomes the order in which the bridge starts webmoat and gatehouse. cold start becomes the first web ask starts the whole stack, written as a sentence. producer path becomes the inbox entry itself starts the stack. choke point becomes the only process that holds model keys and screens returned bytes. single-shot and one-shot become runs once and exits.
   watchdog becomes the five-minute ensure command that starts the service when the lock is absent. shape and shapes, where a sentence means mode or form, become mode or form. tooling becomes tools.
8. Defined names stay exact, because a config key, a file name, a command, or a section definition carries the name: spool, packet, record-v1, egress, entrypoint, TTL, gate decision, demand, release, wake, lane, and surface in the screen sense of visible text, hidden text, and link destinations. The sweep keeps each name and keeps its definition at first use.
