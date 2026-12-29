# Changelog

## Unreleased

### Fixed

* Container entrypoint hidden-text extraction parses HTML directly with pinned `parse5` 8.1.1 and `parse5-htmlparser2-tree-adapter` 8.0.2 instead of `cheerio` 1.2.0, clearing the Dependabot alerts for `parse5` and `domutils`; extraction output is unchanged on the fixture battery and two consecutive low surrogates no longer crash the parser. The pinned image still ships the older entrypoint packages until it is rebuilt and the digest re-pinned.

## v0.7.0

### Added

* `webmoat` and `gatehouse` binaries for Linux x86_64 (glibc) and Windows x86_64, with standalone and bridged modes and the `install`, `remove`, `ensure`, `run`, `status`, `stop`, `reload`, `check`, `cancel` and `version` commands.
* `gatehouse` MCP server at `/mcp` with `ask` and `result` tools, the `gatehouse mcp` stdio shim, the `gatehouse token` commands and hashed client tokens.
* `webmoat` task pipeline: intake, per-client queues and batches, spool exchange, egress proxy with destination vetting, model call, deterministic prompt injection defense and quotation-checked records.
* Prompt injection defense profiles `cheap`, `standard` and `max` covering rule classes S1 to S11, with hidden-text collection, decode budgets, link destination checks and multilingual slot checks in the max profile.
* Disposable Docker container image with the patched Playwright services, ungoogled Chromium, Firefox, spool entrypoint, proxy setup, healthcheck and s6-overlay supervision.
* Operator ad and malware blocker with premade providers, custom HTTPS feeds and the `webmoat blocklist` commands.
* `bodyHash` head field on the gatehouse to webmoat loopback hop and on gatehouse `/mcp` requests and replies.
* Release workflow for `v*` tags publishing Windows and Linux archives, the container image archive and `SHA256SUMS`.
* Specifications, published map, flow diagram, prompt injection defense fixtures, baselines, pilot records and audit record.

### Changed

* Prompt injection defense caps raised to 16 MiB visible text per source, 1 MiB hidden text, 1000 links and larger decode containers, with no visible text truncation on accepted pages.
* Container runtime is Docker only, with `webmoat-net` created once by the operator and `container.memoryMiB` required in config.
* Control endpoints accept one request per connection with `Connection: close`, request deadlines and declared size caps.
* Installers rewrite bridge definitions on every install and container definitions pin the image by digest.

### Fixed

* Applied the audit fixes across the binaries, egress, prompt injection defense and container: lock before spool sweep, bounded stop cleanup, durable task records with evicted and expired reasons, partial source handling; egress address vetting, ad and malware blocker feed redirect refusal, fresh-enable semantics and loopback clients bypassing environment proxies; token store reload, shim retry and body-hash validation.
* Container and prompt injection defense fixes: non-root user, Firefox content sandbox enabled, startup failure exit codes propagated, pinned Firefox tree and cheerio version, hidden budget priority, content-type routing, bounded rescans, strict base64 decoding, span and offset corrections and response size caps. Correction: Chromium runs with Playwright's default `--no-sandbox` injection because the service never passes `chromiumSandbox: true`; the earlier browser sandbox claim was false.
* Both binaries print the workspace package version from one source in `version`, status rows and MCP server info.
