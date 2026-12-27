# End-to-end smoke tests

This folder holds end-to-end smoke runners and the tools each runner needs. Build and check utilities stay in `tools/`; anything that exercises the built stack end to end or experiments against it lives here. The runners are entered through `run-windows.ps1` and `run-linux.sh` at this folder root with usage `run-windows.ps1 [check]` and `run-linux.sh [check]`, default `container-smoke`.

These checks prove the current v0.7.0 fetch-only stack and the rejected container scope. They do not prove the full Firecrawl platform or browser control required by the rebuild; target verification is defined in [../docs/specsheet/04-firecrawl-container.md](../docs/specsheet/04-firecrawl-container.md) and [../docs/specsheet/05-browser-runtime.md](../docs/specsheet/05-browser-runtime.md).

## Checks

| Check | Proves |
|---|---|
| `container-smoke` | The pinned image starts by Docker digest, reaches healthy inside the ready timeout, and both engines (ungoogled Chromium and Firefox) render the local test page. `png-check.mjs` launches Playwright directly to write one PNG per engine; correction: the shipped runtime and spool entrypoint capture no screenshots. Checks the spool result has one page entry, `resolv.conf` lists no usable nameserver, and exit 0 on end marker. |
| `container-contract` | Starts the pinned image on a scratch spool, serves `smoke/contract/` pages inside the container on loopback, fetches every page through the entrypoint in both engines and checks result files. Proves the body carries title element text, input value and placeholder, cite, aria-describedby targets, SVG desc/title/text/foreignObject, stylesheet and inline hiding markup, JSON-LD and microdata text and multi-turn prose; `hidden[]` carries inline hidden markers and existing attribute carriers only. Computed-style hiding, new carriers, SVG text and structured-data text are absent from `hidden[]`. |
| `spool-roundtrip` | webmoat writes batch and task files to `spool/in/`; the real image entrypoint reads them and writes a complete result file in `spool/out/` within spool caps (`.part` rename); webmoat runs the screen to the model stage and deletes every spool file; malformed and oversize results from a fake container definition complete `failed` with reasons `spool` and `oversize`. |
| `egress-only` | Name resolution inside the container fails and page fetches succeed through webmoat's egress listener; on Docker Desktop the listener binds loopback and is reached as `host.docker.internal`. |
| `standalone-roundtrip` | Gatehouse admits a task over MCP, forwards over loopback to webmoat and returns a screened record; raw JSON-RPC with minted bearer token and the `gatehouse mcp` stdio shim each ask, poll `result` to the record, and confirm the second read answers `not_found` `consumed`. On the shipped Windows shape the live model key is missing, so the live check ends `failed/no_model_key`; no answered record is produced without a model key. |
| `screen-fixtures` | Fixture set of spec 06 runs against the screen: hits, misses and false positives against versioned baseline `baseline-v3.md`; generated record goes to scratch workdir, no versioned record overwritten. |

## Notes

Prompt-injection tools, fixtures and results live in `prompt-injection-defense/` at repository root. The sample scanner there is a local reference basis only: gitignored, excluded from docs check, never edited in place. Exit code convention: 0 every check passed, 1 at least one failed, 2 setup or argument wrong. Entry points enforce that for missing Docker binary (both exempt `screen-fixtures` which uses no Docker), and runners define setup exit 2 paths including `container-smoke` and `container-contract` for Docker unreachable or missing pinned image.

The current `container-smoke` and `container-contract` checks cover only the fetch-only capture path. They do not cover the full local Firecrawl stack, direct browser control, sandbox enforcement, artifact caps or session lifecycle; those checks must be added with the rebuild.
