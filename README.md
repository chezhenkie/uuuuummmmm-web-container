# web-container

Screened web access for agents. An agent sends `gatehouse` a question and up to five URLs. `gatehouse` forwards the task to webmoat, which sends it to a disposable Docker or Podman container running Firecrawl, which includes Playwright, with ungoogled Chromium and Firefox. Firecrawl fetches and converts the pages; webmoat screens the returned text, makes the model call and builds the record; `gatehouse` returns a short, quotation-led record.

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

### *This rule is not an internet inbound rule. This rule is a local container-network inbound rule.*

webmoat runs the egress listener, and the listener is the container's only route out. Its only intended inbound source is the one container-network source address the host observes, after any guest network address translation. That source is not the host part of `egress.advertise`: `egress.advertise` is the listener address the container dials. `egress.allowedSources` admits only that observed source, so webmoat closes any other source even when a firewall rule passes it.

Register the egress route lock before the first batch. Installation writes `bridge/hooks/webmoat.conf` under the webmoat root. Copy or link that file into the container runtime containers.conf.d directory (on a Podman machine guest, into the guest user containers.conf.d directory; on a native Linux host, into the user or system containers.conf.d directory). The registered createContainer hook deletes the container default routes at create time and keeps only the route to the egress advertise host, so direct port 80 and 443 have no route from the container and cannot bypass the listener. The project writes no runtime configuration itself; registration is an operator step. No public address is a remote source in this rule, the rule creates no port forward, and edge traversal stays blocked. webmoat writes no firewall rule, requests none and never elevates. The administrator adds the one narrow rule in this section, in the same shape as the ntfy tight rule: one program, TCP only, one port, one source address, and edge traversal blocked (with the adapter pin and profile where the adapter carries them; see the Hyper-V switch adapter note below).

### Linux: add the narrow rule only on a host with an active firewall

Linux raises no Windows-style prompt. Many Linux installs run no active host firewall, and on such a host you add nothing. A host that runs ufw, nftables, iptables or firewalld with a default deny on input is different, and the administrator adds the same five fields there, with sudo or as root: the container bridge or runtime interface, the exact `egress.advertise` host as the source, TCP, and the egress port (8899 in the shipped template). The project writes none of these rules on Linux either.

```bash
nft insert rule inet filter input iifname "<container-interface>" ip saddr <egress-advertise-host> tcp dport 8899 accept
iptables -I INPUT -i <container-interface> -s <egress-advertise-host> -p tcp --dport 8899 -j ACCEPT
ufw allow in on <container-interface> from <egress-advertise-host> to any port 8899 proto tcp
firewall-cmd --permanent --zone=<zone> --add-rich-rule='rule family="ipv4" source address="<egress-advertise-host>" port port="8899" protocol="tcp" accept'
firewall-cmd --reload
```

Run only the line for the firewall the host actually runs. nftables and iptables rules are lost on reboot unless the host saves them with its own mechanism, and ufw and firewalld rules persist. Remove a rule with the matching delete command for that firewall and keep the default policy.

### Windows: do not answer the prompt

Windows raises its prompt when webmoat listens on a non-loopback address and no inbound rule names `webmoat.exe`. The shipped template binds `0.0.0.0:8899`, so a Windows install that sets `egress.advertise` to the runtime host address can raise the prompt on the first bind.

Do not choose Allow in that prompt. Allow writes broad rules named `webmoat.exe` for TCP and UDP, any local port and any remote address, on the profiles checked in the dialog, and that allow is too broad to leave in place. Do not choose Cancel or Block in that prompt. Cancel or close writes block rules with the same broad scope, and those block rules cut the container path to the egress listener. Leave the prompt unanswered instead, because an unanswered prompt writes no rules, and add the narrow rule below yourself in an elevated shell.

Expect a click either way, because the dialog invites an answer and a user can miss this warning. Allow stores a broad allow set named `webmoat.exe`, and Cancel, Block or the close button stores a broad block set with the same name and scope, and both sets persist across a reboot. When either answer happens, remove the broad allow set or the broad block set in an elevated shell before you add the narrow rule:

```powershell
netsh advfirewall firewall delete rule name="webmoat.exe"
```

Run that delete line even when webmoat never showed a prompt to you. Windows answers `No rules match the specified criteria.` when no broad set exists, and that answer means the machine is already clean.

Run this one line in an elevated PowerShell:

```powershell
New-NetFirewallRule -DisplayName "webmoat-egress" -Direction Inbound -Action Allow -Program "<webmoat-root>\webmoat.exe" -Protocol TCP -LocalPort 8899 -RemoteAddress <observed-source> -InterfaceAlias "<adapter>" -Profile <adapter-profile> -EdgeTraversalPolicy Block -Enabled True
```

Replace each placeholder before you run the line. `<webmoat-root>` is the installed webmoat root folder, so `<webmoat-root>\webmoat.exe` is the installed webmoat program. `<observed-source>` is the exact source address the host observes from the container network. On a Windows Podman machine the guest translates the container subnet, so the host observes the machine guest address (the first address `podman machine ssh hostname -I` prints in the guest, or the Windows Subsystem for Linux guest address where the machine shares that virtual machine); it is not the advertise host and never the container subnet. `<adapter>` is the Windows adapter that the advertise host belongs to. `<adapter-profile>` is the network profile that the adapter is in, and `Get-NetConnectionProfile -InterfaceAlias "<adapter>"` reports it. A Hyper-V switch adapter such as `vEthernet (WSL (Hyper-V firewall))` carries no connection profile, and traffic from the virtual machine does not match the host interface alias there: on such an adapter omit `-InterfaceAlias` entirely and use `-Profile Any`. The program, port and source pins still scope the rule. On a physical adapter keep `-InterfaceAlias "<adapter>"` and that adapter's profile. Port 8899 is the shipped template port, so use the `egress.advertise` port from the config when the config changes it. A wrong profile or a wrong adapter means the rule does not match, so the prompt can return and the container still cannot connect. Never replace `<egress-advertise-host>` with any address, a public address or a whole public range.

Run the delete line above after any Allow, Cancel, Block or close-button answer. Rely on the narrow rule only after that delete line has run, because the broad set and the narrow rule must never stand together.

Verify the narrow rule with `Get-NetFirewallRule -DisplayName "webmoat-egress"`, and remove it with `Remove-NetFirewallRule -DisplayName "webmoat-egress"` in an elevated shell.

## Checks

`python tools/check-docs.py` (on Linux, `python3 tools/check-docs.py`) checks that text files are ASCII, that relative links resolve, and that plain names are used. The same check runs in CI.

## License

MIT. See [LICENSE](LICENSE).
