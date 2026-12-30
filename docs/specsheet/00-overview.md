# 00-overview.md - webmoat, gatehouse and the Firecrawl container

## Header

- Purpose: the entry point to the specifications for a local-only web scraping and browser automation platform built around Firecrawl, with webmoat and gatehouse on the host and one disposable Docker container holding Firecrawl, its bundled Playwright and SearXNG.
- Status: the built stack is fetch-only: the container ships only Firecrawl's Playwright service and calls one fixed `POST /scrape` per URL. The target architecture and capability requirements below define the rebuild.
- Stakeholders: the operator of the host, the agents that send requests, and the bridge project that supervises this stack in bridged mode.
- Related: `README.md`, `ARCHITECTURE-FAILURE-REPORT.md`, `docs/firecrawl-info/` (verified upstream research and Playwright specifics), `docs/searxng-info/` (verified SearXNG upstream research), `AGENT-NOTES-WEBCONTAINER.md`, `CHANGELOG.md`, `LICENSE` (MIT).

## What the product does

The target capability categories are defined in [01-system-plan.md](01-system-plan.md) and the upstream facts are in [../firecrawl-info/02-firecrawl-local-features.md](../firecrawl-info/02-firecrawl-local-features.md) and [../firecrawl-info/03-firecrawl-playwright.md](../firecrawl-info/03-firecrawl-playwright.md).

| Category | Target capability | Built |
|---|---|---|
| Scrape | Firecrawl scrape engines (`playwright`, `fetch`, `pdf`, `document`), output formats markdown, html, rawHtml, links, images, attributes, local-LLM formats, full scrape options | Fixed Playwright `/scrape` HTML/text fetch only |
| Parse | `/v2/parse` multipart for PDF, Office documents and HTML; the upload-reference route is excluded as a named local gate | Absent |
| Discovery | Map, crawl, batch scrape, sitemap and robots handling, webhooks and queue workers | Absent |
| Search and local-LLM formats | SearXNG web search with DuckDuckGo fallback and result scraping; image and news categories with Playwright fallback (owner decision 2026-12-30); local-LLM scrape formats through local OpenAI-compatible or Ollama endpoints | Absent |
| Browser control | Direct screenshots, PDF, actions, evaluate, waits, network control, dialogs, downloads, frames, sessions and artifacts through Firecrawl's bundled Playwright | Absent |
| Prompt injection defense and record | Deterministic prompt defense screen, egress allowlist with ad and malware blocker, body hashing, quotation-led record | Built for fetched text only |
| Deployment | Standalone and bridged modes, gatehouse MCP `ask`/`result`, token store, locks, status, installers | Built |

## Architecture at a glance

The chain is agent to gatehouse over MCP, gatehouse to webmoat over loopback, webmoat through a host spool to the Firecrawl container, and the container back through webmoat's egress listener. The container never talks to the agent directly.

Three parts: the agent host; the host programs webmoat and gatehouse, with webmoat owning the model keys, prompt injection defense, spool, egress listener with ad and malware blocker and model calls, and gatehouse owning MCP admission, client tokens and task metadata; and the container holding Firecrawl's local stack, its bundled Playwright and browsers, and SearXNG.

The current container holds only Firecrawl's `apps/playwright-service-ts`, ungoogled Chromium and Firefox, and a fixed entrypoint that turns one `POST /scrape` per URL into a JSON spool result. The target container holds the full local Firecrawl stack, SearXNG and a bounded browser-control route through Firecrawl's bundled Playwright, sized and supervised per the architecture plan. Research and exact upstream components are in [../firecrawl-info/01-firecrawl-local-stack.md](../firecrawl-info/01-firecrawl-local-stack.md) and [../searxng-info/README.md](../searxng-info/README.md).

## Specification index

| Part | Covers |
|---|---|
| [01-system-plan.md](01-system-plan.md) | System plan: zones, topology, components, capability categories, content pipeline, network, container lifetime, deployment modes, failure modes and verification. |
| [02-webmoat.md](02-webmoat.md) | webmoat: root, config, control endpoint and CLI, intake, queue and batches, spool, egress with ad and malware blocker, prompt injection defense call, model, record, status and bridge endpoint messages (section 12). |
| [03-gatehouse.md](03-gatehouse.md) | gatehouse: root, lock and config, token store and token CLI, MCP endpoint, `ask` and `result`, forwarding, records, quotas, status, stdio shim and bridge start/stop behaviour (section 8, JSON file `bridge/gatehouse.json`). |
| [04-firecrawl-container.md](04-firecrawl-container.md) | Container image: current fetch-only build, target Firecrawl-centred stack, entrypoint and spool, network, sandbox, readiness, build and verification. |
| [05-browser-runtime.md](05-browser-runtime.md) | Browser runtime: Playwright bundled with Firecrawl, engines, launch and sandbox, local control surface, integration route, troubleshooting and checklist. |
| [06-prompt-injection-defense.md](06-prompt-injection-defense.md) | Prompt injection defense: deterministic stages, rule classes, tiers, caps, outcome mapping, baselines and target coverage for new artifacts. |
| [07-mcp-surface.md](07-mcp-surface.md) | MCP surface and agent guidance: what a client discovers, tool naming, guidance versus enforcement, availability and future capability surface. |
| [08-traffic-hashing.md](08-traffic-hashing.md) | Traffic-integrity hashing: BLAKE3 `bodyHash`, loopback and `/mcp` head carriers, error shape, `webstack-hash` API, vectors and open items. |
| [09-files-and-writes.md](09-files-and-writes.md) | Every file webmoat, gatehouse and container scripts write, stage, remove or only read, with per-event write counts. |
| [10-searxng.md](10-searxng.md) | SearXNG inside the container: role, placement, configuration profile, API use, build, screening and verification. |

## Authority and reading order

Read this part first, then `01` to `10` in order. `01` is the authority for zones and the overall architecture. `02` is normative for webmoat behavior, `03` for gatehouse, `04` for the container, `05` for the browser runtime, `06` for prompt injection defense, `07` for the MCP surface, `08` for traffic-integrity hashing, `09` for files and writes and `10` for SearXNG. Upstream Firecrawl and Playwright facts live in `docs/firecrawl-info/` and SearXNG facts in `docs/searxng-info/`; both are evidence for these specifications, not separate project authority.

Where a part marks a feature Target or Absent, it is required for the rebuilt product and is not yet built. Where a part marks a feature Built, the existing code implements it; verify in code and runtime before relying on it. The failure analysis and rebuild direction are in sections 6-8 of [ARCHITECTURE-FAILURE-REPORT.md](../../ARCHITECTURE-FAILURE-REPORT.md).
