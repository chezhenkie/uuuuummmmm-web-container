# Audit record: web-container 0.1.0

Status: open (step 0 pre-prep complete; step 1 not started).
Authority: `audit/audit-process-manual.md`.

## Scope

Component boundary: the shipped stack as it builds and runs together.

- Host binaries `webmoat` and `gatehouse` built from `src/bins/webmoat`, `src/bins/gatehouse` and the workspace crates under `src/crates/`.
- Installer-generated files, startup entries and bridge definitions written by both binaries.
- Built artifacts checked in step 1 (binary hash and format header).
- Container image definition and runtime scripts under `container/`.

Explicitly out of scope for the code pass: `e2e-smoke-tests/` runners (development verification tooling, not shipped with an install), `tools/check-docs.py`, `prompt-injection-defense/` fixtures, results, research and guides (the screen code under `src/crates/webmoat-screen` is in scope), `docs/` and the published map (checked by the step 0 docs check and the step 2 document cross-check), `audit/`, `kanban/` and `scratch/`.

The tree is frozen from the start of step 1 until plan acceptance; only reproduction tooling outside the audit folder may be added in that window.

## Passes (step 1)

Four lenses in every pass: Security, Compliance (code-promised rules only), Performance, Quality.

| Pass | Component boundary |
|---|---|
| A | webmoat service crates and binary: `src/bins/webmoat`, `webmoat-intake`, `webmoat-queue`, `webmoat-spool`, `webmoat-egress`, `webmoat-runner`, `webmoat-model`, `webmoat-bridge`, `webmoat-blocklist` |
| B | webmoat-screen crate: `src/crates/webmoat-screen` including `data/multilingual-slots.tsv`, example and tests |
| C | gatehouse service crates and binary: `src/bins/gatehouse`, `gatehouse-tokens`, `gatehouse-tasks`, `gatehouse-forward`, `gatehouse-mcp` |
| D | shared webstack crates: `webstack-core`, `webstack-types`, `webstack-definition`, `webstack-control`, `webstack-hash` |
| E | container image and scripts: `container/` (Containerfile, build.sh, build.lock, entrypoint, init-proxy, healthcheck, s6 tree, patch, package files) |

Step 1 reads code and scripts only; no handoff, spec, changelog or design doc. Step 2 runs the document cross-check over the whole scope; steps 3 to 5 run once.

## Findings

### Critical

### High

### Medium

### Low

### Note

## Step 1 auxiliary checks

Artifact check: pending (built binary hash and format header, checked against the built artifact or a run).

Layer check: pending (every wrapper, script, task, shim, legacy cleanup and generated file with its writer, consumer and failure prevented).

## Step 0 pre-prep record

Docs check: `python tools/check-docs.py` PASS after the fixes.

Doc-to-code fixes in step 0:

- `docs/specsheet/02-webmoat.md`: endpoint verification sentence matches code (stop and reload verify the lock pid, endpoint pid and lock exe; cancel checks the endpoint pid is alive); the reload structural list includes `screen`.
- `prompt-injection-defense/3tier-defence-development.md`: hidden decode partition stated against the 64 KiB / 128-candidate max total.
- `e2e-smoke-tests/README.md`: screen-fixtures baseline name is `baseline-v3.md` (owner-approved edit naming that file under the dated-name rule).

Workspace: old `scratch/closeout` logs and `prompt-injection-defense/tools/__pycache__` removed; `git gc --prune=now` run; branches, tags, stash and worktrees checked.

Git state at opening: base commit `eac4659` synced with `origin/master`; the step 0 doc-fix commit follows, then this record commit.
