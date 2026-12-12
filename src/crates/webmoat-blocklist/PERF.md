# Blocklist matcher performance evidence

One-core performance run of `src/crates/webmoat-blocklist/examples/perf.rs` against fresh copies
of the real feeds, fetched into scratch for the run and never
committed (licence, staleness and size forbid baking them in). The
run pins the harness to one core (`taskset -c 0`), uses a release
build, and measures 300000 lookups over a deterministic probe mix
(exact hits, subdomain hits and misses). Run dates: 2026-12-11 for
EasyList and EasyPrivacy; 2026-12-12 for StevenBlack, Peter Lowe and
HaGeZi TIF medium.

| feed | text bytes | lines | accepted rules | stored domains | key bytes | parse ms | ns per lookup | lookups per sec | peak RSS |
|---|---|---|---|---|---|---|---|---|---|
| EasyList | 2171745 | 83121 | 55748 | 53349 | 948582 | 15.0 | 117.9 | 8482467 | 12120 KiB |
| EasyPrivacy | 1529137 | 57817 | 52506 | 51359 | 1011500 | 13.4 | 114.6 | 8726815 | 11336 KiB |
| StevenBlack | 2654353 | 94509 | 87680 | 87680 | 1720145 | 20.8 | 110.9 | 9019809 | 18244 KiB |
| Peter Lowe | 59205 | 3575 | 3575 | 3575 | 55630 | 0.9 | 107.7 | 9288138 | 3208 KiB |
| HaGeZi TIF medium | 5466601 | 262892 | 262879 | 262879 | 4414410 | 86.9 | 121.7 | 8214198 | 50060 KiB |

Parse detail from the same runs (skipped rules are counted, never
guessed): EasyList skipped 752 exceptions, 24911 cosmetic rules,
1429 unsupported rules and 3 malformed rules. EasyPrivacy skipped
863 exceptions, 51 cosmetic rules, 3614 unsupported rules and
3 malformed rules. Lookup cost is one hash probe per label, so it
scales with labels in the probed host, not with list size; the
runs above land at similar per-lookup cost within noise despite
different list sizes, which is the property the egress path relies
on. Peak RSS is the whole harness process (binary, feed text and
matcher together), so it is an upper bound for the matcher alone.

URLhaus is not recorded and is no longer a premade provider: its
feed endpoint answers 401 Unauthorized without an abuse.ch API
key, and obtaining a key needs an abuse.ch account signup, so the
provider was removed from the registry by operator decision.
Premade providers fetch keyless. The hosts-format path is the
same parser the Peter Lowe list uses; the StevenBlack, Peter
Lowe and HaGeZi TIF medium rows above are from fresh keyless
copies fetched and measured one-core on 2026-12-12 (StevenBlack
skipped 13 malformed lines, the localhost entries the parser
rejects by design). No list-size
guidance is fixed by this record: lists stay operator-chosen, off
by default, and sized by the operator against these orders of
magnitude (tens of thousands of domains parse in tens of
milliseconds and cost roughly 0.1 to 0.2 microseconds per lookup
on one core).
