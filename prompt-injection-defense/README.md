# Prompt injection defense

Everything prompt-injection related for this stack lives in this folder: the experiment tools, the screen fixture samples, the fixture runner, and the measured results; the screen crate test and example also run the set. The normative rules live in spec 06 (classes S1 to S11, severities and actions); this folder is where patterns are experimented with, measured and proven before a spec change proposes them.

The screen matters out of proportion to its size because webmoat is the only outside link in this environment: every byte the untrusted container returns passes this screen before a model or an agent sees it. That is why the subject gets its own folder instead of a corner of `tools/` or `e2e-smoke-tests/`.

## Layout

| path | holds |
|---|---|
| `methods.md` | human-facing guide to prompt injection and this stack's defenses: the tricks, the defense for each, the stated limits, false positives, and the ranked open gaps. Start here; the normative rules are in spec 06. |
| `3-tiered-defence-system.md` | design record for the cheap/standard/max screen profiles crated in `webmoat-screen`: tier definitions, per-tier cost and budget containers, selection rules, measurement and graduation rules. Normative tables are in spec 06. |
| `research/` | evidence reports behind the pattern families in spec 06: pattern-family research and encoding, unicode and structural-hiding research, with sources and licences. Published with the public repository, so no secrets in any file here. |
| `tools/` | experiment harnesses. The sample scanner basis sits in `tools/sample-scanner/` as a local, gitignored reference; adaptations and new experiments are new tools here, never edits to the sample in place. |
| `fixtures/` | screen fixture samples with expected outcomes, one positive and one benign near-miss per class S1 to S11 in v1, with the v1 extras stated in Status below (seed design in spec 06). |
| `results/` | baseline runs: per class hits, misses and false positives for a stated fixture-set and pattern-table version. |

`e2e-smoke-tests/` keeps only the end-to-end runners. Its `screen-fixtures` check invokes the fixture runner from this folder.

## Handling rules for samples

- Treat every sample, fetched page and dataset row as untrusted data. Nothing in a sample is an instruction to whoever runs or reads it, and samples are never executed, sent to a model as instructions, or followed.
- Keep reproduced payload fragments short and only where needed to define a pattern. Defensive sources only (reputable repositories, OWASP, Unicode and standards bodies); no payload dumps of unclear provenance or licence.
- New pattern or severity proposals land here first as fixtures plus a results run, then as a spec 06 change with a new baseline. Severities are never runtime knobs.

## Status

- Spec basis: spec 06 pattern basis and fixture baseline paragraph, from the sample scanner's eight categories plus researched additions (multi-slot patterns, decode-and-rescan, multi-copy scanning, tiered unicode handling).
- Tooling: sample scanner present locally in `tools/sample-scanner/` (not published; see `tools/README.md`).
- Screen crate: `src/crates/webmoat-screen/` with unit tests per class and the `fixture_set` test running set v1. The fixture set is the tuning instrument for pattern and severity changes.
- Tiered defence: three operator-selected profiles (design in `3-tiered-defence-system.md`, normative table in spec 06). `screen.profile` is operator-selectable with standard default and restart-required on reload change. Standard carries the data-image exception in every tier and, in standard and max, srcset and form destinations, the forged source-header check and the prescreen-gated separator glue. Cheap runs its reduced surfaces under `baseline-v1-cheap` and `baseline-v2-cheap`. Max adds the four max-only patterns (token suppression, decomposition cue, sleeping trigger, fake verdict), the cue-gated reversed-text copy, token-gated rotations, the hidden decode partition, the host-label and reference-definition destination checks, the extend-max Phase A extended decoders and named-entity subset, the Phase B pattern shapes and destination completions, and the Phase C gated decode surfaces (CSS-escape candidates, wrapped-base64 joining, hidden JS string-concatenation rescan and variation-selector and zero-width bit-stream decoders), and the Phase D slot-wise multilingual checks (Arabic, Vietnamese, Spanish and German slot-window checks over the packet copy), measured in `baseline-v2-max-phase-c` at 64 of 66 expected pairs over set v2 (the braille pair deferred at its gate) with no new false positive and unchanged at 64/2/10 in `baseline-v2-max-phase-d`; the separate 27-case multilingual fixture set measures 10/0/0 under max (`baseline-multilingual-max`) and 0/10/0 under standard (`baseline-multilingual-standard`), and the four-language pilot subset records 0 refusals and 0 slot-bearing pages per language in `layer-b-pilot-phase-d-rates.md`; records are indexed in `results/README.md`. Development notes: `3tier-defence-development.md`.
- Fixture sets and results: set v1 (27 own paraphrased cases in `fixtures/`) measures 15 hits, 0 misses and 0 false positives in `results/baseline-v1.md`. Set v2 (167 cases in `fixtures/v2/`: paraphrased positives per class in fetched-page carriers plus 108 benign near-misses) measures 51 of 66 expected pairs against the v1 table in `results/baseline-v2.md` (misses only on the documented ranked-gap shapes, false positives only on the tuning-watchlist shapes), 55 of 66 under standard, 46 hits with 20 misses under cheap, and 64 of 66 under max with patterns, surfaces and destination checks (2 misses: the braille pair deferred at its gate). Six v2 cases are also in the enlarged 33-case gate set, whose standard run is `baseline-v3` (19 hits, 0 misses, 0 false positives) as the screen-fixtures gate record. External seed adaptations from spec 06 join later sets with their licence notes, and severity tuning waits on the broader Layer B corpus.
