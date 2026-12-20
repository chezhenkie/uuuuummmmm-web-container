# Firecrawl agent skills

Official Firecrawl skills exist in several distributions. None is installed in this environment on 2026-12-20. None is a local browser engine: they are `SKILL.md` instruction packs that drive the Firecrawl CLI, MCP server or SDK. Self-hosted API URLs can be configured at the CLI or MCP layer, but default self-hosted Firecrawl does not provide the browser interaction or screenshot capabilities that `firecrawl-interact` and screenshot commands call.

## Official distributions

| Distribution | Metadata | Contents and install | Self-hosted notes |
|---|---|---|---|
| `firecrawl/skills` | `https://github.com/firecrawl/skills`, created 2026-04-08, 205 stars, ISC, pushed 2026-12-18 | CI-synced catalog: 13 CLI skills, 5 build skills, 19 workflow skills, generated Alexandria skills; 86 skills listed on `https://skills.sh/firecrawl`. Install `npx skills add firecrawl/skills` or `npx -y firecrawl-cli@latest init --all --browser`; ships Claude, Cursor and Codex plugin manifests and `.mcp.json` pointing at hosted MCP. | Build skills declare optional `FIRECRAWL_API_URL`; core CLI skills contain no self-host instructions. |
| `firecrawl/cli` | `https://github.com/firecrawl/cli`, created 2026-01-07, 711 stars, npm ISC, v1.32.0 released 2026-12-18 | Source of 13 CLI skills under `skills/`: firecrawl, firecrawl-scrape, firecrawl-search, firecrawl-crawl, firecrawl-map, firecrawl-interact, firecrawl-agent, firecrawl-monitor, firecrawl-parse, firecrawl-download, firecrawl-research-index, firecrawl-developer-index, firecrawl-alexandria. Writes to `.firecrawl/`; install via `firecrawl setup core`. | CLI accepts `--api-url` or `FIRECRAWL_API_URL`; keyless tier covers search, scrape and interact; other commands need an account. |
| `firecrawl/firecrawl-workflows` | `https://github.com/firecrawl/firecrawl-workflows`, created 2026-05-14, 253 stars, ISC | 19 workflow skills under `skills/*/SKILL.md` such as deep-research, seo-audit, lead-gen, knowledge-base, competitive-intel; install `firecrawl setup workflows`. | Frontmatter requires `FIRECRAWL_API_KEY` for hosted requests. |
| `firecrawl/opencode-firecrawl` | `https://github.com/firecrawl/opencode-firecrawl`, created 2026-02-10, 108 stars, ISC, npm `@firecrawl/opencode` v1.4.0 published 2026-10-15 | OpenCode plugin (`opencode plugin add @firecrawl/opencode`; OpenCode 1 uses `"plugin"` config). Bundles 13 CLI skills and registers `firecrawl_developer_search` and `firecrawl_alexandria`. | README documents `/connect` OAuth or `FIRECRAWL_API_KEY`, no `FIRECRAWL_API_URL` self-host option. |
| `firecrawl/firecrawl-claude-plugin` | `https://github.com/firecrawl/firecrawl-claude-plugin`, created 2025-12-29, 284 stars, MIT, `plugin.json` v2.22.0, 21 skills | Install `/plugin marketplace add firecrawl/firecrawl-claude-plugin` then `/plugin install firecrawl@firecrawl`; `.mcp.json` points only to hosted `https://mcp.firecrawl.dev/v2/mcp-search`. v2.0.0 replaced CLI with hosted MCP and removed CLI skills. | Cloud-only hosted MCP path. |
| `firecrawl/firecrawl-mcp-server` | `https://github.com/firecrawl/firecrawl-mcp-server`, created 2024-12-06, 8,107 stars, MIT, npm `firecrawl-mcp` 3.46.0 published 2026-12-19 | Hosted endpoint `https://mcp.firecrawl.dev/v2/mcp` (keyless search, scrape, parse) and `/v2/mcp-oauth`; local `npx -y firecrawl-mcp` supports `FIRECRAWL_API_URL` and `FIRECRAWL_API_KEY`. Tools include search, scrape, parse, map, crawl, agent, interact, interact_stop, developer_search, gov_search, research, alexandria, people/company, jobs, shopping, monitor and job tools. | Tool availability depends on services enabled in the connected deployment; default self-host lacks interact. |

Other official plugins found: `firecrawl-hermes-plugin` (created 2026-11-07, 3 stars, MIT, hosted MCP OAuth plus three skills), `firecrawl-grok-plugin` (created 2026-06-11, 12 stars, no license detected, hosted MCP or CLI skills), `firecrawl-cursor-plugin` (created 2026-02-18, 25 stars, MIT, hosted MCP plus skills), and the onboarding skill `https://firecrawl.dev/agent-onboarding/SKILL.md`.

