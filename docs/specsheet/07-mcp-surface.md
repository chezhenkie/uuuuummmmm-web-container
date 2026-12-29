# 07-mcp-surface.md - MCP surface and agent guidance

## The surface in one view

- Transport: MCP Streamable HTTP, `POST /mcp` on the fixed `mcp.bind` and `mcp.port`, stateless JSON responses, one JSON-RPC object per request (spec 03 section 6).
- Local client: `gatehouse mcp` is a stdio shim that proxies newline-delimited JSON-RPC to the same listener and re-reads config and `tokens/local.token` on every request (spec 03 section 11). The raw token stays in that file, so the agent host never carries it in its config.
- Authentication: `Authorization: Bearer <token>` on every HTTP POST, mapped to one client id. Missing, unknown or revoked tokens answer 401 with no detail.
- Transport integrity: every `/mcp` reply that carries a body carries a `bodyHash` HTTP head field over its exact bytes; a client listed in `mcp.requireHashClients` must send a valid field on every POST, while the direct stdio shim and other unlisted clients stay accepted without one (spec 08 section 3.2). The field is transport metadata and never enters the JSON-RPC body or tool schemas.
- Tools built today: `ask` and `result` (spec 03 section 6). `ask` takes a query, one to five URLs in the advertised schema (runtime caps follow `task.maxUrls` and `task.maxQueryChars`) and an optional engine `chromium` or `firefox`; `result` takes a task id.
- Identity: `initialize` returns `serverInfo` `{"name":"gatehouse","version":"0.7.0"}`, `capabilities: {"tools":{}}`, supports protocol versions up to 2025-06-18, and sets no `instructions` field.
- Model: no session authority, no server-initiated messages, no resources, no prompts.

## What the agent sees

An MCP client puts three things in front of the model: the tool name, the tool description and the input schema. OpenCode v2 names a tool `<server>_<tool>` and groups it as `tools.<server>.<tool>` in Code Mode, so the model sees `gatehouse_ask` and `gatehouse_result` or `tools.gatehouse.ask` and `tools.gatehouse.result`.

The `initialize` result may carry one server-level `instructions` string. This surface sends none. OpenCode v2 adds server instructions to its system prompt in an `<mcp_instructions>` block when present; a client that does not read the field sees only the two tool descriptions either way.

The model is given the server name `gatehouse`, the tool names and the descriptions "Fetch the given pages, screen them and answer the query from their text. Returns the record, or a task id and state when it is not done within the wait." and "Read the record for a task id returned by ask. A record is returned once." Those descriptions state a capability; they do not say this is the only permitted way to reach the web, that host web tools must not be used, or that a first request should come here so the stack can start.

OpenCode v2 probes the 2026-07-28 revision with `server/discover` and falls back to the classic initialize handshake when a server does not answer; this server supports up to 2025-06-18, so the fallback path applies.

## Guidance and enforcement

The surface informs; the agent host enforces. An MCP server cannot disable, replace or hide a client's own tools, including built-in page fetch or search. Whether an agent uses only the screened route is deployment policy on the host: tool permissions, disabled-tool list or an agent instruction file.

The stack guarantee is bounded by that policy. Every request that reaches `ask` is screened, recorded and returned through the chain in spec 01. The stack makes no claim about a page the agent fetches outside it, and no record, warning or log from this stack can describe that fetch. Container-only web access is a property of the deployment, never of the MCP surface.

If the operator wants the route rule in the surface too, the `instructions` field or the `ask` description is the place; both are advisory and the code does not check obedience. A client that mixes routes sends the outside part of its traffic with no screen, record or egress line from this stack.

## Availability in each mode

- Standalone: gatehouse runs under the service manager or the five-minute `ensure` command; the surface is reachable once lock phase is `ready` (spec 01, deployment modes).
- Bridged: the bridge is the only boot process and parent. Gatehouse stays stopped until the first web ask arrives on relay lane `bridge:web`; the bridge starts webmoat, waits for lock phase `ready`, starts gatehouse, waits for `ready`, then answers (spec 01 and spec 02 section 6). The MCP surface cannot start the stack and has no lifecycle tool.
- While the stack is down, a configured client sees a refused connection; that is the expected state between sessions, not a fault to retry in a loop. After start the surface is identical in both modes; only supervisor and container ownership differ.

## What the surface does not give

No model key, browser, container access, host list, spool path or record file. The agent gets the record and nothing behind it. No task content in `tasks.json`, logs or tool errors; record text arrives only as the tool result. No authority over container or stack; `ask` is a question, not a lifecycle command. No web-initiated task or ingress: tasks enter only from an agent calling `ask`, and the relay web route is an agent MCP client reaching the same endpoint, not a new ingress.

## Target capability surface

The rebuilt product extends this same gatehouse MCP surface to the full local platform while keeping the same authentication, body-hash carrier, task record and screening boundaries. The explicitly approved architecture plan must settle exact tool names, schemas and artifact result shapes before implementation; they are required target capability, not built today.

| Capability group | Required agent-facing surface |
|---|---|
| Scrape and parse | Firecrawl scrape engines and formats, options and uploads; multipart or upload-reference parse of PDF, Office documents and HTML. |
| Discovery | Map, crawl, batch scrape with status, errors, cancel and pagination or streaming updates. |
| Search and extract | Local search with result scraping; structured extraction and LLM formats against the configured local model. |
| Browser control | Direct Playwright actions and steps, screenshots, PDF, evaluate, waits, network capture, dialogs, downloads, frames, cookies and storage. |
| Sessions and artifacts | Explicit session lifecycle with TTL; bounded retrieval of screenshots, PDFs, traces, HAR, video and downloads after webmoat validation and screening. |

The MCP surface still informs; it does not enforce host policy. It never hands out model keys, proxy credentials, spool paths or unscreened container bytes.
