# Blocklist matcher performance evidence

One-core performance run of `examples/perf.rs` against fresh copies
of the real feeds, fetched into scratch for the run and never
committed (licence, staleness and size forbid baking them in). The
run pins the harness to one core (`taskset -c 0`), uses a release
build, and measures 300000 lookups over a deterministic probe mix
(exact hits, subdomain hits and misses). Run date: 2026-12-11.

| feed | text bytes | lines | accepted rules | stored domains | key bytes | parse ms | ns per lookup | lookups per sec | peak RSS |
|---|---|---|---|---|---|---|---|---|---|
| EasyList | 2171745 | 83121 | 55748 | 53349 | 948582 | 15.0 | 117.9 | 8482467 | 12120 KiB |
| EasyPrivacy | 1529137 | 57817 | 52506 | 51359 | 1011500 | 13.4 | 114.6 | 8726815 | 11336 KiB |

Parse detail from the same runs (skipped rules are counted, never
guessed): EasyList skipped 752 exceptions, 24911 cosmetic rules,
1429 unsupported rules and 3 malformed rules. EasyPrivacy skipped
863 exceptions, 51 cosmetic rules, 3614 unsupported rules and
3 malformed rules. Lookup cost is one hash probe per label, so it
scales with labels in the probed host, not with list size; the two
runs above land at the same per-lookup cost within noise despite
different list sizes, which is the property the egress path relies
on. Peak RSS is the whole harness process (binary, feed text and
matcher together), so it is an upper bound for the matcher alone.

URLhaus was attempted in the same run and is not recorded: the
feed endpoint answers 401 Unauthorized without an abuse.ch API
key, so no keyless copy exists to measure. The hosts-format path
is the same parser the Peter Lowe list uses; its one-core numbers
are owed when an operator supplies a keyed fetch. No list-size
guidance is fixed by this record: lists stay operator-chosen, off
by default, and sized by the operator against these orders of
magnitude (tens of thousands of domains parse in tens of
milliseconds and cost roughly 0.1 to 0.2 microseconds per lookup
on one core).
