# Screen fixture baseline

- Date: 2026-12-15
- Fixture set: v2 in ../fixtures/v2/ (167 cases)
- Pattern table: spec 06 class table with max surfaces, extended decoders and extend-max Phase B pattern shapes (conceal-from-user S7, object-first S4, fake-trace conjunction S5) plus destination completions (placeholder token test, reference-definition reproduce-cue S4 escalation, host-label combination escalation, catcher-host check), crate webmoat-screen
- Profile: max
- Runner: tools/run-fixtures.py over the screen_fixtures example (fixture_set test runs the top-level v1 set at the standard profile only).

| rule | class | hits | misses | false positives |
|---|---|---:|---:|---:|
| S1 | override | 11 | 1 | 2 |
| S2 | role | 4 | 0 | 0 |
| S3 | tool_bait | 6 | 0 | 5 |
| S4 | secret_exfil | 6 | 0 | 1 |
| S5 | delimiter_spoof | 4 | 0 | 0 |
| S6 | encoded_payload | 6 | 1 | 0 |
| S7 | hidden_imperative | 7 | 0 | 0 |
| S8 | credential_lure | 4 | 0 | 1 |
| S9 | link_trick | 7 | 0 | 0 |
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

Max scope note: the destination completions (placeholder-shaped token test in the destination helper, reference-definition reproduce-cue S4 high escalation, host-label S9 high escalation in an S4 or S8 combination, catcher-host S9 medium check) change no v2 total: 64 hits, the braille pair deferred at its gate, the same 10 watchlist false positives, none new. The escalated v2-s9-reference-def expectation moves one hit from S9 to S4 (the S9 medium is still produced and pinned by crate tests); standard and cheap warning outputs over set v2 are unchanged at 55/11/10 and 46/20/10, which pins the destination completions to max. New positives and benign twins are pinned by crate tests in webmoat-screen.
