# Results

Baseline runs of the screen fixture set, one record per run: date, fixture-set version, pattern-table version from spec 06, and per class hits, misses and false positives. A record belongs to the set and table versions it ran against; a severity or pattern change gets a new record, never an edit to an old one, so tuning decisions stay traceable to the numbers that justified them.

Status: first record in baseline-v1-2026-12-11.md: fixture set v1 against the spec 06 v1 class table as built in webmoat-screen, 27 cases, 15 required hits, 0 misses and 0 false positives. Second record in baseline-v2-2026-12-14.md: fixture set v2 (167 cases in ../fixtures/v2/) against the same unchanged v1 table, 51 of 66 expected pairs hit, 15 misses (all documented ranked-gap shapes) and 12 false positives (all tuning-watchlist shapes); no pattern or severity change followed from the measurement. A tuning change earns a new record under a new name.
