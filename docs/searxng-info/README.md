# SearXNG information

This folder holds the verified research and technical specifics for SearXNG, checked 2026-12-30 for the rebuild. SearXNG is in the product and is planned to run inside the single disposable, s6-overlay-supervised container alongside Firecrawl's local stack and its bundled Playwright. It is the local metasearch backend for Firecrawl web search; its image and news categories as the primary path with bundled Playwright direct browser control as fallback and escalation are the recorded direction (owner decision 2026-12-30, recorded in the architecture plan). The product stays local only: no search API key, no hosted search service and no Fire-engine dependency.

The upstream pin is SearXNG commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749` (2026-12-29), docs build `2026.12.29+66aa12c6f`, Docker tag `2026.12.29-66aa12c6f`. SearXNG is rolling on master with date-based version strings; the GitHub tags and releases APIs returned empty at check time. Source links point at the pinned commit unless stated.

## Reading guide

| File | Covers |
|---|---|
| [01-searxng-local-stack.md](01-searxng-local-stack.md) | What SearXNG is, search pipeline, runtime layout, versioning, official container expectations, single-container embedding, footprint and pitfalls. |
| [02-searxng-search-api-and-features.md](02-searxng-search-api-and-features.md) | Search endpoints and parameters, JSON structure and result fields, categories and engine counts, suspension behavior, query syntax, plugins and boundaries. |
| [03-searxng-settings-and-configuration.md](03-searxng-settings-and-configuration.md) | Settings loading and defaults, environment overrides, container files and caches, engine selection, outgoing proxy and a proposed local profile. |
| [04-searxng-container-and-build.md](04-searxng-container-and-build.md) | Official image and compose template, source build at the pin, Granian serving, pinned single-container approach, risks and open items. |
| [05-project-integration-and-gap-audit.md](05-project-integration-and-gap-audit.md) | What the project records today, container state, how Firecrawl uses SearXNG, gaps and decisions, and a phased checklist. |

## Evidence rules

Each file marks statements as verified from source code at the pinned commit, verified from official documentation, or labelled inference; the marker shorthand is defined at the top of each file. Source code at the pin is the final authority for SearXNG behavior; documentation conflicts are recorded where found. Runtime claims in this folder are source or documentation findings unless a runtime test is named. The planned single-container layout, read-only root, uid and memory figures are source-based inference until measured in the rebuild container proofs.

Project specification: [../specsheet/10-searxng.md](../specsheet/10-searxng.md). Build plan: [../../SEARXNG-BUILD-PLAN.md](../../SEARXNG-BUILD-PLAN.md). Related upstream research: [../firecrawl-info/README.md](../firecrawl-info/README.md). The project specification index is [../specsheet/00-overview.md](../specsheet/00-overview.md).

Live pages and feeds change. Recheck the linked sources before a version bump or a capability claim.
