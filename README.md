# web-container

Screened web access for agents. An agent sends `gatehouse` a question and up to five URLs. `gatehouse` forwards the task to webmoat, which sends it to a disposable Docker container running Firecrawl's Playwright service with ungoogled Chromium and Firefox; that service fetches the pages and returns their HTML; webmoat screens the returned text, makes the model call and builds the record; `gatehouse` returns a short, quotation-led record.

[![Map of the web-container processes, crates and protocols](docs/assets/web-container-part-shot.png)](https://chezhenkie.github.io/uuuuummmmm-web-container/)

[Open the full map](https://chezhenkie.github.io/uuuuummmmm-web-container/)

## Documents

- [specsheet overview](docs/specsheet/00-overview.md)
- [webmoat specification](docs/specsheet/02-webmoat.md)
- [gatehouse specification](docs/specsheet/03-gatehouse.md)
- [Firecrawl container specification](docs/specsheet/04-firecrawl-container.md)
- [decision record](AGENT-NOTES-WEBCONTAINER.md)
- [system plan](docs/specsheet/01-system-plan.md)
- [browser runtime note](docs/specsheet/05-browser-runtime.md)
- [prompt injection defense specification](docs/specsheet/06-prompt-injection-defense.md)
- [MCP surface specification](docs/specsheet/07-mcp-surface.md)
- [traffic-integrity hashing specification](docs/specsheet/08-traffic-hashing.md)
- [files and writes specification](docs/specsheet/09-files-and-writes.md)
- [prompt injection defense methods](prompt-injection-defense/methods.md)
- [architecture audit](audit/audit-archive/architecture-audit.md)
- [future goals](docs/FUTURE-GOALS.md)
- [prompt injection defense](prompt-injection-defense/README.md)
- [web ask and return result flow](docs/web-ask-result-flow.html)

## Releases

The first release is `v0.7.0`. The release workflow runs on `v*` tags and publishes one [GitHub release](https://github.com/chezhenkie/uuuuummmmm-web-container/releases) after checking the docs and version text, testing and building `webmoat` and `gatehouse` on Linux and Windows, and rebuilding the container image to confirm its digest matches the pin in the generated definitions.

| file | contents |
| --- | --- |
| `web-container-<version>-x86_64-windows.zip` | `webmoat.exe`, `gatehouse.exe`, `LICENSE` |
| `web-container-<version>-x86_64-linux-gnu.tar.gz` | `webmoat`, `gatehouse` (Linux x86_64, glibc), `LICENSE` |
| `webmoat-container-<version>-x86_64-docker.tar` | container image archive for `docker load -i`; the loaded image ID matches the digest pinned in the generated container definitions |
| `RELEASE.md` | release notes with the Added, Changed and Fixed sections |
| `SHA256SUMS` | checksums of the files above except itself |

Unpack the archive for the host, run `webmoat install` and `gatehouse install` from the unpacked folder (add `--no-autostart` for bridge-managed roots), then mint a client token with `gatehouse token mint --client <name>`. Load the container image with `docker load -i webmoat-container-<version>-x86_64-docker.tar`.

## MCP surface

The agent-facing surface is `gatehouse` over MCP. A remote client uses Streamable HTTP POST at the configured `mcp.bind` and `mcp.port`, path `/mcp`, with a bearer token. A local client can spawn `gatehouse mcp`, the stdio shim, which re-reads the config and `tokens/local.token` on every request and retries once after reloading on a 401.
Two tools exist: `ask` takes a query and, in the advertised schema, one to five URLs (query at most 2000 characters; runtime acceptance follows the operator `task.maxUrls` and `task.maxQueryChars` config caps, validated 1-10 and 1-4000, defaults 5 and 2000) plus an optional engine and returns the record, or a task id and state while the task is not done; `result` reads a task record once.
The request and response contract and the schemas are in [spec 03 section 6](docs/specsheet/03-gatehouse.md); discovery, naming and agent guidance are in [spec 07](docs/specsheet/07-mcp-surface.md). Every `/mcp` reply that carries a body carries a `bodyHash` HTTP head field over its exact bytes; a client listed in `mcp.requireHashClients` must send a valid field on every POST, while the direct stdio shim and other clients without the field remain accepted (spec 08).

What an agent host puts in front of the model is the server name, the two tool descriptions and, when a server supplies it, one server-level `instructions` string. This surface sends no instructions. OpenCode v2 names the tools `<server>_<tool>` (`gatehouse_ask`, `gatehouse_result`) and groups them under `tools.gatehouse` with Code Mode on, and it adds server instructions to the system prompt only when one arrives. It probes the 2026-07-28 revision first and falls back to the classic initialize handshake, which is the path this server supports, up to 2025-06-18.

The descriptions state what `ask` does; they do not say that it is the only web route. The agent host's own web tools stay available unless the host disables or denies them, and an MCP server cannot switch them off. Making the screened container the only route is agent-side policy, set in the host's tool permissions, its disabled-tool list or its agent instruction file. Every request that reaches `ask` is screened and recorded; a request made outside it is never seen by this stack.

In bridged mode the MCP server is not the way to start the stack. Gatehouse is down until the first web ask arrives on the relay lane `bridge:web`; then the bridge starts webmoat and gatehouse. The MCP tools cannot start the stack, because they are unreachable until it is up. After that start the surface behaves the same as standalone.

## Docker host

The engine runs before the first batch and the container network exists once, created by the operator:

```bash
docker network create webmoat-net
```

A missing network fails the standalone container start with `container_start` and names that command in the log. On Docker Desktop apply the VM resources first (Settings > Resources: the CPU and memory limits for the machine) and start the engine with `docker desktop start`.

## Firewall rule for the egress listener

On Docker Desktop the egress listener binds loopback: set `egress.bind` to `127.0.0.1:8899` and `egress.advertise` to `http://host.docker.internal:8899`. The container reaches it through the Docker Desktop forwarder, which connects from host loopback, so `egress.allowedSources` is `["127.0.0.1/32"]`, no prompt is raised and no firewall rule is needed. The browsers reach the internet only through the listener proxy configuration, and the container has no usable nameserver. The project itself writes no Docker configuration beyond the container definition.

The rest of this section is for a non-loopback bind only. webmoat writes no firewall rule, requests none and never elevates. For a non-loopback bind the administrator adds one narrow rule: the installed `webmoat.exe` (Windows) or the container bridge interface (Linux), TCP only, the egress port, the exact observed source address (never the advertise host and never a whole subnet), edge traversal blocked, with the adapter pin on a physical adapter.

### Linux (non-loopback bind, default-deny firewall only)

Many Linux hosts run no active firewall and need nothing. On a host that does, run only the line for its firewall:

```bash
nft insert rule inet filter input iifname "<container-interface>" ip saddr <observed-source> tcp dport 8899 accept
iptables -I INPUT -i <container-interface> -s <observed-source> -p tcp --dport 8899 -j ACCEPT
ufw allow in on <container-interface> from <observed-source> to any port 8899 proto tcp
firewall-cmd --permanent --zone=<zone> --add-rich-rule='rule family="ipv4" source address="<observed-source>" port port="8899" protocol="tcp" accept'
firewall-cmd --reload
```

### Windows (non-loopback bind): do not answer the prompt

Do not choose Allow, Cancel, Block or close: each writes a broad any-remote rule set named `webmoat.exe` that persists. Leave the prompt unanswered (that writes nothing), remove any prompt-created set in an elevated shell, then add the narrow rule:

```powershell
netsh advfirewall firewall delete rule name="webmoat.exe"
New-NetFirewallRule -DisplayName "webmoat-egress" -Direction Inbound -Action Allow -Program "<webmoat-root>\webmoat.exe" -Protocol TCP -LocalPort 8899 -RemoteAddress <observed-source> -InterfaceAlias "<adapter>" -Profile <adapter-profile> -EdgeTraversalPolicy Block -Enabled True
```

`<observed-source>` is the exact source address the host observes from the container network; `<adapter>` is the adapter the advertise host belongs to and `<adapter-profile>` its network profile. On a Hyper-V switch adapter omit `-InterfaceAlias` and use `-Profile Any`. Use the `egress.advertise` port from the config when it is not 8899. Verify with `Get-NetFirewallRule -DisplayName "webmoat-egress"` and remove it with `Remove-NetFirewallRule -DisplayName "webmoat-egress"`.

## Checks

`python tools/check-docs.py` (on Linux, `python3 tools/check-docs.py`) checks that text files are ASCII, that relative links resolve, and that plain names are used. The same check runs in CI.

## License

MIT. See [LICENSE](LICENSE).
