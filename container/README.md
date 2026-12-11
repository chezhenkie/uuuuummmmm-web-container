# Firecrawl container image build

This folder holds the image build for the disposable Firecrawl container, kept apart from the host code. The image specification is normative in [04-firecrawl-container.md](../docs/specsheet/04-firecrawl-container.md): Ubuntu base by digest, Firecrawl built from a pinned release, Node.js 22 LTS, Playwright 1.58.1, pinned ungoogled Chromium and Playwright Firefox, Redis, RabbitMQ and PostgreSQL under s6-overlay, and the spool entrypoint.

No build files exist yet and no image is built. The host stack (Phases 1 and 2) is built; the image build arrives here in phase 3 of `BUILD-PLAN.md`, with exact patch versions and checksums in `build.lock`, two builds producing one digest as the evidence, and the service-trimming measurement recorded there. No Python runs in the runtime image; a build stage may use python3 only to compile a pinned native Node module if the phase 3 build shows one needs it.

The container holds Firecrawl, Playwright, ungoogled Chromium and Firefox, and no agent, model key, credential, screen code or task record. Its only route out is webmoat's egress listener, direct 80 and 443 are dropped, and it has no resolver. The healthcheck reads the tmpfs heartbeat and `/spool/in` and never renders a page.
