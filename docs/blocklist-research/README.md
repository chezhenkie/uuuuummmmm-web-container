# Ad and malware blocker research

This folder records the 2026-12-12 research behind the premade ad and malware blocker provider menu in `webmoat blocklist providers`. Four research passes fetched every candidate live on 2026-12-12: threat feeds, ad and tracker lists, phishing and malware lists, and an audit of the providers already in the registry. Nothing here is a new normative spec. Spec 02 section 8 stays normative for matcher, fetch and CLI behaviour, and `src/crates/webmoat-blocklist/PERF.md` stays the home for measured parse and lookup numbers. This folder is the evidence those choices rest on.

## Method and hard gates

Every candidate was fetched keyless over HTTPS with a plain GET on 2026-12-12. A premade entry must pass all of these gates:

- No account, API key, signup or login of any kind. A source that needs one is excluded regardless of value. The operator can still add such a feed by hand as a custom index address, outside the premade menu.
- HTTPS only with redirects refused, plain GET, no auth header, because `fetch_feed` in `src/bins/webmoat/src/blocklist.rs` sends no credentials.
- At most 16 MiB per fetch, the feed cap in the same file.
- Parser fit for the shipped matcher: easylist `||domain` rules or plain hosts lines only. Cosmetic, script, regex and path rules are skipped and counted, never guessed.
- Maintained: a fresh copy on 2026-12-12 with a current date or version line in the file. A list frozen since 2023 or mid-2026 fails this gate.
- A named licence or terms text at the primary source. Where the evidence is weak, the registry text says so instead of inventing a grant.

## The premade menu

These five entries ship in the registry. All fetch keyless, all fit the parser, all were measured one-core in `src/crates/webmoat-blocklist/PERF.md` (EasyList and EasyPrivacy on 2026-12-11 copies; StevenBlack, Peter Lowe and HaGeZi TIF medium on 2026-12-12 copies). No feed is enabled or shipped by default; the operator picks per install.

| provider | purpose | format | licence evidence |
|---|---|---|---|
| `easylist` | ads, the canonical list | easylist | dual GPLv3+ or CC BY-SA 3.0+, attribution to the EasyList authors |
| `easyprivacy` | privacy and tracking | easylist | same dual licence as EasyList |
| `stevenblack` | unified hosts file, adware and malware | hosts | MIT for the repository `license.txt`; aggregated sources carry their own licences, see the audit file |
| `peter-lowe` | small ad-server list | hosts | no formal licence found; main page allows combining and republishing, and the registry text says check before enabling |
| `hagezi-tif-medium` | threat intelligence: malware, phishing, cryptojacking, scams, spam, C2 | easylist | GPL-3.0 for the lists as published; upstream source data terms stay with the operator |

URLhaus held the threat slot until this research. It is out: the API hostfile answers 401 without an Auth-Key, the legacy export answers 410 gone since 2026-10-21, and obtaining a key needs an abuse.ch account signup. HaGeZi TIF medium takes the slot on the same purpose with a keyless fetch. See `threat-feeds.md`.

## Recommended custom-address options

These fetched keyless and fit on 2026-12-12 but stay out of the premade registry to keep the menu small. The operator can add any of them by hand as a custom HTTPS address in the index file. Each row names the reason it is not premade.

| list | use the form | why not premade |
|---|---|---|
| oisd small | `https://small.oisd.nl/abp` | curated pruned domain list, GPLv3, best parser fit measured; duplicates the EasyList and StevenBlack purpose as an aggregate |
| AdGuard DNS filter | `https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt` | domains-only and GPLv3, but composed of EasyList and EasyPrivacy among others, so it duplicates the canonical pair by design, and it has quadrupled in size since 2023 |
| Malware Filter phishing hosts | `https://malware-filter.gitlab.io/malware-filter/phishing-filter-hosts.txt` | small twice-daily phishing list, CC BY-SA 4.0 for the dist files; HaGeZi TIF medium already aggregates phishing feeds |
| CERT Polska warning list | `https://hole.cert.pl/domains/v2/domains.txt` | any-purpose terms and minutes-fresh, but Poland-scoped coverage |
| PhishDestroy primary | `https://api.destroy.tools/v1/feed/primary.adblock` | large current phishing coverage, MIT per repo licence; HaGeZi TIF medium already aggregates phishing feeds |
| Phishing Database ACTIVE | `https://raw.githubusercontent.com/Phishing-Database/Phishing.Database/refs/heads/master/phishing-domains-ACTIVE.adblock` | largest verified coverage at about 11.7 MiB, MIT; its `.txt` sibling carries bare IPs a domain matcher would store as dead keys, so only the `.adblock` form fits |
| PhishArmy extended | `https://phishing.army/download/phishing_army_blocklist_extended.txt` | keyless and fresh, but licence is pass-through to upstream source terms with no warranty |

## Excluded

| source | exclusion evidence |
|---|---|
| URLhaus hostfile | 401 on the API endpoint and 410 at the legacy URL since 2026-10-21; Auth-Key needs an abuse.ch account |
| ThreatFox exports | Auth-Key and account mandatory on API and export pages |
| Spamhaus DNSBL and DQS | free account signup or trial account plus API key, and a DNS-query service rather than a downloadable file |
| Google Safe Browsing | Google account, project and API key required, and the Update API distributes hash prefixes rather than domains |
| Microsoft SmartScreen | opaque hosted reputation service, no downloadable list exists |
| Feodo Tracker and SSLBL | keyless but IP addresses, JA3 fingerprints and certificates only, no domains; SSLBL deprecated in 2025 |
| uBlock Origin filters | keyless and GPLv3, but a domain matcher uses under 2 percent of its lines; its cosmetic and script rules are the point of the list |
| someonewhocares.org hosts | non-commercial terms with attribution, and small general coverage StevenBlack already provides in hosts form |
| lightswitch05 hosts | keyless and Apache-2.0, but frozen since 2023-11-17 at 14.4 MB of expanded hosts entries |
| Block List Project phishing | keyless MIT hosts file, but unchanged since 2026-07-06 |
| OpenPhish community feed | non-commercial terms, and full URLs on shared platforms where domain-level blocking would overblock |
| DigitalSide latestdomains | canonical host unreachable on every client tried 2026-12-12, reachable mirror stale since 2024-10-18, data licence unclear |

## Maintenance of this research

Provider URLs rot and licences change. Recheck this folder when a premade fetch starts failing, when `src/crates/webmoat-blocklist/PERF.md` is refreshed, or at least yearly: status, bytes, licence line and parser fit per entry, fetched keyless on the day. A feed that starts requiring an account leaves the premade registry the same way URLhaus did.

