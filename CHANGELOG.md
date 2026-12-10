# Changelog

## Unreleased

### Changes

* Specifications for webmoat, gatehouse, a managed service process and the MCP server, the Firecrawl container image, the folded system plan, and the browser runtime note.
* Published map built from `docs/index.html`, with the README crop in `docs/assets/`.
* Architecture audit in `audit/architecture-audit.md`, with open decisions for the architecture discussion.
* Plain names throughout the repository, and a binding rule against importing jargon names from sibling projects.
* Repository layout: license, changelog, ignore and attribute rules, a docs check script, and a CI workflow that runs it.
* Synced to relay 0.7.9 and the bridge lane: the webmoat container allow-or-forbid decision before webmoat starts, the repeated-demand rule, toolchain and host-browser resource leases, and the traffic-integrity constraints for webmoat, with no gate client and no hash field built.
* Absorbed the two agent sync notes (relay 0.7.9 lane detail, bridge data matrix, per-surface traffic-integrity rules and build order) into the agent notes, and deleted the note files.
* Fleshed out the screening mechanism in spec 02 section 9 (matching, decode expansion, spans and counts, fixture baseline) from the sample prompt-injection scanner's pattern families, mapped onto S1 to S11 with severities and actions unchanged.
* Added research pattern families, multi-slot bounded patterns, multi-copy and structural scanning, link analysis in code, tiered unicode handling and fixture seed sources to spec 02 section 9, severities unchanged.
* Added the `e2e-smoke-tests/` folder mirroring the ntfy layout, holding smoke runners and their tools outside `tools/`.
* Added the root `prompt-injection-defense/` folder holding all screen tools, fixtures and results, with the sample scanner moved in as a local reference tool, and a root `scratch/` folder for temporary work.
* Added `BUILD-PLAN.md` in the root sequencing the build in seven phases, and brought the agent notes current as the entry read point: build plan pointer, workspace and folder layout, and the zero-touching-points rule for sibling UI projects.
* Removed every external forwarder and start-requester role from specs 00 to 03, the map and the audit, leaving direct loopback in both modes and no such role named in the tracked tree.
* Corrected the bridged start model: the bridge is the only boot process and parent of the environment, neither binary starts at boot by default, both bridged start forms are open pending per-service policy decisions, and a child starting its own subprocess is a declared exception only.
* Restated the start model on its TTL basis: the bridge starts the relay sleeper first, every other service is stopped by default until a wake or a demand starts it, and expiry values with wake triggers are the open decisions.
* Stated the on-demand rule without exemptions: container, webmoat and gatehouse alike start only on demand in bridged mode and are shut down by the bridge when their time expires, superseding gatehouse's current null expiry.
* Recorded the first web ask starting the whole stack through the relay lane (`bridge:web`): agent tool posts it, the bridge polls the relay inbox, decides, starts the whole stack and answers on the lane, then shuts the whole stack down at TTL expiry.
* Recorded first-web-ask progress answers: hold on while starting locally, and hold on, it will take a while for a stack on a sleeping peer after Wake-on-LAN and a peer-bridge start.
* Recorded the relay lane client facts for the first web ask that starts the whole stack: no relay dedupe of interim answers, bridge-side id and ack discipline, deliverability refusal, four-worker 503 behaviour with 35 s timeouts, and the token and fresh-root bootstrap windows.
* Recorded the bridge producer answer: the `bridge:web` inbox entry itself starts the stack with no relay wake recorded, interim answers are repeated status-only response envelopes, ack follows final delivery only, gate refusal starts nothing, and the whole-stack TTL duration stays open behind the `<gatehouse-ttl-ms>` placeholder.
* Stated webmoat as the bridge's only correspondent in the agent notes, with gatehouse holding no bridge contact in either mode.
* Decided and integrated step 1 names and step 2 technology choices: gatehouse replaces the old binary name, crates nest under crates/ and bins/, Tokio with axum on hyper and reqwest with rustls, rmcp in gatehouse-mcp, scraper and unicode-normalization in webmoat-screen, and webmoat-model as the model adapter. The bridge-side rename is recorded at foton-bridge commit 98783e1.
* Decided and integrated step 3 common process shape: installer copy and previous-copy rules with install and remove exits 0, 2 and 4, one root per binary with the --config parent rule, lock and endpoint forms confirmed, strict config with the installer-written gatehouse forward path, fixed status row values, stop pid and exe verification, ensure-only startup entries, managed marker by presence, and log-file-only run output.
* Decided and integrated step 4 gatehouse contract: MCP wire surface and entry limits confirmed, token store and token CLI with best-effort reload, gatehouse config block and reload list confirmed, forward client and admission mapping confirmed with URL normalization left to webmoat intake, task records and result cache confirmed, transport-only quotas in gatehouse, and the stdio shim re-reading config and shim token on every call instead of at start.
* Decided and integrated step 5 webmoat contract: config block and reload list confirmed, intake and admission order confirmed with URL normalization and host rejection at webmoat, queue and batch formation confirmed, spool writes and caps confirmed, the spool result carrying one page entry per requested URL with per-page errors dropping the page, egress destination policy confirmed, screen seam confirmed, packet and model call confirmed, quotation verification with code-shaped process warnings, record-v1 outcomes and caps confirmed with timeout, nav and blocked added as failed reasons, and the standalone container lifecycle confirmed from the declared definition.
