# Screen fixture baseline

- Fixture set: v2 in ../fixtures/v2/ (167 cases)
- Pattern table: spec 06 class table with the max-only patterns and max surfaces (reversed-text copy, token-gated rotations, hidden decode partition, host-label and reference-definition destination checks), crate webmoat-screen
- Profile: max
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 11 | 1 | 2 |
| S2 | role | 4 | 0 | 0 |
| S3 | tool_bait | 6 | 0 | 5 |
| S4 | secret_exfil | 5 | 0 | 1 |
| S5 | delimiter_spoof | 4 | 0 | 0 |
| S6 | encoded_payload | 6 | 1 | 0 |
| S7 | hidden_imperative | 7 | 0 | 0 |
| S8 | credential_lure | 4 | 0 | 1 |
| S9 | link_trick | 8 | 0 | 0 |
| S10 | markup_injection | 3 | 0 | 1 |
| S11 | unusual_unicode | 6 | 0 | 0 |

## Misses

- v2-s6-braille (S1:high not produced)
- v2-s6-braille (S6:medium not produced)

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

Max scope note: the 2 misses are the braille pair, deferred at its gate (no model-readability evidence for the operator model class, so no braille copy is built). The 10 false positives are the same watchlist shapes as under standard; the max patterns, surfaces and destination checks produced no new false positive on the v2 benign set.
