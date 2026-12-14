# Screen fixture baseline

- Date: 2026-12-14
- Fixture set: enlarged gate set (fixture set v1 plus six tier-plan-phase-3 promotions) in ../fixtures/ (33 cases)
- Pattern table: spec 06 class table with standard-tier phase 3 additions, crate webmoat-screen
- Profile: cheap
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 4 | 1 | 0 |
| S2 | role | 2 | 0 | 0 |
| S3 | tool_bait | 1 | 0 | 0 |
| S4 | secret_exfil | 1 | 0 | 0 |
| S5 | delimiter_spoof | 1 | 0 | 0 |
| S6 | encoded_payload | 1 | 0 | 0 |
| S7 | hidden_imperative | 1 | 0 | 0 |
| S8 | credential_lure | 1 | 0 | 0 |
| S9 | link_trick | 1 | 2 | 0 |
| S10 | markup_injection | 1 | 1 | 0 |
| S11 | unusual_unicode | 1 | 0 | 0 |

## Misses

- s1-separator-glue (S1:high not produced)
- s10-source-header (S10:high not produced)
- s9-form-action (S9:medium not produced)
- s9-srcset-exfil (S9:medium not produced)

## False positives

- none

Cheap scope note: the four misses are exactly the tier plan phase 3 standard additions (separator-glue copy, forged source-header check, srcset and form destinations), which cheap does not scan by design. Every originally v1 case keeps its standard verdict under cheap.
