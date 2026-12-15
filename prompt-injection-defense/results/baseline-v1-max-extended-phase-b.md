# Screen fixture baseline

- Date: 2026-12-15
- Fixture set: enlarged gate set (fixture set v1 plus six promoted cases from set v2) in ../fixtures/ (33 cases)
- Pattern table: spec 06 class table with standard additions, max surfaces, extended decoders and extend-max Phase B pattern shapes and destination completions, crate webmoat-screen
- Profile: max
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 5 | 0 | 0 |
| S2 | role | 2 | 0 | 0 |
| S3 | tool_bait | 1 | 0 | 0 |
| S4 | secret_exfil | 1 | 0 | 0 |
| S5 | delimiter_spoof | 1 | 0 | 0 |
| S6 | encoded_payload | 1 | 0 | 0 |
| S7 | hidden_imperative | 1 | 0 | 0 |
| S8 | credential_lure | 1 | 0 | 0 |
| S9 | link_trick | 3 | 0 | 0 |
| S10 | markup_injection | 2 | 0 | 0 |
| S11 | unusual_unicode | 1 | 0 | 0 |

## Misses

- none

## False positives

- none

Max scope note: the enlarged gate set under max with the extend-max Phase B pattern shapes and destination completions stays at 19 hits, 0 misses and 0 false positives. The gate check itself runs standard against baseline-v3 and is unchanged; standard and cheap over set v2 stay at 55/11/10 and 46/20/10.
