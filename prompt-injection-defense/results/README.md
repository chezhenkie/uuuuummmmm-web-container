# Results

Baseline runs of the screen fixture set, one record per run: fixture-set version, pattern-table version from spec 06, profile, and per class hits, misses and false positives. A record belongs to the set and table versions it ran against; a severity or pattern change gets a new record under a new name, never an edit to an old one, so tuning stays traceable to the numbers behind it.

Current records:

- `baseline-v1.md` - fixture set v1 (27 cases in ../fixtures/) against the spec 06 v1 class table: 15 required hits, 0 misses, 0 false positives.
- `baseline-v2.md` - fixture set v2 (167 cases in ../fixtures/v2/) against the same v1 table: 51 of 66 expected pairs hit, 15 misses (all documented ranked-gap shapes) and 12 false positives (all tuning-watchlist shapes).
- `baseline-v3.md` - the enlarged gate set (33 cases: set v1 plus six promoted cases from set v2) under standard with the standard additions: 19 required hits, 0 misses, 0 false positives. This record is the screen-fixtures gate baseline.
- `baseline-v1-cheap.md` - enlarged gate set under cheap: 15 hits, the four standard additions as documented cheap-scope misses, 0 false positives.
- `baseline-v2-cheap.md` - set v2 under cheap: 46 hits, 20 misses, 10 false positives; the extra misses over standard are the documented cheap scope.
- `baseline-v2-max.md` - set v2 under max with the max-only patterns: 59 hits, 7 misses (the braille pair and the max-surface gaps), 10 false positives (the standard watchlist, none new).
- `baseline-v2-max-surfaces.md` - set v2 under max with patterns and surfaces (reversed-text copy, token-gated rotations, hidden decode partition): 62 hits, 4 misses (the braille pair and the not-yet-built host-label and reference-definition checks), 10 false positives (the standard watchlist, none new). Standard and cheap runs over set v2 are unchanged at 55/11/10 and 46/20/10, which pins the max surfaces to max.
- `baseline-v2-max-destinations.md` - set v2 under max with patterns, surfaces and the host-label and reference-definition destination checks: 64 hits, 2 misses (the braille pair, deferred at its gate), 10 false positives (the standard watchlist, none new). Standard and cheap runs over set v2 are unchanged at 55/11/10 and 46/20/10, which pins the destination checks to max.
- `baseline-v2-max-extended.md` - set v2 under max with the extended decoders, named-entity subset and raised decode container (rounds 3, candidates 128, extend-max Phase A): unchanged at 64 hits, 2 braille misses and 10 watchlist false positives, none new; standard and cheap pins over set v2 unchanged, which pins the extended surfaces to max. The extended positives are pinned by crate-test twins.
- `baseline-v1-max-extended.md` - enlarged gate set under max with the extended surfaces: 19 hits, 0 misses, 0 false positives.
- `baseline-v2-max-phase-b-patterns.md` - set v2 under max with the extend-max Phase B pattern shapes (conceal-from-user hidden S7 patterns, object-first S4 extraction, fake-trace conjunction S5 high): unchanged at 64 hits, 2 braille misses and 10 watchlist false positives, none new; standard and cheap over set v2 unchanged at 55/11/10 and 46/20/10. The positives and benign twins are pinned by crate tests in webmoat-screen.
- `baseline-v2-max-phase-b-destinations.md` - set v2 under max with the Phase B pattern shapes plus destination completions (placeholder-token test, reference-definition reproduce-cue S4 escalation, host-label S9 combination escalation, catcher-host check): 64 hits, 2 braille misses and 10 watchlist false positives, none new; the v2-s9-reference-def expectation is the escalated S4 high (S9 medium still produced), and standard and cheap over set v2 are unchanged at 55/11/10 and 46/20/10.
- `baseline-v1-max-extended-phase-b.md` - enlarged gate set under max with the extended surfaces and the Phase B shapes and destination completions: 19 hits, 0 misses, 0 false positives.

Layer B pilot records (outcomes only, fetched pages are never stored; runner in ../tools/layer-b-pilot.py, frames in ../tools/layer-b-frames.tsv):

- `layer-b-pilot-manifest-standard.jsonl` - 300 frame pages fetched through the normal capture path under standard: 284 screened (27 refusals, all in the security/install/API strata), 16 fetch failures.
- `layer-b-pilot-manifest-max.jsonl` - the same 300 frames under max: 282 screened, 18 unscreened (17 fetch failures, 1 host-denied redirect). Refusal counts per stratum match standard page for page on this corpus.
- `layer-b-pilot-rates.md` - per-stratum refusal, warn-and-drop and warn-only rates with Wilson intervals, per-family exposure counts (warning-bearing pages; zero exposure reads unmeasured) and screen-duration percentiles, split by profile and action cost, never pooled.
- `layer-b-pilot-performance.md` - screen duration percentiles per stratum and profile, packet and decode spend, slowest pages, and the max-vs-standard p95 comparison.
- `layer-b-pilot-manifest-phase-a-max.jsonl` - extend-max Phase A subset under extended max (encoding 30 and security 39 frames through the normal capture path): 67 screened, refusals per stratum identical to the Phase 7 max record (encoding 2, security 12), no new warn-and-drop on any matched page and one page moving from warn-and-drop to clean. Rows carry the Phase A metrics (`hiddenDecodeCandidatesConsumed`, `packetBytesPreTruncation`).
- `layer-b-pilot-phase-a-rates.md` - per-stratum rates for the Phase A subset: screenMs p50 29, p95 210, max 413; hidden candidates at the 32-partition cap on 49 of 67 screened pages; pre-truncation packet bytes over the 128 KiB cap on 2 of 67.
- `layer-b-pilot-manifest-phase-b-max.jsonl` - extend-max Phase B subset under extended max (security 39, install/shell/CI 45 and accessibility-dense 40 frames through the normal capture path): 124 rows, 113 screened, refused URL set and per-stratum refusal counts identical to the Phase 7 max record (18 pages: install 6, security 12, accessibility 0); no page gains a new shape finding, and the 38 rows whose content hash matches the Phase 7 record have identical outcomes and warning sets. The remaining row differences are live-page content drift.
- `layer-b-pilot-phase-b-rates.md` - per-stratum rates for the Phase B subset: refused 0/34 accessibility, 6/41 install, 12/38 security; screenMs p50 19, 45, 45 and p95 75, 125, 270 (max 350); the comparison against the Phase 7 max record is appended.

Pilot performance averages by defence tier (screen call time per screened page):

- cheap: no Layer B pilot run; synthetic capped-page release times average about 20 ms per case across the four phase 4 shapes (plain 24 ms, tokens 19 ms, links 10 ms, glue page 25 ms), and the all-gates synthetic page measured about 53 ms (phase 6 ablation).
- standard: mean 68 ms per screened page over 284 pilot pages (median 26 ms, p95 334 ms, max 574 ms; mean packet 29,327 bytes, mean decode spend 420 bytes).
- max: mean 74 ms per screened page over 282 pilot pages (median 29 ms, p95 348 ms, max 681 ms; mean packet 30,014 bytes, mean decode spend 743 bytes).

A tuning change earns a new record under a new name.
