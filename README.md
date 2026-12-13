# web-container

Screened web access for agents. An agent sends `gatehouse` a question and up to five URLs. `gatehouse` forwards the task to webmoat, which sends it to a disposable Docker container running Firecrawl, which includes Playwright, with ungoogled Chromium and Firefox. Firecrawl fetches and converts the pages; webmoat screens the returned text, makes the model call and builds the record; `gatehouse` returns a short, quotation-led record.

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
- [prompt injection defense methods](injection-defense-methods.md)
- [architecture audit](audit/architecture-audit.md)
- [prompt injection defense](prompt-injection-defense/README.md)

## Firewall rule for the egress listener

On Docker Desktop the egress listener binds loopback: set `egress.bind` to `127.0.0.1:8899` and `egress.advertise` to `http://host.docker.internal:8899`. The container reaches it through the Docker Desktop forwarder, which connects from host loopback, so `egress.allowedSources` is `["127.0.0.1/32"]`, no prompt is raised and no firewall rule is needed. Create the network before the first batch with `docker network create webmoat-net`. The browsers reach the internet only through the listener proxy configuration, and the container has no usable nameserver. The project writes no runtime configuration itself.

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