## Community skills

- `https://github.com/bexgboost/firecrawl-claude-code-skill` (created 2026-01-05, 21 stars, no license detected): clone to `~/.claude/skills/firecrawl-web`, set `FIRECRAWL_API_KEY` in `~/.env`; bundled `fc.py` calls the Python Firecrawl cloud client for markdown, screenshots, schema extraction, search and crawl; no self-host URL documented.
- `https://github.com/alexsmedile/firecrawl-lean` (created 2026-04-13, 37 stars, MIT): single `SKILL.md`, install with `npx skills add https://github.com/alexsmedile/firecrawl-lean`, requires `npm install -g firecrawl-cli && firecrawl login`; wraps CLI search, scrape, map, crawl, download, interact, agent and browser; no self-host instructions; independent, not affiliated.
- `https://github.com/wanshuiyin/Auto-claude-code-research-in-sleep/blob/main/skills/firecrawl-search/SKILL.md`: third-party Firecrawl search skill in a larger research pack using a bundled Python fetcher.

## Browser interaction, screenshots and self-hosting

`firecrawl-interact/SKILL.md` teaches `firecrawl scrape <url>` then `firecrawl interact "<prompt>"` or `firecrawl interact --code "agent-browser click @e5" --bash`. `firecrawl-download` supports `--screenshot`, and CLI docs list `--screenshot` and `--full-page-screenshot` plus `interact`. These call Firecrawl's API; the skills do not implement a browser.

Official self-host docs state screenshots and page actions are not available in the default stack and require Fire-engine; Agent, Browser and Interact require Firecrawl Cloud or external service requirements; Alexandria uses Firecrawl Cloud. `POST /v2/scrape/{jobId}/interact` lists HTTP 503 "Browser feature not configured (self-hosted only)". CLI and local MCP support `FIRECRAWL_API_URL`, so they can call a local Firecrawl for core scrape, crawl, map, search and parse; interact and screenshots still require the missing browser service.

Firecrawl Local (`apps/local`, single binary) covers local scrape, crawl, map and parsing, needs Chrome/Chromium for JavaScript pages and ignores browser actions; docs conflict on screenshots ("Screenshots need Chrome" versus the README listing screenshots as a Cloud addition) and this conflict was not runtime tested. Do not infer local interact support from it.

## Local environment check

`C:\Users\lap1user\.config\opencode\skills` contains only `anikit`, `archify`, `hc`, `herdr-app`, `kanban-md`, `qr`, `simpleflow` and `ytsumrizer`; no Firecrawl skill is installed. `C:\Users\lap1user\.config\opencode\plugins` is empty, `opencode.jsonc` and `package.json` contain no Firecrawl plugin or skill reference, and the checked opencode logs contain no Firecrawl skill install match.
Discovery roots `C:\Users\lap1user\.agents\skills` (empty), `C:\Users\lap1user\.claude` (missing), `.codex\skills`, `.opencode\skills`, project `.opencode\skills`, `.claude\skills` and `.agents\skills` (missing) show no install; `C:\Users\lap1user\.firecrawl`, `C:\Users\lap1user\.config\firecrawl` and firecrawl npm or global binaries are absent.

Repository files mention Firecrawl only as the container platform; no file references `opencode-firecrawl`, `firecrawl/skills`, `firecrawl-cli`, `firecrawl-claude-plugin`, `@firecrawl/opencode` or `skills add firecrawl`. Handoff snapshots under `C:\Users\lap1user\.config\opencode\scripts\foton-handoff-system\` mention Firecrawl only as the project subject. This proves no current filesystem install; it does not prove whether a prior conversation dismissed skills without a file trace, because session database content was not queried.

## Sources

- `https://github.com/firecrawl/skills`
- `https://github.com/firecrawl/cli`
- `https://github.com/firecrawl/cli/blob/main/skills/firecrawl-interact/SKILL.md`
- `https://github.com/firecrawl/firecrawl-workflows`
- `https://github.com/firecrawl/opencode-firecrawl`
- `https://github.com/firecrawl/firecrawl-claude-plugin`
- `https://github.com/firecrawl/firecrawl-mcp-server`
- `https://docs.firecrawl.dev/contributing/self-host`
- `https://docs.firecrawl.dev/mcp-server/local`
- `https://docs.firecrawl.dev/sdks/cli`
- `https://docs.firecrawl.dev/quickstarts/firecrawl-local.md`
- `https://firecrawl.dev/agent-onboarding/SKILL.md`
