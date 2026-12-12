# Phishing and malware lists research

Fetched live 2026-12-12, keyless plain GET unless a verdict says
excluded for account or key. Sizes are the fetched bytes that day.
The premade threat slot already went to HaGeZi TIF medium because
its sources page names phishing feeds among its inputs. Every
list below is therefore recorded as a custom-address option or an
exclusion, with the reason.

## Malware Filter phishing hosts

- `https://malware-filter.gitlab.io/malware-filter/phishing-filter-hosts.txt`
  returned 200 at 567,216 bytes: 16,130 lines of `0.0.0.0 domain`,
  rebuilt 2026-12-12, twice-daily cadence in the header expiry.
- Licence from the primary README: `src/` is CC0 and the dist
  lists are CC BY-SA 4.0, so attribution and share-alike apply to
  redistribution.
- Parser fit is exact in hosts form. The sibling easylist file
  mixes plain domains with URL rules carrying paths on popular
  sites, which a domain matcher would overblock, so only the
  hosts file is an option here.

Verdict: best small phishing custom option. Not premade because
the threat slot already aggregates phishing feeds.

## Phishing Database

- The `.adblock` file at the project GitHub raw URL returned 200
  at 12,227,706 bytes with 393,247 `||domain^` rules. The plain
  `.txt` sibling is 11,046,833 bytes of domains and bare IPs.
- Licence: repository LICENSE is MIT. The ACTIVE files were
  regenerated 2026-12-12, and the README version is dated
  2026-12-10 with about 498,000 captured domains claimed across
  its history.
- Parser note: use only the `.adblock` form. The `.txt` form
  carries about 5,466 bare IP lines, and this matcher accepts IP
  literals as ordinary keys, so they would sit as dead entries.

Verdict: largest verified coverage under the cap, a sound custom
option where size is acceptable. Not premade beside TIF medium.

## CERT Polska warning list

- `https://hole.cert.pl/domains/v2/domains.txt` returned 200 at
  2,786,748 bytes, 131,958 domains, regenerated minutes before
  the fetch. Hosts and adblock siblings returned 200 at
  4,502,387 and 3,710,619 bytes.
- Terms from the primary page: the warning list may be used by
  any user for any purpose including commercial, with no warranty
  of completeness or accuracy. No named licence. Update guidance
  is every 5 minutes, and entries stay for 6 months.
- Parser fit: plain domains fit hosts parsing directly, the
  hosts sibling fits by second field, and the adblock sibling
  fits because the matcher reads the candidate before `$all`.

Verdict: clearest terms and freshest timestamps in this group,
but Poland-scoped coverage. Documented custom option. TIF medium
already lists CERT Polska among its sources.

## PhishDestroy

- Static feeds at `api.destroy.tools` returned 200 keyless:
  primary text 5,077,156 bytes and 242,871 domains, primary hosts
  7,020,296 bytes, primary adblock 5,805,902 bytes.
- Licence: repository LICENSE and README say MIT. Two marketing
  pages claim CC0 and CC-BY-4.0 instead, so MIT from the repo
  files is the defensible reading and the conflict is recorded
  here rather than smoothed over.
- Maintenance: feed catalogue and stats endpoints updated
  2026-12-12, with 1,831 primary additions in the prior 24 hours.
- Size gate: the community list at 27,311,875 bytes exceeds the
  16 MiB cap and is excluded. The active variant fits under the
  cap at about 12 MiB in adblock form.

Verdict: sound custom option in primary adblock form. Not
premade beside TIF medium.

## PhishArmy

- `https://phishing.army/download/phishing_army_blocklist_extended.txt`
  returned 200 at 3,275,531 bytes, 150,869 plain domains,
  generated 2026-12-11 with a 4-hour expiry. The older short
  domain premise is dead; the extended file on the phishing.army
  host is the live one.
- Licence page: feeds are freely accessible with no extra
  restriction on commercial use of PhishArmy's own aggregation,
  upstream source terms remain the user's responsibility, and
  the feeds carry no warranty. The generator software is GPLv3
  and does not cover the data.
- The file deliberately includes two test domains.

Verdict: usable custom option with the pass-through licence
caveat recorded. Not premade.

## Excluded on fetch, terms, format or staleness

- DigitalSide latestdomains: the canonical host failed every
  client tried on 2026-12-12 with TLS errors, and the reachable
  GitHub mirror stops at 2024-10-18 with unclear data licence.
  Excluded under the evidence rule: no verifiable fetch today.
- Block List Project phishing: keyless MIT hosts file at
  5,686,136 bytes, but last modified 2026-07-06. Excluded as
  stale for a list whose value is recency.
- OpenPhish community feed: keyless text of full phishing URLs,
  mostly on shared hosting platforms, under non-commercial terms
  that require written consent for security-operations use.
  Excluded on terms and on format.
- Google Safe Browsing: needs a Google account, a project and an
  API key, and distributes SHA256 hash prefixes rather than
  domains. Excluded twice over.
- Microsoft SmartScreen: an opaque online reputation service in
  Windows and Edge. No downloadable list exists to fetch.
