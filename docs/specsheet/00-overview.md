# 00-overview.md - webmoat, gatehouse and the Firecrawl container

## Header

- Purpose: the entry point to the specifications for a local-only web scraping and browser automation platform built around Firecrawl, with webmoat and gatehouse as the trusted host layer and one disposable Docker container holding Firecrawl and its bundled Playwright.
- Status: documentation overhaul 2026-12-20 after the owner verdict of total architecture failure. The shipped v0.7.0 stack is a rejected URL fetcher: the container ships only Firecrawl's Playwright service and calls one fixed `POST /scrape` per URL. The target architecture and capability requirements below replace that fetch-only scope.
- Stakeholders: the operator of the host, the agents that send requests, and the bridge project that supervises this stack in bridged mode.
- Related: `README.md`, `ARCHITECTURE-FAILURE-REPORT.md`, `docs/firecrawl-info/` (verified upstream research and Playwright specifics), `AGENT-NOTES-WEBCONTAINER.md`, `CHANGELOG.md`, `LICENSE` (MIT).

## Principles and rules

1. The user is the boss. Ask questions and get explicit approval before building, changing scope, trimming features or making architectural decisions. Report every capability removed, missing or broken immediately; never decide these silently.
2. Firecrawl is the centre of the project. The product runs Firecrawl as Firecrawl: the full local scraping platform with its scrape engines and formats, PDF and Office parsing, map, crawl, batch scrape, local search and extraction. Never suggest dropping Firecrawl or centring the product on raw Playwright without Firecrawl.
3. Playwright is bundled with Firecrawl, not a separate product. It lives in Firecrawl's repository as `apps/playwright-service-ts` with Playwright 1.58.1 and the browser layer. Its full local browser control (screenshots, page actions, interaction, sessions, network capture) must be exposed through Firecrawl's bundled Playwright because Firecrawl's own local API gates those capabilities behind its hosted Fire-engine service.
4. Local only. Everything runs on the host and in the local container. Local APIs and services are allowed; no external services, remote endpoints, cloud requirements, Firecrawl cloud API or hosted services. State exactly which layer gates a capability and never present a wrapper's feature gate or a trimmed stack as a local engine limitation.
5. Do not trim away functionality and keep its name. Never treat spec compliance as product adequacy; verify every capability claim in code and runtime and fix false claims in docs.
6. Think like an architect. Start from what the user must be able to do, then build the system. Safety, screening, egress and records support real capability; they never replace it.
7. The container is untrusted and disposable. It holds no agent, model key, credential, screen code or task record. It reaches the network only through webmoat's egress listener; TLS is never intercepted. Screening runs in webmoat, outside the zone it filters.
8. One task entry: gatehouse MCP. Tasks enter only through the agent-initiated gatehouse MCP path. There is no web-initiated task ingress; the relay web route is an agent MCP client reaching gatehouse `/mcp`, not an ingress.
9. Workspace and public repository: no edits outside this workspace except kanban messages and no sibling repository edits without an explicit command naming it. Tracked files stay machine-neutral: no secrets, development machine paths, usernames or OS assumptions. `AGENTS.md` is user-owned and immutable.
10. Project behavior never writes host network state: no routes, portproxy rows, firewall rules, scheduled tasks beyond its own startup entries, services or DNS records, and never elevates.

## What the product does

The target capability categories are defined in [01-system-plan.md](01-system-plan.md) and the upstream facts are in [../firecrawl-info/02-firecrawl-local-features.md](../firecrawl-info/02-firecrawl-local-features.md) and [../firecrawl-info/03-firecrawl-playwright.md](../firecrawl-info/03-firecrawl-playwright.md).

| Category | Target capability | Built at v0.7.0 |
|---|---|---|
| Scrape | Firecrawl scrape engines (`playwright`, `fetch`, `pdf`, `document`), output formats markdown, html, rawHtml, links, images, attributes, local-LLM formats, full scrape options | Fixed Playwright `/scrape` HTML/text fetch only |
| Parse | `/v2/parse` multipart and upload-reference flow for PDF, Office documents and HTML | Absent |
| Discovery | Map, crawl, batch scrape, sitemap and robots handling, webhooks and queue workers | Absent |
| Search and extract | SearXNG or DuckDuckGo search with result scraping; LLM extraction through local OpenAI-compatible or Ollama endpoints | Absent |
| Browser control | Direct screenshots, PDF, actions, evaluate, waits, network control, dialogs, downloads, frames, sessions and artifacts through Firecrawl's bundled Playwright | Absent |
| Screening and record | Deterministic prompt-injection screen, egress allowlist, body hashing, quotation-led record | Built for fetched text only |
| Deployment | Standalone and bridged modes, gatehouse MCP `ask`/`result`, token store, locks, status, installers | Built |

