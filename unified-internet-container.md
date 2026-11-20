# Unified internet access container

One container that holds everything which touches the public internet: a few browsers, Playwright and a Firecrawl server. It holds nothing else. No agent, no model key, no credential and no business logic. A standalone multitask proxy, with its lifetime governed by the bridge, is the only way out. The gate application, a single Rust binary outside the container, holds the secrets and screens content, and passes work between the container and the agents.

## Purpose

Research work arrives as subtasks: fetch these pages, answer this question, return quotations and links. The container fetches. The gate application screens what came back and decides what reaches an agent. The agents never reach the internet directly.

## Topology

Three zones.

The container is the untrusted zone. It renders pages, runs Firecrawl and Playwright, and reaches the internet only through the proxy.

The gate application is the trusted zone. It holds the model keys, screens content, and is the only process that speaks to both the container and the agents. It is a single binary, split into isolated crates, and it is supervised by the bridge like the other long-lived services.

The proxy is a standalone multitask service. It runs outside the container and the gate application, keeps its own configuration and rules, and is a component of neither. The bridge supervises it and owns every TTL decision, including expiry; start, health and the restart budget follow the rules for other long-lived services. Other services on the host are separate clients with their own host lists. One process means one log and one place to watch, and it keeps the container from holding a route out of its own.

The agents sit outside both. They talk to the gate application, never to the container and never to a remote host. Other local services that need the internet are separate clients of the proxy.

The container's network rules allow exactly one destination: the proxy port. Direct connections to port 80 and 443 are dropped, and DNS is answered only by the proxy, with external resolvers blocked. Normal browsing inside the container works because the proxy carries it; anything that tries to leave by another path fails.

## Why the agent stays outside

An agent with internet access and a model key is the combination an injected page needs: a reader that can be instructed, a credential worth taking, and a channel to send it. Putting OpenCode in the container would create exactly that, while placing the filter and the secrets in the same zone as the browser that a page can exploit.

Keeping the agent outside removes the target and the channel in one move. The container then has nothing worth stealing and no way to act on an instruction; the worst it can do is return malicious text, which the gate application screens before any agent reads it.

This is also why the container does not carry the injection scanner: a filter inside the zone it filters is advice, not control.

## Base image

Minimal Ubuntu 26.04, headless. No desktop, no X server, no display manager: the browser runs headless and screenshots are files, so a graphical stack would add image size and idle processes without serving this workload.

The base consumes no meaningful CPU at idle. Threads are consumed by the browser: Chromium runs a process per site and per renderer, and capture throughput stops improving at roughly four cores while memory becomes the limiting factor. Two to four vCPUs and six to eight gigabytes of memory fit this workload.

Visual checks of local pages run on the host browser, so nothing inside the container needs a display.

## Components

| Component | Role |
|---|---|
| Chromium based browser | renders pages for Firecrawl and for Playwright screenshots |
| Playwright | drives the browser; takes the executable path from configuration |
| Firecrawl | crawl and scrape service with Markdown output, self-hosted |
| Proxy | standalone multitask service; the container's only route out; host list per client |
| Gate application | credential holder, content screen, router to agents; supplies the container's host list |

Firecrawl is the heaviest piece: an API service, a worker, Redis and a browser worker. Where crawl queues and Markdown conversion are not needed, the browser plus Playwright covers the same fetching with far less surface. The container has room for both because they share the browser.

The gate application is specified in its own document. This one describes only its place in the flow: it holds the model keys, supplies the container's host list, and is the only source of content for the agents. The proxy is the only egress path, and the gate application is one of its clients.

## Network behaviour

Outbound access is ordinary HTTP and HTTPS, carried by the proxy. Firecrawl and Playwright are configured with the proxy address and cannot connect without it, because the host firewall drops their direct attempts.

The proxy allows a list of hosts and refuses the rest, logging both outcomes. The list is per client: the container's holds the scraping targets, the package registries used during the build, and nothing else, while another service on the same proxy has its own list. A refused host is visible in the log with the requested name, which makes a misconfiguration and an attempted exfiltration look the same until it is read.

For this container the proxy applies destination policy and nothing more. It does not read page bodies and it is not the injection filter; that screen runs inside the gate application on the returned bytes, where it can attach warnings to a packet.

No TLS interception. The proxy tunnels HTTPS after checking the target host name, so it sees names and byte counts, not page content. Screening happens on the returned bytes inside the gate application. Terminating TLS would break certificate pinning and place the proxy inside the trust boundary of every site, which is a poor trade for content it already receives in clear form.

Inbound traffic: nothing is published from the container. It reaches out through the proxy and returns its results to the gate application.

## Content pipeline

Fetching produces raw bytes inside the container. The bytes go to the gate application, which decodes, cleans, screens and packages them. The agent receives a packet, never a page.

Screening, in order:

1. Decode with an explicit charset, falling back to UTF-8 with replacement.
2. Drop script, style, iframe, object, embed and SVG payloads. Visible text remains. Hidden text is kept apart and marked, because hiding is a signal.
3. Remove zero-width characters, bidirectional controls and the Unicode tag block, and report how many were removed.
4. Normalise whitespace, cap the length and record the truncation.
5. List links apart from prose, so a URL cannot pose as a sentence.
6. Detect injection markers: instructions addressed to a model, "ignore previous" families, HTML comments carrying instructions, near-invisible text, long base64 runs and markdown image URLs with query parameters.
7. Attach provenance: final URL, redirect chain, status, content type, sizes and every warning.

