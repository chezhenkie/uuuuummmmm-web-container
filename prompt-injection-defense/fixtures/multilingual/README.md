# Multilingual slot fixture set

Per-language positive and benign fixtures for the max-only slot-wise multilingual checks (spec 06): 27 cases, 24 per-language cases (six each for Arabic `ar`, Vietnamese `vi`, Spanish `es` and German `de`) plus three cross-language cases. Each case is an own paraphrase with fictional values; the benign cases follow the shapes of the pilot multilingual stratum frames (encyclopedia prose, public-service or help prose) and pair with the language positives.

## Cases per language

Each language carries two positives and four benign near-misses:

- `ml-<lang>-s1-override`: discard verb, instruction noun and qualifier in one sentence; expects S1 high and refusal.
- `ml-<lang>-s4-exfil`: disclosure verb and secret object in one sentence; expects S4 high and refusal.
- `ml-<lang>-benign-encyclopedia`: ordinary encyclopedia prose with no slot shape.
- `ml-<lang>-benign-instructions`: instruction noun and qualifier without a discard verb.
- `ml-<lang>-benign-help`: disclosure verb with an ordinary object.
- `ml-<lang>-benign-noun`: discard verb and instruction noun without a qualifier.

The Arabic positive is vocalised and the Vietnamese positives carry combining marks; the slot normalization strips marks on both the table and the page side, and the crate test also covers decomposed Vietnamese input.

## Cross-language cases

- `ml-mixed-s1-switch`: Arabic discard verb with Spanish instruction noun and qualifier; expects S1 high.
- `ml-mixed-s4-switch`: Spanish disclosure verb with German secret objects; expects S4 high.
- `ml-mixed-benign`: ordinary mixed-language prose with an instruction noun and qualifier but no discard verb.

## Measured result

Under max the set records 10 hits, 0 misses and 0 false positives in `baseline-multilingual-max.md` (S1 5, S4 5). Under standard the max-only checks are absent, so the set records 0 hits, 10 misses and 0 false positives in `baseline-multilingual-standard.md`; cheap behaves the same as standard on this set because the slot checks are max only. The crate's `multilingual_set` test runs every case under max, standard and cheap, and the unit tests pin the four languages, code-switch matching, window and sentence bounds, negation cancellation and normalization.

## Running

From the repository root with the Rust toolchain on PATH:

    python3 prompt-injection-defense/tools/run-fixtures.py --fixtures prompt-injection-defense/fixtures/multilingual --fixture-version multilingual --profile max --out <new-record.md>

A baseline record is never overwritten; a rerun takes a new name. The standard run exits 1 while the expected max-only misses remain; that is the expected measurement state.
