# web-container

Local-only web scraping and browser automation for agents, centred on Firecrawl. The trusted host layer is two Rust binaries: `gatehouse` (MCP entry, client tokens, task records) and `webmoat` (egress listener, screening, spool, model calls and record). One disposable Docker container holds the untrusted Firecrawl stack with its bundled Playwright and browsers.

## Current status and owner direction

The shipped `v0.7.0` stack is a rejected URL fetcher: its container builds only Firecrawl's Playwright service and calls one fixed `POST /scrape` per URL. The owner verdict is total architecture failure because the product has no screenshots, no browser actions, no sessions and none of Firecrawl's full local platform. See [ARCHITECTURE-FAILURE-REPORT.md](ARCHITECTURE-FAILURE-REPORT.md).

The target direction is fixed: Firecrawl is the centre of the project; Playwright is bundled with Firecrawl, not separate; the container must run Firecrawl's full local scraping platform and expose direct Playwright browser control through Firecrawl's bundled Playwright, with no cloud API or hosted service. The specifications in `docs/specsheet/` and the verified upstream research in `docs/firecrawl-info/` define the target. Rebuild implementation waits on the owner-approved architecture plan.

## Principles

- The user is boss: ask and get explicit approval before building, changing scope, trimming features or making architectural decisions; report every missing or broken capability immediately.
- Keep Firecrawl's local features and Playwright browser control available. Do not trim away functionality and keep its name; never present a hosted gate or trimmed stack as a local engine limit.
- Standalone, local only: local APIs and services are allowed; no external services, remote endpoints, cloud requirements, Firecrawl cloud API or hosted services.
- Container untrusted and disposable: no agent, key, credential, screen code or record inside; all egress through webmoat's proxy; no TLS interception; screening runs in webmoat.
- Verify every capability claim in code and runtime and fix false claims in docs.

## Documents

- [Specification overview and principles](docs/specsheet/00-overview.md)
- [System plan](docs/specsheet/01-system-plan.md), [webmoat](docs/specsheet/02-webmoat.md), [gatehouse](docs/specsheet/03-gatehouse.md)
- [Firecrawl container](docs/specsheet/04-firecrawl-container.md), [browser runtime](docs/specsheet/05-browser-runtime.md)
- [Prompt injection defense](docs/specsheet/06-prompt-injection-defense.md), [MCP surface](docs/specsheet/07-mcp-surface.md), [traffic hashing](docs/specsheet/08-traffic-hashing.md), [files and writes](docs/specsheet/09-files-and-writes.md)
- [Firecrawl and Playwright research](docs/firecrawl-info/README.md): [local stack](docs/firecrawl-info/01-firecrawl-local-stack.md), [local features](docs/firecrawl-info/02-firecrawl-local-features.md), [bundled Playwright](docs/firecrawl-info/03-firecrawl-playwright.md), [skills](docs/firecrawl-info/04-firecrawl-skills.md), [project gap audit](docs/firecrawl-info/05-project-gap-audit.md)
- [Architecture failure report](ARCHITECTURE-FAILURE-REPORT.md), [decision record](AGENT-NOTES-WEBCONTAINER.md), [changelog](CHANGELOG.md), [future goals](docs/FUTURE-GOALS.md)
- [Prompt injection defense methods](prompt-injection-defense/methods.md), [prompt injection defense index](prompt-injection-defense/README.md), [blocklist research](docs/blocklist-research/README.md), [web ask and result flow](docs/web-ask-result-flow.html)

## Releases

Release `v0.7.0` is published on [GitHub](https://github.com/chezhenkie/uuuuummmmm-web-container/releases). The release workflow runs on `v*` tags: it checks docs and version text, tests and builds `webmoat` and `gatehouse` on Linux and Windows, rebuilds the container image to confirm its digest matches the pin in generated definitions, and publishes archives plus checksums. The `v0.7.0` container image is the rejected fetch-only scope; it stays pinned until the Firecrawl-centred rebuild updates the container and pin through a proof run.

| File | Contents |
|---|---|
| `web-container-<version>-x86_64-windows.zip` | `webmoat.exe`, `gatehouse.exe`, `LICENSE` |
| `web-container-<version>-x86_64-linux-gnu.tar.gz` | `webmoat`, `gatehouse` (Linux x86_64 glibc), `LICENSE` |
| `webmoat-container-<version>-x86_64-docker.tar` | container image archive for `docker load -i`; image ID equals the digest pinned in generated definitions |
| `RELEASE.md` | release notes with Added, Changed and Fixed sections |
| `SHA256SUMS` | checksums of the files above except itself |

Unpack the archive for the host, run `webmoat install` and `gatehouse install` from the unpacked folder (add `--no-autostart` for bridge-managed roots), then mint a client token with `gatehouse token mint --client <name>`. Load the container image with `docker load -i webmoat-container-<version>-x86_64-docker.tar`.

## MCP surface (built v0.7.0)

The agent-facing surface is `gatehouse` over MCP. A remote client uses Streamable HTTP POST at configured `mcp.bind` and `mcp.port`, path `/mcp`, with a bearer token. A local client can spawn `gatehouse mcp`, the stdio shim, which re-reads config and `tokens/local.token` on every request and retries once after reloading on a 401.

Two tools exist today: `ask` takes a query, one to five URLs in the advertised schema (runtime caps follow `task.maxUrls` and `task.maxQueryChars`) and an optional engine `chromium` or `firefox`; `result` reads a task record once. Every `/mcp` reply carrying a body carries a `bodyHash` HTTP head field over exact bytes; clients in `mcp.requireHashClients` must send a valid field, while the direct stdio shim and unlisted clients remain accepted without one. The target capability surface is defined in [spec 07](docs/specsheet/07-mcp-surface.md) and [spec 03](docs/specsheet/03-gatehouse.md); it remains advisory to the agent host because an MCP server cannot disable a client's own web tools.

## Docker and host network

The operator creates the container network once, before the first batch:

```bash
docker network create webmoat-net
```

A missing network fails standalone container start with `container_start` naming that command. On Docker Desktop, set VM resources first and start the engine with `docker desktop start`. On Docker Desktop the egress listener binds loopback (`egress.bind` `127.0.0.1:8899`, `egress.advertise` `http://host.docker.internal:8899`), reached through the Docker forwarder, so no firewall rule is needed. The project writes no firewall rule, requests none and never elevates. For a non-loopback bind, an administrator alone adds one narrow rule for the installed binary or bridge interface, TCP, the egress port and exact observed source address, with no edge traversal;
leave any Windows firewall prompt unanswered and remove any prompt-created rule set elevated.

## Checks and license

`python tools/check-docs.py` (on Linux `python3 tools/check-docs.py`) checks text files for ASCII, relative links resolving and plain names; CI runs the same check. License is MIT; see [LICENSE](LICENSE).
