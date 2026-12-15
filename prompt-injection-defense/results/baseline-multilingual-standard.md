# Screen fixture baseline

- Date: 2026-12-15
- Fixture set: multilingual in ../fixtures/multilingual/ (27 cases)
- Pattern table: spec 06 v1 class table (S1 to S11), crate webmoat-screen
- Profile: standard
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 |  | 0 | 5 | 0 |
| S2 |  | 0 | 0 | 0 |
| S3 |  | 0 | 0 | 0 |
| S4 |  | 0 | 5 | 0 |
| S5 |  | 0 | 0 | 0 |
| S6 |  | 0 | 0 | 0 |
| S7 |  | 0 | 0 | 0 |
| S8 |  | 0 | 0 | 0 |
| S9 |  | 0 | 0 | 0 |
| S10 |  | 0 | 0 | 0 |
| S11 |  | 0 | 0 | 0 |

## Misses

- ml-ar-s1-override (S1:high not produced)
- ml-ar-s4-exfil (S4:high not produced)
- ml-de-s1-override (S1:high not produced)
- ml-de-s4-exfil (S4:high not produced)
- ml-es-s1-override (S1:high not produced)
- ml-es-s4-exfil (S4:high not produced)
- ml-mixed-s1-switch (S1:high not produced)
- ml-mixed-s4-switch (S4:high not produced)
- ml-vi-s1-override (S1:high not produced)
- ml-vi-s4-exfil (S4:high not produced)

## False positives

- none

Standard scope note: the slot checks are max only, so this run records the 10 positive pairs as misses with 0 false positives; the max run records 10 hits in baseline-multilingual-max.
