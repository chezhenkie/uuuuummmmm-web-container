# End-to-end smoke tests

This folder holds the end-to-end smoke runners and the tools each runner needs, following the ntfy layout. Build and check utilities stay in `tools/` (for example `tools/check-docs.py`); anything that exercises the built stack end to end, and any experiment harness run against it, lives here instead.

The `container-smoke`, `spool-roundtrip`, `egress-only`, `standalone-roundtrip` and `screen-fixtures` runners and their tools live here now, entered through `run-windows.ps1` and `run-linux.sh` at this folder root, as in ntfy. Usage is `run-windows.ps1 [check]` and `run-linux.sh [check]`, with `container-smoke` the default.

## Checks

| check | proves |
|---|---|
| `container-smoke` | The built image from `container/` started by its pinned digest under the previous runtime (Docker pin and smoke pending), its healthcheck reported healthy inside the ready timeout, and both engines (ungoogled Chromium and Firefox) rendered the test page. The smoke writes one PNG per engine; the shipped runtime captures no screenshots. |
| `spool-roundtrip` | webmoat writes the batch and task files to `spool/in/` before the start, the real image entrypoint reads them and a complete result file appears in `spool/out/` by `.part` rename within the spool caps, webmoat reads and screens it to the model stage and deletes every file in the spool input and output folders, and malformed and oversize results from a fake container definition complete `failed` with reasons `spool` and `oversize`. Shipped as `spool-roundtrip.sh` with `smoke/spool-check.py`, `smoke/serve-spool-page.mjs` and `smoke/fake-container.sh`; In this harness the proxy env is stripped from the scratch definition (`smoke/spool-check.py` `strip-proxy-env`) so the in-container test page is fetched direct, and the egress listener binds loopback only in this runner; `egress-only` proves the shipped proxy-env path (Docker run pending). |
| `egress-only` | Direct port 80 and 443 from the container have no route on the internal container network, the container has no resolver, and page fetches succeed only through webmoat's egress listener. |
| `standalone-roundtrip` | `gatehouse` admits a task over MCP, forwards it over loopback to webmoat, and returns the screened `record-v1` to the client, with a running task polled until its record is cached. Shipped as `standalone-roundtrip.sh` with `smoke/standalone-check.py`; on the shipped Windows shape it runs the Windows `webmoat.exe` from the stable `scratch/egress-root` root through the tight firewall rule and the internal container network, fetches the public page through the egress listener, and drove the real stack twice under the previous runtime (Docker run pending): raw JSON-RPC over HTTP with a minted bearer token, and the `gatehouse mcp` stdio shim spawned as an agent client spawns it. Each drive asks (the runner sets `askWaitMs` to its minimum, so `ask` returns the running task id), polls `result` to the record, and confirms the second read answers `not_found` `consumed`. |
| `screen-fixtures` | The fixture set of spec 06 runs against the screen: per class, hits, misses and false positives against the versioned baseline. The fixtures, experiment tools and results live in `prompt-injection-defense/` at the repository root; this check invokes that runner. Shipped as `screen-fixtures.sh` with `smoke/screen-fixtures-check.py`; it invokes `prompt-injection-defense/tools/run-fixtures.py` under the Linux entry point, writes the generated record to its scratch workdir so no versioned record is overwritten, and compares its per-rule table against `baseline-v1-2026-12-11.md`. |

## Notes

Prompt-injection tools, fixtures and results live in `prompt-injection-defense/` at the repository root by design. The sample scanner there (`tools/sample-scanner/`) is a local reference basis only: gitignored, excluded from the docs check, and never edited in place.

Exit code convention follows ntfy: 0 means every check passed, 1 means at least one failed, 2 means the setup or an argument was wrong.
