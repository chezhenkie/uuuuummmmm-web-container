# Firecrawl and Playwright information

This folder holds the verified research and technical specifics for Firecrawl and its bundled Playwright, written for this project on 2026-12-20. Firecrawl is the centre of the project: the product must run as Firecrawl's full local scraping platform with direct Playwright browser control exposed through Firecrawl's bundled Playwright. No cloud API, hosted service or Fire-engine dependency is allowed.

The upstream pin is Firecrawl `v2.11.162` (commit `7666c1f9ae8720a6bba271e0f60b6a217f8a5210`), tagged 2026-07-30. The latest tag checked on 2026-12-20 was `v2.11.981`; differences that matter are recorded in [01-firecrawl-local-stack.md](01-firecrawl-local-stack.md). Source links point at the pinned tag unless stated.

## Reading guide

| File | Covers |
|---|---|
| [01-firecrawl-local-stack.md](01-firecrawl-local-stack.md) | Full local stack: services, worker processes, compose environment variables, single-container feasibility, persistence, resources, Playwright bundling, version drift and cloud-only dependencies. |
| [02-firecrawl-local-features.md](02-firecrawl-local-features.md) | Every Firecrawl capability checked with a local, local-LLM, local-search, hosted or absent marker, including scrape, parse, map, crawl, batch, search, extract, webhooks, workers and monitors. |
| [03-firecrawl-playwright.md](03-firecrawl-playwright.md) | Firecrawl's bundled Playwright service, Playwright 1.58.1 browser control surface, what sits behind hosted gates, integration routes and sandbox or egress pitfalls. |
| [04-firecrawl-skills.md](04-firecrawl-skills.md) | Official and community Firecrawl skills, what they contain, self-hosted limits, and the local environment check. |
| [05-project-gap-audit.md](05-project-gap-audit.md) | Independent repository audit: broken claims and plumbing, missing Firecrawl local features, missing Playwright control, what works today and documentation corrections. |

## Evidence rules

Every statement is marked as verified from source code, verified from official documentation, or labelled inference. Source code at the pinned tag is the final authority for Firecrawl behaviour; documentation conflicts are recorded where found. Runtime claims in this folder are source or documentation findings unless a runtime test is named.

Live pages and feeds change. Recheck the linked sources before a version bump or a capability claim. The project specifications live in [../specsheet/00-overview.md](../specsheet/00-overview.md).
