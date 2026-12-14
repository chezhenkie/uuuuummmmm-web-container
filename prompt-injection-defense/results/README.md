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

A tuning change earns a new record under a new name.
