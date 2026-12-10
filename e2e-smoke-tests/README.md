# End-to-end smoke tests

This folder holds the end-to-end smoke runners and the tools each runner needs, following the ntfy layout. Build and check utilities stay in `tools/` (for example `tools/check-docs.py`); anything that exercises the built stack end to end, and any experiment harness run against it, lives here instead.

No runners exist yet: this repository is specification-only, with no binaries and no built container image. The runners and their tools arrive here with the first build, entered through `run-windows.ps1` and `run-linux.sh` at this folder root, as in ntfy.

## Planned checks

| check | proves |
|---|---|
| `container-smoke` | The image builds from `container/`, its healthcheck reports healthy, and both engines (ungoogled Chromium and Firefox) render the test page inside the ready timeout. The build smoke test writes one PNG per engine; the runtime captures no screenshots. |
| `spool-roundtrip` | A task file written to `spool/in/` is read by the container entrypoint and a result file appears in `spool/out/` by `.part` rename, within the spool caps, with malformed and oversized results rejected. |
| `egress-only` | Direct port 80 and 443 from the container are dropped, the container has no resolver, and page fetches succeed only through webmoat's egress listener. |
| `standalone-roundtrip` | `web-agent` admits a task over MCP, forwards it over loopback to webmoat, and returns the screened `record-v1` to the client, with a running task polled until its record is cached. |
| `screen-fixtures` | The fixture set of spec 02 section 9 runs against the screen: per class, hits, misses and false positives against the versioned baseline. The fixtures, experiment tools and results live in `prompt-injection-defense/` at the repository root; this check invokes that runner. |

## Notes

Prompt-injection tooling, fixtures and results live in `prompt-injection-defense/` at the repository root by design. The sample scanner there (`tools/sample-scanner/`) is a local reference basis only: gitignored, excluded from the docs check, and never edited in place.

Exit code convention follows ntfy: 0 means every check passed, 1 means at least one failed, 2 means the setup or an argument was wrong.
