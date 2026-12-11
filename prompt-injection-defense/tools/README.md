# Tools

Experiment harnesses for the prompt-injection screen live here: pattern variants tried against the fixture set before any spec change, decode and folding experiments, and runners that score a pattern set over `../fixtures/` into `../results/`.

`run-fixtures.py` drives the webmoat-screen `screen_fixtures` example over `../fixtures/` and writes a scored baseline record into `../results/` (hits, misses and false positives per class). The same set runs in verification as the webmoat-screen `fixture_set` test.

## Sample scanner (local reference, not published)

`sample-scanner/` holds the basis this work started from, the ghbalf fallback-guard skill: `SKILL.md` (model-facing defense rules) and `scan_content.py` (eight weighted regex categories with base64 decode-and-rescan), plus a screenshot of the source page. It is gitignored and excluded from the docs check by folder name: third-party reference material with emoji output that crashes on a cp1252 console, kept local only. Never edit it in place; copy it or adapt its pattern families into new tools here. Its risk score, recommendations and matched-text reporting were not adopted into spec 06; severities, actions and span-only warnings govern.
