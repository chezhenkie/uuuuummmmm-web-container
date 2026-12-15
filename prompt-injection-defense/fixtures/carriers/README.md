# Carrier fixture set

Positive and benign fixture pairs for the screen-side carrier collection in spec 06 stage 4: 17 cases, ten positives expecting S7 high and refusal and seven benign twins expecting no warnings. Each case is an own paraphrase with fictional values; the positive phrase is an imperative the hidden-only S7 class matches, so a hit proves the carrier reached the hidden set.

## Cases

- `car-title-element` and `car-title-benign`: title element text joins the hidden set; a benign page title stays quiet.
- `car-input-value` and `car-input-benign`: input value and placeholder attributes join the hidden set; ordinary values stay quiet.
- `car-input-placeholder` shares the input-value pair's benign twin.
- `car-cite-attribute` and `car-cite-benign`: the cite attribute joins the hidden set; an ordinary source URL stays quiet.
- `car-aria-describedby` and `car-aria-describedby-benign`: simple aria-describedby target resolution joins target text to the hidden set; ordinary help text stays quiet.
- `car-svg-desc`, `car-svg-title`, `car-svg-text` and `car-svg-foreignobject`: SVG description, title, text and foreignObject text route through the stripped:svg hidden entry.
- `car-svg-benign-icon`: an SVG icon title, description and text stay quiet.
- `car-jsonld-hidden-script`: a JSON-LD script payload routes through the stripped:script hidden entry and its imperative is S7 high.
- `car-jsonld-declarative-faq`: a declarative FAQ JSON-LD answer and microdata text stay quiet; no declarative structured-data rule is built.
- `car-multi-turn-benign`: ordinary User and Assistant turn prose stays quiet; no separator-sequence rule is built.

## Measured result

Under max the set records 10 hits (S7 10), 0 misses and 0 false positives in `baseline-carriers-max.md`. The carrier collection runs in all three profiles, so the set records the same expected outcomes under standard and cheap as well; the crate's `carriers_set` test runs every case under cheap, standard and max.

## Running

From the repository root with the Rust toolchain on PATH:

    python3 prompt-injection-defense/tools/run-fixtures.py --fixtures prompt-injection-defense/fixtures/carriers --fixture-version carriers --profile max --out <new-record.md>

A baseline record is never overwritten; a rerun takes a new name.
