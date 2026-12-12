# Ad and tracker lists research

Fetched live 2026-12-12, keyless plain GET, no account, key or
login anywhere. Licence lines are quoted from the file header or
the licence file at the primary source.

## AdGuard DNS filter

- URL: `https://adguardteam.github.io/AdGuardSDNSFilter/Filters/filter.txt`
  returned 200 at 4,974,822 bytes, last modified 2026-12-12.
- Licence: the header links the repository LICENSE, fetched
  2026-12-12 at 35,141 bytes, which is GNU GPL Version 3.
- Composition: 205,153 lines, 202,589 pure domain anchors, 216
  exceptions, 1 cosmetic rule. Parser fit is excellent for a
  domain matcher.
- Measured in this repo 2026-12-12: 202,710 accepted rules to
  202,698 domains, parse 51.6 ms, 118.2 ns per lookup.
- Duplication: the filter describes itself as composed of AdGuard
  Base, Tracking Protection, Mobile ads, EasyList and EasyPrivacy
  among others, simplified for DNS-level blocking. Listing it
  beside EasyList and EasyPrivacy triple-lists the same domains.
- Size trend from deploy commits: 1,168,728 bytes in December
  2023, 2,856,849 in December 2025, 4,974,822 now. Growing fast.

Verdict: not premade beside the canonical pair. It stays the
named custom-address option for an operator who wants the single
combined DNS packaging instead of EasyList plus EasyPrivacy.

## EasyList and EasyPrivacy

- Both URLs under `https://easylist.to/easylist/` returned 200 on
  2026-12-12: EasyList 2,176,948 bytes, EasyPrivacy 1,529,270
  bytes, same version and commit in both headers, updated daily.
- Licence: both headers link the EasyList licence page, fetched
  2026-12-12. It dual-licenses the repository contents under GNU
  GPL version 3 or later, or CC BY-SA 3.0 or later, with
  attribution to the EasyList authors. The registry licence text
  now says so.
- Parser fit: EasyList accepted 55,982 rules to 53,581 domains on
  the 2026-12-12 copy, skipping 752 exceptions, 24,908 cosmetic
  rules and 1,429 unsupported rules that a domain matcher cannot
  use. EasyPrivacy accepted 52,512 to 51,365 domains with 863
  exceptions and 3,615 unsupported skipped. Detail is scored in
  `current-providers-audit.md`.

Verdict: keep both as the canonical premade pair. They are the
baseline every combined filter builds on, and their licence and
maintenance evidence is the strongest in this group.

## uBlock Origin filters

- Primary URL from the uAssets manifest,
  `https://ublockorigin.github.io/uAssets/filters/filters.txt`,
  returned 200 at 455,179 bytes. Licence files for uAssets and
  uBlock are both GNU GPL Version 3.
- Composition: 10,496 lines with only 192 pure domain anchors.
  The rest is cosmetic rules, script rules and exceptions, which
  are the point of the list and which this matcher skips.

Verdict: excluded from the menu on parser fit. Keyless and
well licensed, but a domain-only matcher would use under 2
percent of it. The custom address stays available to an operator
who understands that.

## NoCoin

- Current primary repository `hoshsadiq/adblock-nocoin-list`,
  file `nocoin.txt` returned 200 at 15,922 bytes. The older repo
  name in some indexes returns 404.
- Licence: repository LICENSE is MIT. The file header also asks
  for the mit-license.org terms and dates the list May 2026, with
  the hosts variant at March 2025.
- Composition: 357 lines, 184 usable domain or IP anchors.

Verdict: keyless and MIT, good parser fit, but a narrow miner
category that larger feeds already touch. Not a premade slot.
Custom address only if an operator wants a miner list.

## someonewhocares.org

- `https://someonewhocares.org/hosts/hosts` returned 200 at
  394,914 bytes, updated 2026-12-11.
- Terms in the header: free to copy and distribute for
  non-commercial uses with the original URL and attribution. No
  named open licence.

Verdict: excluded. Non-commercial-only terms are a redistribution
risk in a product menu, and StevenBlack covers the same hosts
ground at larger scale.

## oisd.nl

- `https://small.oisd.nl/abp` returned 200 at 1,438,776 bytes and
  64,426 entries, version dated 2026-12-12. No account, key or
  login gate on downloads; the proof-of-work script on the site
  guards only the false-positive report form. Rapid HEAD probing
  drew a transient 503 once, so a premade fetcher would want a
  retry on 503.
- Licence: header links the repository LICENSE, GNU GPL Version
  3, confirmed by the FAQ text.
- Composition: every one of the 64,426 anchor rules is a plain
  `||domain^` with no options, exceptions or cosmetic rules. The
  best parser fit measured in this research: 16.0 ms parse,
  100.4 ns per lookup, zero skipped.
- The site discontinued HOSTS and DOMAINS syntax in 2024 in favour
  of ABP, DNSmasq, wildcard domains and regex forms, so any
  custom entry must use the explicit `/abp` path.
- Duplication: oisd gathers domains from known lists, prunes
  non-resolving domains and false positives, and states it is not
  a replacement for default filters. Its purpose overlaps
  EasyList and StevenBlack as a curated subset.

Verdict: a strong custom-address option, recorded in the menu
README. Not premade, to keep one canonical ad pair and one hosts
packaging. The big variant at 4.8 MB is unnecessary beside small.

## lightswitch05 hosts

- `ads-and-tracking-extended.txt` returned 200 at 14,407,741
  bytes claiming 429,286 domains, Apache-2.0 licence in the file
  header and repository LICENSE.
- Maintenance stops the verdict: released 2023-11-17, latest
  commit the same day, while the file claims a 2-day expiry.
  Every subdomain is expanded into its own hosts line, which is
  why the bytes are large.

Verdict: excluded on staleness and size. The repository README
now leads with ads and tracking lists, not the adware and malware
split older indexes describe.
