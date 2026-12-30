# web-container

**Sections:** [Components](#components) | [MCP surface](#mcp-surface) | [How a task runs](#how-a-task-runs) | [Install](#install) | [Requirements](#requirements) | [Documents](#documents) | [Files](#files) | [Check](#check) | [License](#license)

Local-only web scraping and browser automation for agents, centred on Firecrawl.
Two Rust binaries run on the host: `gatehouse`, the MCP entry, and `webmoat`, which owns the prompt injection defense, egress, the spool, model keys and the record.
One disposable Docker container holds the Firecrawl stack with its bundled Playwright and browsers.

The container holds no model keys, client tokens, prompt injection defense code or task records.
It reaches the network only through webmoat's egress listener, with no published ports and no usable resolver, and every returned page or artifact passes webmoat validation and the prompt injection defense (the screen) before a model or agent sees it.
In these docs, prompt defense and the screen both mean the same prompt injection defense.

In the built stack, `ask` fetches the rendered body of one to five URLs through Firecrawl's Playwright service, extracts hidden text, runs the prompt injection defense screen on it and returns a quotation-led record.
The container ships Firecrawl's Playwright service only.
The target adds the full local Firecrawl platform and direct Playwright browser control through the same bundled Playwright; scope and decisions are in the [specification overview](docs/specsheet/00-overview.md).

## Components

| Component | Role |
|---|---|
| `gatehouse` | MCP entry at `/mcp` with bearer client tokens, admission, task ids, metadata-only `tasks.json` and a read-once result cache. |
| `webmoat` | Task intake, queue and batches, host spool, egress listener, ad and malware blocker, deterministic prompt defense screen, host model call and quotation-led record. Owns the container in standalone mode. |
| Container | Firecrawl with bundled Playwright and ungoogled Chromium and Firefox. Runs one batch at a time from the host spool; no published ports. |

## MCP surface

Remote clients send Streamable HTTP POST to `/mcp` on `mcp.bind:mcp.port` with `Authorization: Bearer <token>`.
Local clients run `gatehouse mcp`, a stdio shim that re-reads `config.json` and `tokens/local.token` on every request and retries once after reloading on 401.

Two tools exist:

| Tool | Input | Result |
|---|---|---|
| `ask` | `query`, 1 to 5 `urls`, optional `engine` `chromium` or `firefox` | The record when done within `task.askWaitMs`, otherwise a task id and state |
| `result` | `taskId` | The record once, then `not_found` with reason `consumed` or `expired` |

Every `/mcp` reply carrying a body carries a `bodyHash` HTTP head field over its exact bytes.
Clients listed in `mcp.requireHashClients` must send a valid field on every POST; unlisted clients are accepted without one.
The built surface and limits are in [spec 03](docs/specsheet/03-gatehouse.md); the target surface is in [spec 07](docs/specsheet/07-mcp-surface.md).

## How a task runs

1. `gatehouse` authenticates the client, records metadata in `tasks.json` and forwards the serialized task body over loopback with a `bodyHash` head field.
2. Webmoat validates admission, queues the task per client, forms a single-client batch, writes `in/batch.json`, `in/<task-id>.json` and `in/end` to the host spool, and starts the container against the pinned image digest.
3. The container reads the spool, calls Firecrawl's Playwright service on `127.0.0.1:3000` or `127.0.0.1:3001`, and writes `out/<task-id>.json.part`, then renames it to `out/<task-id>.json`.
4. Webmoat validates the result, hosts, content type and caps, runs the prompt defense screen, calls the configured host model on screened text and builds `record-v1`.
5. `gatehouse` caches the record for one read by `result`.

Each batch gets one disposable container: read-only root, non-root user, dropped capabilities, tmpfs runtime, and the spool mounted `in/` read-only and `out/` writable.
Egress allows each client's host list only, resolves names in webmoat once, connects only to vetted addresses on ports 80 and 443, and never intercepts TLS.

## Install

Release archives are published on [GitHub](https://github.com/chezhenkie/uuuuummmmm-web-container/releases).

| Asset | Contents |
|---|---|
| `web-container-<version>-x86_64-windows.zip` | `webmoat.exe`, `gatehouse.exe`, `LICENSE` |
| `web-container-<version>-x86_64-linux-gnu.tar.gz` | `webmoat`, `gatehouse` for Linux x86_64 glibc, `LICENSE` |
| `webmoat-container-<version>-x86_64-docker.tar` | container image archive; image ID matches the digest pinned in the release definitions |
| `RELEASE.md` | Release notes |
| `SHA256SUMS` | Checksums of the other assets |

1. Create the container network once: `docker network create webmoat-net`.
2. Load the container image: `docker load -i webmoat-container-<version>-x86_64-docker.tar`.
3. Unpack the host archive and run `webmoat install` and `gatehouse install` from the unpacked folder (add `--no-autostart` for bridge-managed roots).
4. Mint a client token: `gatehouse token mint --client <name>`; add `--out tokens/local.token` when using the stdio shim.

Config is created once by the installer and edited by the operator; running binaries never rewrite it.
On Docker Desktop, set VM resources first and start the engine with `docker desktop start`; the egress listener binds loopback and the container reaches it through the Docker forwarder, so no firewall rule is needed.
The project writes no firewall rule, asks for none and never elevates.
Model settings are `model.endpoint`, `model.name` and `model.key` in webmoat config; the key lives in an environment variable or a key file and never enters the container.
A missing key makes a task fail with reason `no_model_key`.

## Requirements

- Docker is the only container runtime; the operator creates `webmoat-net` once.
- Release archives cover Windows x86_64 and Linux x86_64 glibc.
- A local OpenAI-compatible model endpoint answers `ask` records; `webmoat` calls it with the operator's key.
- The stack runs local only: no external service, cloud API or hosted Firecrawl service is used.

## Documents

| Read | For |
|---|---|
| [Specification overview](docs/specsheet/00-overview.md) | Index and reading order for specs 00-10 |
| [System plan](docs/specsheet/01-system-plan.md) | Zones, components, capability categories, task flow, network and lifetime |
| [webmoat](docs/specsheet/02-webmoat.md), [gatehouse](docs/specsheet/03-gatehouse.md) | Host binary behaviour, config, routes and files |
| [Firecrawl container](docs/specsheet/04-firecrawl-container.md), [browser runtime](docs/specsheet/05-browser-runtime.md) | Image inputs, target stack and Playwright control surface |
| [Prompt injection defense](docs/specsheet/06-prompt-injection-defense.md) | Stages, rules, caps and baselines |
| [MCP surface](docs/specsheet/07-mcp-surface.md), [traffic hashing](docs/specsheet/08-traffic-hashing.md), [files and writes](docs/specsheet/09-files-and-writes.md) | Agent-facing surface, `bodyHash` carriers and write inventory |
| [SearXNG](docs/specsheet/10-searxng.md) | Local metasearch in the container: role, config profile, build, screening and verification |
| [Firecrawl and Playwright research](docs/firecrawl-info/README.md) | Verified upstream stack, local features and bundled Playwright |
| [SearXNG research](docs/searxng-info/README.md) | Verified upstream SearXNG stack, API, settings and container build |
| [Failure report](ARCHITECTURE-FAILURE-REPORT.md) | What the fetch-only build missed and the direction behind the rebuild |
| [Decision record](AGENT-NOTES-WEBCONTAINER.md) | Cross-cutting service, prompt defense, network and deployment decisions |
| [Prompt injection defense methods](prompt-injection-defense/README.md) | Methods, fixtures, results and tools |
| [Ad and malware blocker research](docs/blocklist-research/README.md) | Provider evidence |
| [Web ask and result flow](docs/web-ask-result-flow.html) | Diagram of the built task flow |
| [Changelog](CHANGELOG.md), [future goals](docs/FUTURE-GOALS.md) | Version history and parked ideas |

## Files

| File | Purpose |
|---|---|
| `src/crates/`, `src/bins/` | Rust workspace: shared crates and the `webmoat` and `gatehouse` binaries |
| `container/` | Container image inputs: entrypoint, s6 services, Playwright patch, build script and `build.lock` |
| `docs/specsheet/` | Specifications 00-10 |
| `docs/firecrawl-info/` | Verified Firecrawl and Playwright research |
| `docs/searxng-info/` | Verified SearXNG research |
| `e2e-smoke-tests/` | Smoke runners and fixtures |
| `prompt-injection-defense/` | Prompt injection defense tools, fixtures and baselines |
| `tools/` | `check-docs.py` and `release.py` |
| `.github/workflows/` | Rust checks, docs check, container build and release workflows |
| `audit/` | Closed audit records |

## Check

From the repository root:

```bash
cargo test --workspace --locked
python tools/check-docs.py
python tools/release.py check v0.7.0
```

Container images are built and verified by the GitHub Actions workflows in `.github/workflows/`; see [container/README.md](container/README.md) for image inputs and build details.

## License

MIT, see [LICENSE](LICENSE).
