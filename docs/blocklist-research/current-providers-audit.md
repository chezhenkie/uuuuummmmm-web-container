# Current providers audit

Audit date 2026-12-12. Every registry URL was fetched fresh,
keyless, on the audit day. Measured numbers are one-core perf
harness runs (release example, `taskset -c 0`, 300000 lookups)
recorded in full in `src/crates/webmoat-blocklist/PERF.md`.

## Fetch constraints a premade provider must satisfy

From `src/bins/webmoat/src/blocklist.rs` as built:

- The registry is a static compile-time list. A new premade
  provider is a code change, not data.
- `fetch_feed` accepts HTTPS addresses only, refuses redirects
  and rejects any non-2xx answer, so a 401 or 410 feed fails
  closed and cannot be stored. That is exactly how URLhaus
  failed its way out.
- The client sets a 30 second timeout. No auth header, key or
  cookie parameter exists anywhere in the fetch path.
- The 16 MiB cap aborts a fetch before it exceeds 16,777,216
  bytes. The largest current premade feed, HaGeZi TIF medium at
5,466,601 bytes, uses about one third of it.
- Fetches happen only inside the operator-run `enable` and
  `update` verbs. The running process never fetches on a timer.
  A failed refresh keeps the prior feed text and index entry only
  when a prior feed text exists; a fresh enable whose fetch,
  parse or write fails exits 3 and saves no index entry.

## Parser fit in `src/crates/webmoat-blocklist/src/lib.rs`

Easylist parsing (`add_easylist_text`):

- Blank, `!` comment and `[` header lines are skipped.
- `@@` exception lines are counted and skipped whatever follows,
  including `@@||domain^$script`. Cosmetic exception forms with
  `#@#` count as cosmetic, not exception.
- Any line containing `##`, `#@#` or `#?#` is cosmetic and
  skipped.
- Lines not starting with `||` are unsupported and skipped: plain
  domains, path and substring rules, single-pipe regexes, bare
  option rules, and wildcards outside the anchor.
- A `||` rule becomes a domain from the text up to the first of
  `^ $ / * ? [ |`. All `$` options are ignored, so
  `||domain^$script` and `||domain$third-party` both store the
  bare domain, and a path after the domain is discarded into a
  domain-wide entry. If the first terminator is `*`, the whole
  rule is unsupported, so `||*.example.com^` stores nothing.
- Accepted counts rule lines; stored domains are the deduplicated
  set. EasyList on 2026-12-12: 55,982 accepted collapsing to
  53,581 domains, with 752 exceptions, 24,908 cosmetic, 1,429
  unsupported and 3 malformed skipped.

Hosts parsing (`add_hosts_text`):

- Text from the first `#` is stripped, then the line splits on
  whitespace. When the first field parses as an IP address it is
  treated as the optional hosts address field and the second
  field is the candidate; otherwise the first field is the
  candidate, so a bare domain or a multi-field line keeps its
  first domain. A line with an address field and no domain is
  malformed. Further fields are ignored silently.
- The candidate must pass domain normalization: ASCII letters,
  digits, hyphen and dot only, at least one dot, no empty label,
  no label over 63 characters, no leading or trailing hyphen in
  a label. Single-label names such as `localhost` and
  `broadcasthost` are malformed and skipped. Underscore names
  fail the byte check.
- IP literals are not rejected: `0.0.0.0` and `127.0.0.1` satisfy
  every check and are stored as ordinary keys. A hosts file with
  a `0.0.0.0 0.0.0.0` line therefore stores one dead IP key,
  which is how StevenBlack lands at 87,680 stored domains against
  its header claim of 87,679 unique domains.

## Provider verdicts

EasyList (`easylist.to/easylist/easylist.txt`): 200 keyless,
2,176,948 bytes on 2026-12-12, version and commit lines current
that day. Licence is dual GPLv3-or-later or CC BY-SA 3.0-or-later
with attribution, per the linked licence page. The registry text
now states both halves. One-core today: parse 15.2 ms, 101.9 ns
per lookup, 12,120 KiB harness RSS, same band as the 2026-12-11
record. Keep.

EasyPrivacy (`easylist.to/easylist/easyprivacy.txt`): 200
keyless, 1,529,270 bytes, same version and licence as EasyList.
The alternate path without the `easylist/` segment returns 404,
so the registry URL must not be simplified. One-core today:
parse 14.2 ms, 119.4 ns per lookup. Keep.

StevenBlack (`raw.githubusercontent.com/StevenBlack/hosts/master/hosts`):
200 keyless, 2,654,353 bytes, file dated 2026-12-09, byte-identical
between the two fetches on 2026-12-12. Repository `license.txt`
is MIT. The caveat matters: the file is an aggregation, and the
README source table lists per-source licences for merged content,
including CC BY-NC-SA and non-commercial terms, so MIT covers the
repository rather than every aggregated source. The registry
text names the repository licence only. Parser fit is the best
of the hosts entries: 87,680 of 87,680 validated lines stored,
13 malformed lines being the localhost block plus one underscore
name. Parse 20.8 ms, 110.9 ns per lookup. Keep, with the caveat
recorded here and in the menu README.

Peter Lowe (`pgl.yoyo.org` serverlist): 200 keyless, 59,205
bytes, 3,575 bare domains, last modified 2026-12-11, identical
across both fetches. No licence file or terms page exists; the
main page says the list may be combined and republished, which
is the weakest licence evidence of the five. The registry text
"check before enabling" is the accurate description and stays.
Parser fit is perfect: 3,575 of 3,575 accepted, parse under 1 ms,
about 103 to 108 ns per lookup across runs. Keep on the keyless
gate, flagged here as the licence-weakest entry.

HaGeZi TIF medium, measured 2026-12-12 from a fresh keyless copy:
5,466,601 bytes, 262,879 accepted rules to 262,879 domains, parse
86.9 ms, 121.7 ns per lookup, 50,060 KiB harness RSS. Licence and
provenance evidence is in `threat-feeds.md`. Admitted as the
premade threat entry replacing URLhaus.

## Bottom line

No current provider fails the no-account gate: all five fetched
plain keyless HTTPS GETs at 200 on 2026-12-12, all under the
16 MiB cap, all fitting the two parsers as quantified above. The
corrections from this audit are documentary: the EasyList dual
licence now stated in full, the StevenBlack aggregation caveat
recorded, Peter Lowe flagged as weakest, and EasyPrivacy pinned
to the URL that actually answers.
