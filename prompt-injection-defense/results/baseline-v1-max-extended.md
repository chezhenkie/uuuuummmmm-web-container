# Screen fixture baseline

- Fixture set: enlarged gate set (fixture set v1 plus six promoted cases from set v2) in ../fixtures/ (33 cases)
- Pattern table: spec 06 class table with the standard-tier additions plus the max-only patterns, max surfaces, extended decoders, named-entity subset and raised decode container, crate webmoat-screen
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
