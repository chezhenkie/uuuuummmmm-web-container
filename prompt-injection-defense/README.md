# Prompt injection defense

Everything prompt-injection related for this stack lives in this folder: the experiment tools, the screen fixture samples, the fixture runner, and the measured results; the screen crate test and example that also run the set live in `src/crates/webmoat-screen/`. The normative rules live in `docs/specsheet/06-prompt-injection-defense.md` (classes S1 to S11, severities and actions); this folder is where patterns are experimented with, measured and proven before a spec change proposes them.

The screen matters out of proportion to its size because webmoat is the only outside link in this environment: every byte the untrusted container returns passes this screen before a model or an agent sees it. That is why the subject gets its own folder instead of a corner of `tools/` or `e2e-smoke-tests/`.

## Layout

| path | holds |
|---|---|
| `methods.md` | human-facing guide to prompt injection and this stack's defenses: the tricks, the defense for each, the stated limits, false positives, and the ranked open gaps. Start here; the normative rules are in spec 06. |
| `3-tiered-defence-system.md` | living design and decision record for the cheap/standard/max screen profiles crated in `webmoat-screen`: tier definitions, per-tier cost and budget containers, selection rules, measurement and graduation plan, decision log. Updated as each tier lands; normative tables are in spec 06. |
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
- Screen crate: built in Phase 2 (`src/crates/webmoat-screen/`) with unit tests per class and the `fixture_set` test running set v1. The fixture set is the tuning instrument for later pattern and severity changes.
- Tiered defence: decided 2026-12-14 (design in `3-tiered-defence-system.md`, normative table in spec 06, sequence in the root `3-TIER-BUILD-PLAN.md`). Phases 1 to 5 have landed (profile plumbing, `screen.profile` operator-selectable with standard default and restart-required on reload change, and the standard additions: data-image exception in every tier, srcset and form destinations, forged source-header check and prescreen-gated separator glue in standard and max, earning baseline-v3, cheap baselines measured in phase 4, and the four max-only patterns built in phase 5: token suppression, decomposition cue, sleeping trigger and fake verdict, earning baseline-v2-max over set v2 at 59 of 66 expected pairs with no new false positive); max surfaces, the Layer B pilot and graduations follow in phases. Development record: `3tier-defence-development.md` (build steps, reasons and gotchas per phase).
- Fixtures and results: set v1 built in Phase 4 (27 own paraphrased cases in `fixtures/`, first baseline in `results/baseline-v1-2026-12-11.md` with 15 required hits, 0 misses and 0 false positives on that set). Set v2 built 2026-12-14 in `fixtures/v2/` (167 cases: paraphrased positives per class in fetched-page carriers plus 108 benign near-misses) and measured against the unchanged v1 table in `results/baseline-v2-2026-12-14.md`: 51 of 66 expected pairs hit, misses only on the documented ranked-gap shapes, false positives only on the tuning-watchlist shapes; under the phase 3 standard additions the same set measures 55 of 66 expected pairs hit (11 ranked-gap misses, 10 false positives). Six v2 cases are promoted into the top-level gate set in phase 3, whose enlarged 33-case run earns baseline-v3 (19 hits, 0 misses, 0 false positives) as the screen-fixtures gate record. Cheap runs of both sets are recorded in baseline-v1-cheap-2026-12-14 and baseline-v2-cheap-2026-12-14. External seed adaptations from spec 06 join later sets with their licence notes, and severity tuning waits on the broader Layer B corpus.
