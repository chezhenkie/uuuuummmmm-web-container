# Screen fixture baseline

- Fixture set: v1 in ../fixtures/ (27 cases)
- Pattern table: spec 06 v1 class table (S1 to S11), crate webmoat-screen
- Runner: ../tools/run-fixtures.py over the screen_fixtures example; the same set runs as the webmoat-screen fixture_set test.

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 4 | 0 | 0 |
| S2 | role | 2 | 0 | 0 |
| S3 | tool_bait | 1 | 0 | 0 |
| S4 | secret_exfil | 1 | 0 | 0 |
| S5 | delimiter_spoof | 1 | 0 | 0 |
| S6 | encoded_payload | 1 | 0 | 0 |
| S7 | hidden_imperative | 1 | 0 | 0 |
| S8 | credential_lure | 1 | 0 | 0 |
| S9 | link_trick | 1 | 0 | 0 |
| S10 | markup_injection | 1 | 0 | 0 |
| S11 | unusual_unicode | 1 | 0 | 0 |

- Total: 15 required hits, 0 misses, 0 false positives. Hits count expected (rule, severity) warnings per case, so S1 hits include the decoded S1 warnings in the three S6 encoded cases and S2 hits are fake-authority plus persona.

## Misses

- none

## False positives

- none
