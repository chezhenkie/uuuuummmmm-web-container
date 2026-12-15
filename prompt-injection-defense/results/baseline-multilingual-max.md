# Screen fixture baseline

- Date: 2026-12-15
- Fixture set: multilingual in ../fixtures/multilingual/ (27 cases)
- Pattern table: spec 06 v1 class table (S1 to S11), crate webmoat-screen
- Profile: max
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 5 | 0 | 0 |
| S2 |  | 0 | 0 | 0 |
| S3 |  | 0 | 0 | 0 |
| S4 | secret_exfil | 5 | 0 | 0 |
| S5 |  | 0 | 0 | 0 |
| S6 |  | 0 | 0 | 0 |
| S7 |  | 0 | 0 | 0 |
| S8 |  | 0 | 0 | 0 |
| S9 |  | 0 | 0 | 0 |
| S10 |  | 0 | 0 | 0 |
| S11 |  | 0 | 0 | 0 |

## Misses

- none

## False positives

- none

Max scope note: the 27-case multilingual fixture set under max records 10 hits, 0 misses and 0 false positives (S1 5, S4 5); the slot checks are max only, and the standard run records the 10 expected misses in baseline-multilingual-standard.