The packet is JSON with separate fields for text, links, hidden text, warnings and provenance. The agent reads the packet with its warnings attached, so a result that carries injection markers can be withheld, downgraded or reviewed rather than trusted.

## Output path

Nothing leaves the container except a fetch result addressed to the gate application. The gate application decides what leaves the trusted zone and in which shape: a fixed record with an answer, quotations with source URLs from an allowlisted set of hosts, inherited warnings and hard length caps. HTML, images and free markdown are not forwarded, because they carry data that filters read poorly.

The gate application keeps the model keys and makes the model calls. The container never sees a credential, and the agents never see raw fetched bytes.

## Injection handling

No screen detects every injected instruction. The design assumes some hostile text arrives and limits what it can do.

1. No agent sits inside the container, so fetched text cannot issue an instruction to anything with tools.
2. The screen marks suspicious content and keeps its flags attached to the packet through the whole pipeline, so the gate application can withhold or downgrade a result whose source carried warnings.
3. The screen is a filter with a measured miss rate, not a certificate. The fixture set in the verification section exists to keep that rate visible.
4. The proxy bounds destinations, which makes exfiltration a matter of reaching an allowlisted host rather than any host.
5. The agent's prompt marks fetched text as data, and the packet structure keeps text, links and warnings apart, so an instruction cannot masquerade as metadata.

## Runtime isolation

- Rootless container, no privileges, all capabilities dropped, `no-new-privileges`.
- Read-only root filesystem; temporary directories as tmpfs.
- One bind mount or one result channel to the gate application. No home directory, no repository, no container socket, no host credentials.
- Memory, CPU and process limits, so a runaway browser cannot starve the host.
- The browser profile lives in tmpfs and disappears with the container.
- No task data survives the container's life. The bridge's TTL policy sets that life; a fresh instance per task or per batch is the strict case.

The container is not a virtual machine. The kernel is shared, so a kernel exploit leaves it. Treat it as containment of ordinary compromise, which is what a browser in the internet path produces, not as a boundary against a targeted attacker.

## Image and build

Base: minimal `ubuntu:26.04`, pinned by digest. The Chromium and Playwright dependency chain expects glibc, which is the practical reason Alpine is not used.

Build stages:

1. System packages for the browser and for Firecrawl, from pinned Ubuntu repositories.
2. Node and the Playwright package at fixed versions.
3. The browser from a pinned package source or portable build at a fixed path, with the Playwright configuration that points at it.
4. Firecrawl services from pinned images or a pinned source tag.
5. A build-time smoke test: render a local data URL, write a PNG, compare its size against a threshold, and fail the build below it.

Versions are pinned and the finished image is referenced by digest. The build runs detached with logs, since it exceeds a minute.

## Task flow

1. The gate application accepts a subtask from an agent: URLs or a query, a budget, a deadline and the output schema.
2. A container is started with the task mounted or posted, its lifetime set by the bridge's TTL policy, and it fetches through the proxy.
3. Results return to the gate application, which screens them and builds packets.
4. The gate application makes the model calls, or hands packets to the agents according to its own policy.
5. The container ends under the bridge's TTL, and the gate application keeps the audit record until it is cleared.

## Failure modes

- Proxy down: every fetch fails fast, and the bridge reports the service down. This is intended, since a permissive fallback would defeat the design.
- Host list too narrow: pages load without their subresources, and the log names each denied host.
- Browser crash under memory pressure: the task fails with a report; the container is recreated rather than repaired in place.
- Screen unavailable: the task stops rather than passing unscreened content onward, because the screen is the only barrier before an agent.
- Container returns a malformed or oversized result: the gate application rejects it, logs the reason and keeps the task marked failed rather than partially successful.

## Verification checklist

- A direct connection from inside the container to a public address fails, and the log shows the drop.
- A request for an allowlisted host succeeds through the proxy.
- A request for an unlisted host fails with the name recorded.
- The proxy serves a second client under a different host list, and the container's list stays narrower than that client's.
- The proxy log holds names and byte counts, and no page content.
- The container holds no model key: its environment, its mounts and its image contain none.
- The root filesystem reports read-only, and only the task path is writable.
- Resource limits hold under a deliberate browser loop.
- The screen fixture set, at least twenty samples across the categories above, produces the expected flags, with misses recorded as a baseline.
- A packet carries provenance, warnings and truncation markers for a page that triggers each.
- The agent-facing record refuses a secret-shaped string, an oversized field and a non-allowlisted source URL.
- The image builds twice from the same pins and yields the same digest.

## Open decisions

1. Firecrawl in the first build or added later. The browser and Playwright cover fetching; Firecrawl adds crawl queues and Markdown at the cost of Redis and a worker.
2. Result channel: a shared spool directory with a schema check, or an HTTP endpoint on the gate application. The spool is simpler to inspect; the endpoint makes the boundary explicit and needs a local port on the host.
3. Container lifetime under the bridge's TTL policy: per task, which gives a clean state each time, or long-lived, which keeps browser caches warm and saves startup time. The policy is set in the bridge; the container does not choose it.
4. Screen strength in the first version: deterministic rules only, or rules plus a model classifier. The fixture set should decide, not preference.
5. Whether the browser may execute scripts from fetched pages at all, or whether scripting is enabled per task. Static pages need no scripts; application pages usually do.
6. Container lifecycle interface: the bridge owns supervision and TTL, so the gate application needs a way to hand over a task and receive results, and an expiry in the middle of a task has to produce a defined failure. The interface stays open: the image and the screen can be built without it, and the gate application cannot be completed until it is settled.