## Architecture at a glance

The chain is agent to gatehouse over MCP, gatehouse to webmoat over loopback, webmoat through a host spool to the Firecrawl container, and the container back through webmoat's egress listener. The container never talks to the agent directly.

Three zones: the agent host outside the trust boundary; the trusted host programs webmoat and gatehouse, with webmoat owning the model keys, screening, spool, egress listener and model calls, and gatehouse owning MCP admission, client tokens and task metadata; and the untrusted Firecrawl container holding Firecrawl's local stack and its bundled Playwright and browsers.

The current container holds only Firecrawl's `apps/playwright-service-ts`, ungoogled Chromium and Firefox, and a fixed entrypoint that turns one `POST /scrape` per URL into a JSON spool result. The target container holds the full local Firecrawl stack and a bounded browser-control route through Firecrawl's bundled Playwright, sized and supervised after owner approval of the architecture plan. Research and exact upstream components are in [../firecrawl-info/01-firecrawl-local-stack.md](../firecrawl-info/01-firecrawl-local-stack.md).

## Specification index

| Part | Covers |
|---|---|
| [01-system-plan.md](01-system-plan.md) | System plan: zones, topology, components, capability categories, content pipeline, network, container lifetime, deployment modes, failure modes and verification. |
| [02-webmoat.md](02-webmoat.md) | webmoat: root, config, control endpoint and CLI, intake, queue and batches, spool, egress, blocklists, screening call, model, record, status and bridge endpoint messages (section 12). |
| [03-gatehouse.md](03-gatehouse.md) | gatehouse: root, lock and config, token store and token CLI, MCP endpoint, `ask` and `result`, forwarding, records, quotas, status, stdio shim and bridge start/stop behaviour (section 8, JSON file `bridge/gatehouse.json`). |
| [04-firecrawl-container.md](04-firecrawl-container.md) | Container image: current fetch-only build, target Firecrawl-centred stack, entrypoint and spool, network, sandbox, readiness, build and verification. |
| [05-browser-runtime.md](05-browser-runtime.md) | Browser runtime: Playwright bundled with Firecrawl, engines, launch and sandbox, local control surface, integration route, troubleshooting and checklist. |
| [06-prompt-injection-defense.md](06-prompt-injection-defense.md) | Prompt-injection screen: deterministic stages, rule classes, tiers, caps, outcome mapping, baselines and target coverage for new artifacts. |
| [07-mcp-surface.md](07-mcp-surface.md) | MCP surface and agent guidance: what a client discovers, tool naming, guidance versus enforcement, availability and future capability surface. |
| [08-traffic-hashing.md](08-traffic-hashing.md) | Traffic-integrity hashing: BLAKE3 `bodyHash`, loopback and `/mcp` head carriers, error shape, `webstack-hash` API, vectors and open items. |
| [09-files-and-writes.md](09-files-and-writes.md) | Every file webmoat, gatehouse and container scripts write, stage, remove or only read, with per-event write counts. |

## Authority and reading order

Read this part first, then `01` to `09` in order. `01` is the authority for zones and the overall architecture. `02` is normative for webmoat behavior, `03` for gatehouse, `04` for the container, `05` for the browser runtime, `06` for the prompt-injection screen, `07` for the MCP surface, `08` for traffic-integrity hashing and `09` for files and writes. Upstream Firecrawl and Playwright facts live in `docs/firecrawl-info/` and are evidence for these specifications, not separate project authority.

Where a part marks a feature Target or Absent, it is required for the rebuilt product and is not yet built. Where a part marks a feature Built, the existing code implements it; verify in code and runtime before relying on it. The failure record and owner direction are in `ARCHITECTURE-FAILURE-REPORT.md` sections 6-8.
