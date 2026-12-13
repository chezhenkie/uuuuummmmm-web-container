# Threat feeds research

Fetched live 2026-12-12, keyless plain GET or HEAD, downloads to
scratch only. The hard gate from the menu research applies: any
source needing an account or Auth-Key is excluded from the premade
menu regardless of value.

## URLhaus and abuse.ch

URLhaus has no keyless domain download intended for blocking.

- `https://urlhaus-api.abuse.ch/downloads/hostfile/` answers 401
  with `{"error": "Unauthorized"}` and no key.
- `https://urlhaus.abuse.ch/downloads/hostfile/` answers 410 with
  the body: legacy URLhaus file exports are no longer available,
  since 21 October 2026 abuse.ch file exports need an Auth-Key,
  get a free Auth-Key at auth.abuse.ch. The same 410 body answers
  at `https://urlhaus.abuse.ch/downloads/`.
- The URLhaus FAQ lists access as Browse, API, three generated
  feeds and Spamhaus real-time feeds. The feeds page offers ASN,
  Country and TLD feeds generated per parameter, and warns in its
  caution block that they are not intended for blocking or
  blacklisting and that the API datasets are the blocklist path.
- The API page states an Auth-Key is required and free from the
  abuse.ch authentication portal. Obtaining one needs an account
  signup at auth.abuse.ch. That is the account gate, so URLhaus
  was removed from the premade registry.

No other abuse.ch platform offers a keyless domain download for
blocking, checked on abuse.ch pages fetched 2026-12-12:

- Feodo Tracker (`feodotracker.abuse.ch/downloads/ipblocklist.txt`,
  200, 565 bytes) is five IPv4 botnet C2 addresses. A domain
  matcher cannot use it.
- SSLBL (`sslbl.abuse.ch/blacklist/`, 200) is SSL certificate
  fingerprints, JA3 fingerprints and C2 IP lists. The RPZ text
  and the IP blacklist both carry deprecation notices from 2025.
- ThreatFox API and export pages both head their text Auth-Key
  Required, with the key in the header or in the export URL. Its
  domains-only hostfile export exists but sits behind login, so
  ThreatFox is excluded.
- MalwareBazaar, YARAify and Hunting are sample exchange, rule
  scanning and search. None is a domain download.

Spamhaus DNSBL and DQS are also excluded: the Data Query Service
needs a free account signup and an API key, delivers data by DNS
query rather than a downloadable file, and the real-time DNS
blocklists sit behind a trial account and then paid plans.

## HaGeZi Threat Intelligence Feeds

HaGeZi `dns-blocklists` publishes AdBlock-syntax threat lists on
GitHub. Raw URLs under
`https://raw.githubusercontent.com/hagezi/dns-blocklists/main/adblock/`,
fetched 2026-12-12:

| file | status and bytes | claimed entries | verdict |
|---|---|---|---|
| `tif.txt` | 200, 17,251,771 bytes | 827,407 | keyless and domain rules, but over the 16 MiB feed cap by 474,555 bytes |
| `tif.medium.txt` | 200, 5,466,601 bytes | 262,879 | keyless, under cap, premade entry |
| `tif.mini.txt` | 200, 2,738,809 bytes | 128,509 | keyless, under cap, smaller feed set |
| `tif-ips.txt` | 200, 609,844 bytes | none claimed | IPv4 literals in `||` rules, not domains |

Licence evidence: the repository `LICENSE` file fetched 2026-12-12
is GNU GPL Version 3, the README badge reads GPL-3.0, and every TIF
header links that LICENSE. The README states the lists are
published under GPL-3.0, a copy must accompany redistribution, and
the licence grants no rights in upstream source data itself.

Provenance: the TIF sources page lists dozens of upstream feeds
for the threat lists, including CERT Polska domains, Phishing
Database active domains, DNSBunker malware, scam and phishing
lists, and similar public feeds. No abuse.ch URLhaus, Feodo or
ThreatFox URL appears in the TIF input section. The medium list
is built from a selected set of popular threat feeds plus hand
additions and does not pass through a Top 1M or 10M filter. The
mini list carries a smaller feed set.

Measured in this repo on 2026-12-12 copies, one-core, 300000
lookups: medium parses 262,879 accepted rules to 262,879 domains
in 86.9 ms at 121.7 ns per lookup; mini parses 128,509 to 128,509
in 38.9 ms at 131.8 ns. Full rows are in `src/crates/webmoat-blocklist/PERF.md` for the medium
entry that ships.

## Verdicts

- HaGeZi TIF medium: premade threat entry. Keyless, AdBlock domain
  rules, under cap, maintained daily, GPL-3.0 lists.
- HaGeZi TIF mini: viable smaller alternative, not listed premade
  to keep one threat entry. The operator can add it by hand.
- HaGeZi TIF full: excluded by the 16 MiB cap today. Sizes move,
  so a future recheck could admit it under the cap, but the file
  header itself warns it needs around 2 GiB in AdGuard Home.
- Feodo and SSLBL: excluded, IP and fingerprint data only.
- ThreatFox, Spamhaus, URLhaus: excluded, account and key required.
