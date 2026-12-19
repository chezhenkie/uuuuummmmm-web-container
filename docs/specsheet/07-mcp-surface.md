# 07-mcp-surface.md - MCP surface and agent guidance

Status: design specification. The gatehouse MCP surface is built (spec 03 section 6) and proven by the raw JSON-RPC and stdio shim drives of the Phase 5 standalone-roundtrip runner (Docker gate passes). This part is normative for what an MCP client discovers, how an agent is guided to the screened route only, and how the surface is reached in each deployment mode. It does not restate the endpoint contract: `03-gatehouse.md` section 6 is normative for the endpoint, authentication, limits, JSON-RPC and the two tool schemas, section 7 for the task flow, and section 11 for the stdio shim.

## 1. The surface in one view

- Transport: MCP Streamable HTTP, POST `/mcp` on the fixed `mcp.bind` and `mcp.port`, stateless JSON responses, one JSON-RPC object per request (spec 03 section 6).
- Local client: the `gatehouse mcp` stdio shim proxies newline-delimited JSON-RPC to the same listener and re-reads the config and `tokens/local.token` on every request (spec 03 section 11). The raw token stays in that file, so the agent host never carries it in its own configuration.
- Authentication: `Authorization: Bearer <token>` on every HTTP POST, mapped to one client id. A missing, unknown or revoked token is 401 with no detail.
- Transport integrity: every `/mcp` reply carrying a body carries a `bodyHash` HTTP head field over its exact bytes; a client listed in `mcp.requireHashClients` must send a valid field on every POST, while the direct stdio shim and other unlisted clients stay accepted without one (spec 08 section 3.2). The field is transport metadata and never enters the JSON-RPC body or tool schemas.
- Tools: `ask` and `result`, one schema each (spec 03 section 6). `ask` takes a query, one to five URLs in the advertised schema (query at most 2000 characters; runtime acceptance follows the operator config caps, spec 03 section 4) and an optional engine; `result` takes a task id.
- Identity: `initialize` returns `serverInfo` `{"name":"gatehouse","version":"0.1.0"}`, `capabilities: {"tools":{}}`, supports protocol versions up to 2025-06-18, and sets no `instructions` field.
- Model: no session authority, no server-initiated messages, no resources, no prompts.

## 2. What the agent sees

An MCP client puts three things in front of the model: the tool name, the tool description and the input schema. The server name here is `gatehouse`. OpenCode v2 names a tool `<server>_<tool>` and, with Code Mode on, groups the call as `tools.<server>.<tool>`, so the model sees `gatehouse_ask` and `gatehouse_result`, or `tools.gatehouse.ask` and `tools.gatehouse.result`.

The `initialize` result can carry one server-level string, `instructions`, which the MCP specification defines as a hint to the model about using the server's features. This surface sends none (spec 03 section 6, initialize row). OpenCode v2 adds a server's instructions to its system prompt in an `<mcp_instructions>` block when one arrives, so from this server it adds nothing. A client that does not read the field sees only the two tool descriptions either way.

What the model is given:

- The server name `gatehouse` and its tool names, which name a component inside the chain, not a web route.
- The `ask` text: "Fetch the given pages, screen them and answer the query from their text. Returns the record, or a task id and state when it is not done within the wait."
- The `result` text: "Read the record for a task id returned by ask. A record is returned once."

Those descriptions state a capability. They do not say that this is the only permitted way to reach the web, that the host's own web tools must not be used, or that a first request should come here so the stack can start.

OpenCode v2 probes the 2026-07-28 revision with `server/discover` and falls back to the classic initialize handshake when a server does not answer it. This server supports protocol versions up to 2025-06-18 (spec 03 section 6), so the fallback is the path that client takes.

## 3. Guidance and enforcement

- The surface informs; the agent host enforces. An MCP server cannot disable, replace or hide the client's own tools, including a built-in page fetch or search. Whether the agent uses only the screened route is deployment policy on the host: its tool permissions, its disabled-tool list, or the rule in its agent instruction file.
- The stack's guarantee is bounded by that policy. Every request that reaches `ask` is screened, recorded and returned through the chain in spec 01. The stack makes no claim about a page the agent fetches outside it, and no record, warning or log line of this stack can describe that fetch. Container-only web access is a property of the deployment, never of the MCP surface.
- If the host owner wants the sentence in the surface as well, the `instructions` field is the first place for it and the `ask` description is the second. Both are advisory. The code does not check that a client obeyed them, and a tool call that ignores them still succeeds.
- A client that mixes the two routes sends the outside part of its traffic with no screen, no record and no egress allow or deny line from this stack.

## 4. Availability in each mode

- Standalone: gatehouse runs under the service manager or the five-minute `ensure` command, and the surface is reachable once the lock phase is `ready` (spec 01, Deployment modes).
- Bridged: the bridge is the only boot process and the parent. Gatehouse is stopped until the first web ask. That ask arrives on the relay lane `bridge:web`, not on this surface: the bridge starts webmoat, waits for lock phase `ready`, starts gatehouse, waits for `ready`, then answers (spec 01, Deployment modes, and spec 02 section 6).
- The MCP surface cannot start the stack. Its tools are unreachable until gatehouse is up, so no `ask` can be the first web ask, and there is no lifecycle tool to start one.
- While the stack is down, a client configured with the MCP address sees a refused connection. That is the expected state between sessions and not a fault to retry in a loop.
- After start, the surface is identical in both modes. Only the supervisor and the container owner differ.

## 5. What the surface does not give

- No model key, no browser, no container access, no host list, no spool path and no record file. The agent gets the record and nothing behind it.
- No task content in `tasks.json`, a log or a tool error. Record text arrives only as the tool result (spec 03 section 6).
- No authority over the container or the stack. `ask` is a question, not a lifecycle command.
- No web-initiated task or ingress. Tasks enter only from an agent calling `ask`; there is no web-side trigger, sender or incoming ask channel from a browser-facing stack, and none is to be built (owner direction 2026-12-19). The relay web route is an agent MCP client reaching this same endpoint, not a new ingress.
