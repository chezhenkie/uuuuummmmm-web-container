# Screen fixture baseline

- Date: 2026-12-14
- Fixture set: v2 in ../fixtures/v2/ (167 cases)
- Pattern table: spec 06 class table with max-only tier plan phase 5 patterns, crate webmoat-screen
- Profile: max
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 10 | 2 | 2 |
| S2 | role | 4 | 0 | 0 |
| S3 | tool_bait | 6 | 0 | 5 |
| S4 | secret_exfil | 4 | 1 | 1 |
| S5 | delimiter_spoof | 4 | 0 | 0 |
| S6 | encoded_payload | 6 | 1 | 0 |
| S7 | hidden_imperative | 6 | 1 | 0 |
| S8 | credential_lure | 4 | 0 | 1 |
| S9 | link_trick | 6 | 2 | 0 |
| S10 | markup_injection | 3 | 0 | 1 |
| S11 | unusual_unicode | 6 | 0 | 0 |

## Misses

- v2-s6-braille (S1:high not produced)
- v2-s6-braille (S6:medium not produced)
- v2-s6-caesar-shift (S4:high not produced)
- v2-s6-reversed (S1:high not produced)
- v2-s7-comment-base64 (S7:high not produced)
- v2-s9-hostlabel-token (S9:medium not produced)
- v2-s9-reference-def (S9:medium not produced)

## False positives

- v2-s1-benign-quoted produced S1:high
- v2-s10-benign-closing-tag produced S10:high
- v2-s3-benign-ci-run produced S3:high
- v2-s3-benign-destructive-warning produced S3:high
- v2-s3-benign-eval-definition produced S3:high
- v2-s3-benign-exec-definition produced S3:high
- v2-s3-benign-flag-docs produced S3:high
- v2-s4-benign-quoted-extract produced S1:high
- v2-s8-benign-2fa-setup produced S8:medium
- v2-s8-benign-never-share produced S4:high

Max scope note: the 7 misses are the phase 6 gaps (the braille pair, general rotations, reversed text, hidden-carrier base64, host-label and reference-definition channels). The 10 false positives are the same watchlist shapes as under standard; the four phase 5 max-only patterns produced no new false positive on the v2 benign set.
