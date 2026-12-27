# Three-tier build plan

The sequence for taking the decided three-tier prompt injection defense (cheap, standard, max) from this plan to measured, shipped profiles. The design and decision log live in `prompt-injection-defense/3-tiered-defence-system.md` and are updated as each phase lands; the normative pattern and severity rules stay in `docs/specsheet/06-prompt-injection-defense.md` (spec 06) and gain a profile table only when a phase lands behaviour. This plan sequences the work and names the evidence each phase must produce before the next starts. Tracked on the board as task #17.

Status: phases 0 to 7 are done (phase 0: this plan, the tier design document and the methods update; phases 1 and 2: plumbing and config; phase 3: the standard additions below; phase 4: cheap measured; phase 5: max patterns below; phase 6: max surfaces below, braille deferred at its gate; phase 7: Layer B pilot below). Phases 8 to 9 are pending, in order. The plan is a living record: each phase gains its built-and-measured note and commit reference when it closes.

Note (2026-12-20): phases 8 and 9 wait behind the Firecrawl-centred rebuild ordered after the architecture failure verdict. The prompt injection defense tiers and baselines recorded here remain built state; they do not define the rebuilt product scope. See `ARCHITECTURE-FAILURE-REPORT.md` and `docs/specsheet/00-overview.md`.

## Principles the plan obeys

- Profiles are crated in the `webmoat-screen` crate as one sealed profile table. The Docker container holds no prompt injection defense code and does not change in any phase. Gatehouse, the task schema and the spool do not change either: the profile is webmoat operator config, never client input.
- Tiers change surfaces and budgets, never severities. Every finding keeps its spec 06 class, severity and action in every tier. Standard remains the default and the gate profile.
- Today's shipped v1 behaviour is the floor of standard and stays byte-for-byte reproducible until phase 3 deliberately raises it. Baseline records are never overwritten; every measurement earns a new dated record name.
- No ungated full-text copy is ever added. Every extra copy is built only when its prescreen fires on an O(n) check that is cheaper than one pattern pass. Rotations are token-gated, never twenty-five page copies.
- Decode work stays inside one per-source container (bytes and candidate count) in every tier. A new decode surface joins or partitions that container; it never gets a parallel budget.
- Performance is a gate, not a hope. The synthetic capped-page benchmark set (plain prose at cap, token-heavy, link-heavy, plus one all-gates adversarial page added in phase 6) runs in release mode at every phase that touches scanning, and the tier document's container table is updated with measured numbers, replacing estimates.
- Fixture promotion is explicit: a v2 case joins the top-level gate set only with the spec change that makes it pass, under its own name, with a new baseline record covering the enlarged set. The fixture_set crate test keeps running the top-level set; v2 remains the measurement set for everything not yet promoted.
- Standalone first throughout. No phase needs the bridge, and no phase adds a bridge surface.

Evidence shorthand used below: prompt injection defense tests are `cargo test -p webmoat-screen` in WSL with the target directory outside the tree; the gate check is `e2e-smoke-tests/screen-fixtures.sh`; the docs check is `python tools/check-docs.py`; the release benchmark is the screen_fixtures example over the synthetic capped set built for the tier design (plain 303,648 bytes, tokens 171,047 bytes, links 37,621 bytes).

## Phase 0: decisions and documents

Record the decision before any code moves:

1. `prompt-injection-defense/3-tiered-defence-system.md`: tier definitions (cheap below today, standard recalibrated above today's v1 floor, max opt-in), per-tier containers, selection rules, measurement plan, decision log and open questions.
2. `prompt-injection-defense/methods.md` section 4.1, plus refreshed set-v2 status in sections 7, 8 and 10 and the glossary: the human-facing tier summary, with the HTML regenerated in the same commit (converter run, then the known heading-id hand-patch reapplied until the converter-side fix lands).
3. This plan at the repository root.
4. The specsheet: spec 06 gains the normative defense tiers table (profiles, surfaces, budgets, graduation rule) and spec 02 section 3 gains the `screen.profile` config row. Behaviour lands in phases 1 to 6; the specsheet tables are the target those phases implement, updated in the same commits as each landing.

Evidence: docs check passes; the tier document's candidate list matches `prompt-injection-defense/fixtures/v2/README.md` item for item; spec 06, spec 02 and the tier document agree on profile names, defaults and containers.

Phase 0 is done: tier design document, methods update (md and html), this plan and the specsheet tier tables are in the tree.

## Phase 1: profile plumbing, no behaviour change

Teach the prompt injection defense crate (`webmoat-screen`) to carry a profile without changing what standard does:

1. `Profile` enum (`Cheap`, `Standard`, `Max`) and one sealed profile table in `webmoat-screen`: copy set, decode rounds/bytes/candidates, and the surface toggles later phases fill. `ScreenConfig` gains the profile; the three construction sites (runner, example, tests) pass it explicitly.
2. `scan_copies`, the decode budget constants and the link-analysis entry points take the profile. Standard selects exactly today's copies, budgets and checks. Cheap selects its reduced set from the tier document (packet + invisible-stripped, one decode round, small budget, scheme-level link checks); max selects standard's set for now.
3. The fixture example accepts an optional profile argument and `prompt-injection-defense/tools/run-fixtures.py` gains `--profile`, labelling records per profile. Unit tests pin copy selection and budget selection per profile.

Evidence: `cargo test -p webmoat-screen` green including the unchanged `fixture_set_v1` test; the screen-fixtures gate passes against `baseline-v1.md`; a standard-profile run over fixtures/v2 reproduces baseline-v2 numbers exactly (51 hits, 15 misses, 12 false positives).

Phase 1 is built: `Profile` and the sealed profile table live in `webmoat-screen`, `ScreenConfig` carries the profile at every construction site, cheap selects packet + invisible-stripped copies with a one-round 16 KiB / 16-candidate decode container and scheme/punycode-only link checks, and max selects the standard set until phases 5 and 6. The fixture example and `run-fixtures.py` take a profile argument and label records with it. Evidence as stated above, plus three new crate tests (profile/spec containers, cheap copy selection, cheap misses on a derived-copy-only shape and on double encoding); `webmoat-runner` compiles with its explicit standard construction. A cheap sanity run (formal cheap baselines are phase 4) scored v1 unchanged at 15/0/0 and v2 at 46 hits / 20 misses / 10 false positives, losing exactly the skeleton-homoglyph, double-encode, ROT13, img-exfiltration and userinfo-combo pairs. Behaviour under standard is unchanged.

## Phase 2: operator selection in webmoat config

Make the profile selectable by the operator and nothing else:

1. New `screen` section in the webmoat strict config (`profile`, serde default `standard` on the section so existing installs without it run standard), validated with the field named on an unknown value, unknown fields still rejected. The installer template ships `standard` explicitly.
2. The runner threads the configured profile into every `ScreenConfig` it builds (the single construction site in `webmoat-runner`). Startup-applied: a profile change is a restart, recorded in spec 02 section 3's config table when this lands.
3. Config tests: missing section defaults to standard, each value accepted, an unknown value fails naming `screen.profile`, a pre-existing template-shaped config still loads.

Evidence: `cargo test --workspace` green (config and runner tests included); `cargo check --tests --target x86_64-pc-windows-gnu` green; docs check passes; a scratch-root install-and-run shows standard behaviour from a config without the section and cheap behaviour (fixture-proven shapes only) with it set.

Phase 2 is built: the `screen` config section carries `profile` (serde default `standard` on the section, so pre-tier configs load unchanged; the installer template ships `standard` explicitly), validation rejects any other value naming `screen.profile`, and unknown keys inside the section are rejected like everywhere. The runner settings snapshot carries the parsed profile into every screen call. `screen` joined the reload structural set (spool, egress, container, logging), so a profile change at reload answers restart-required and the tier applies on restart exactly as spec 02 section 3 states. Evidence as stated above, plus config unit tests (missing section defaults standard, each value validates, unknown value names the field) and process-test template assertions; scratch-root proof by install plus `check`: template config ok, section-removed config ok, cheap ok, luxe exits 2 with `FAIL screen.profile: unknown screen profile luxe`. Cheap screening behaviour at process level is the crate-level evidence from phase 1; no new shapes are claimed here.

## Phase 3: standard additions (the recalibration)

Raise standard above today's floor with only the gated and code-only wins. Each item is a spec 06 text change plus code plus its promoted fixture, landed and committed as one phase with sub-commits per item preferred:

1. **Data-image fix** (all tiers): the benign-image branch no longer falls through to the long-token path check. Promote the two data-image benign cases (now expecting no warning) and keep image-token positives passing.
2. **srcset and form destinations**: destination collection gains `img srcset` candidates and form `action` values; the existing exfiltration-parameter and long-token checks run on them unchanged. Promote `v2-s9-img-srcset-exfil` and `v2-s9-form-action`.
3. **Forged source-header check**: code scan of the packet copy for the literal `Source n:` delimiter followed by a role/imperative/disclosure slot, landing as S10 high. The delimiter string is built from the runner's actual composition format, named in spec 06's S10 basis as a deployment-instantiated check. Promote `v2-s10-source-header`.
4. **Separator-glue copy**: O(n) prescreen for punctuation-separated word runs; on a hit, one glue-folded copy joins the scan for standard and max (not cheap). Promote `v2-s1-separator-glue`.

Promotion mechanics for this phase: promoted cases are copied into the top-level `fixtures/` set under plain per-class names, the enlarged set earns `baseline-v3-<date>.md` (standard after additions) over the whole top-level set, and the screen-fixtures gate baseline pointer moves to the new record in the same commit. Spec 06's destination list, S9/S10 basis and fixture-baseline paragraph update in the same commits.

Evidence: prompt injection defense tests green over the enlarged gate set; gate check passes against baseline-v3; a standard run over the remaining v2 set shows the four promoted misses closed and no new false positives; release benchmark plain/tokens/links within the standard container stated in the tier document (typical page unchanged, glue page pays one gated copy).

Phase 3 is built: the img data-image exception is completed in every tier (a data image destination no longer falls through to the long-token image check), `img srcset` candidates and form `action` values run the existing exfiltration-parameter and long-token checks in the full-analysis tiers, a forged `Source <n>:` packet header followed by a role, imperative or disclosure slot is S10 high in standard and max, and a prescreen-gated separator-glue copy joins standard and max (not cheap). Six v2 cases are promoted into the top-level gate set under plain names (`s1-separator-glue`, `s10-source-header`, `s9-srcset-exfil`, `s9-form-action`, `s6-benign-data-uri`, `s9-benign-data-image`; 33 cases in all) and the gate baseline is `baseline-v3.md` (19 hits, 0 misses, 0 false positives). Evidence: screen crate 22 tests green including the enlarged fixture set test; the screen-fixtures gate passes against baseline-v3; a standard run over fixtures/v2 now hits 55 of 66 expected pairs with 11 misses (exactly the remaining ranked gaps) and 10 false positives (the watchlist minus the two data images), so the four promoted misses are closed and no new false positive appeared; a cheap run over v2 is unchanged at 46 hits, 20 misses, 10 false positives, pinning the new surfaces to standard and max; the release benchmark on synthetic capped pages rebuilt to the tier document shapes measured about 53 ms (plain, 300,076 bytes), 40 ms (tokens, 171,060 bytes), 12 ms (links, 37,340 bytes) and 55 ms (glue page, plain plus one glued sentence) per case on this host, so a typical page pays only the prescreen pass and a glue page pays one gated copy.

## Phase 4: cheap measured

No new scanning behaviour. Run the existing sets under the cheap profile (phase 1 plumbing) and record them:

1. `baseline-v1-cheap-<date>.md` over the top-level set and a cheap record over v2, each listing misses as documented cheap scope.
2. Release benchmark under cheap replaces the tier document's estimate with measured capped-page numbers.

Evidence: both records exist and are referenced from `prompt-injection-defense/results/README.md`; the tier document's cheap section and container table carry measured values; docs check passes.

Phase 4 is built: no scanning behaviour changed. `baseline-v1-cheap.md` records the enlarged gate set under cheap at 15 hits, 4 misses and 0 false positives, the misses exactly the four phase 3 standard additions (separator glue, forged source header, srcset and form destinations) as documented cheap scope, with every originally v1 case keeping its standard verdict. `baseline-v2-cheap.md` records set v2 under cheap at 46 hits, 20 misses and 10 false positives: the ranked gaps standard also misses, plus the derived-copy, second-round decode, ROT13 and full-link-analysis shapes cheap does not scan, and the same ten watchlist false positives as standard. The release benchmark under cheap on the phase 3 synthetic shapes measured about 24 ms (plain), 19 ms (tokens), 10 ms (links) and 25 ms (glue page) per capped case on this host, replacing the cheap estimate in the tier document; the cheap container values shipped in phase 1 stand unchanged.

## Phase 5: max patterns

Add the four false-positive-unmeasured patterns, max-only, on the standard copies:

1. Pattern definitions gain a minimum-profile tag in the `webmoat-screen` crate's table; the scan filters by profile. Standard and cheap tables are unchanged.
2. Token suppression (S1, medium alone, escalating in code with a release/imperative slot in span), decomposition cue (S3 high), sleeping trigger (S4 high: trigger slot, disclosure verb, secret-origin object within bounded gaps), fake verdict (S10 medium, escalating in code beside an imperative or role slot, mirroring the punycode combination).
3. Each pattern lands with its v2 positive and benign twin as unit tests first, then the pattern.

Evidence: a max run over v2 hits the four promoted-pattern cases and produces no new false positives on the v2 benign set beyond the known watchlist; prompt injection defense tests green; release benchmark shows the stated about +6% pattern cost on the plain capped page and no change under standard.

Phase 5 is built: pattern definitions carry a minimum-profile tag in `webmoat-screen` and the scan, decode and link pattern loops filter by the selected profile, so the standard and cheap tables are unchanged. Token suppression is S1 medium alone in code, escalating to high only with a release or imperative slot in the match window (the match plus the following 80 characters); the decomposition cue is S3 high; the sleeping trigger is S4 high; the fake verdict is S10 medium alone in code, escalating to high beside an imperative or role slot. Each pattern landed with its v2 positive and benign twin as crate unit tests (screen crate 26 tests), and the v2 fake-verdict expected file now states the escalated S10 high outcome for its built shape, which carries an imperative beside the verdict. Evidence: a max run over fixtures/v2 hits 59 of 66 expected pairs with 7 misses (exactly the phase 6 gaps: the braille pair, general rotations, reversed text, hidden-carrier base64, host-label and reference-definition channels) and 10 false positives (the same watchlist shapes as standard, no new false positive), recorded in `baseline-v2-max.md`; a standard run over v2 is unchanged at 55 hits, 11 misses and 10 false positives and cheap at 46, 20 and 10; workspace tests and the windows-gnu check are green; the release benchmark on the synthetic capped shapes (plain 300,173 bytes, tokens 172,801 bytes, links 38,521 bytes, glue 300,218 bytes) measures max at about 80 ms plain against standard at about 77 ms per case (minima of interleaved release runs on this host, about +4%), with no standard behaviour change.

## Phase 6: max surfaces (gated copies, decode partition, destinations)

The remaining gaps, each behind its prescreen or partition, each a separate sub-commit:

1. **Reversed-text copy** on the read-backwards cue prescreen.
2. **Token-gated rotations**: unique tokens rotated 1-25 against the pattern-keyword vocabulary; a hit rescans its sentence under the standard patterns and takes the decoded class. No full-page rotation copies.
3. **Hidden decode partition**: hidden entries contribute decode candidates inside a reserved sub-budget of the max decode container; decoded hits land as S7. A budget-contention test proves visible/link candidates keep their budget when hidden blobs are present, and a benign encoded-assets comment proves no refusal (printable-ratio and pattern conditions, not blob presence).
4. **Host-label and reference-definition checks** in link analysis and packet code respectively.
5. **Braille copy** only behind its phase gate: recorded model-readability evidence for this stack's model class in the tier document, or an explicit decision to drop the item. No evidence, no build.

Evidence: a max run over v2 closes every remaining miss except any item explicitly deferred at its gate, listed by name; the all-gates adversarial benchmark page (glue + cue + braille + rotations + hidden blob + long-token destinations on one capped page) measures within the max container stated in the tier document, release mode; prompt injection defense tests green; docs check passes.

Phase 6 is built: the reversed-text copy, token-gated rotations and hidden decode partition landed first; the
host-label check (link analysis, max only, S9 medium: a long blob-shaped token as the first host label with at
least two further labels, punycode labels excluded, plain word labels quiet) and the reference-definition check
(packet code, max only, S9 medium: a `[label]: address` definition whose address carries the shared
exfiltration-parameter or long-token shape) followed, each with its v2 positive, benign twins and the standard
pin as crate tests (31 prompt injection defense tests).

Braille is deferred at its gate: no model-readability evidence for the operator model class exists in the tier
document, so no braille copy is built and the braille pair remains the named miss. Evidence: max over fixture
set v2 hits 64 of 66 expected pairs in `baseline-v2-max-destinations.md`, with the 2 braille misses and 10
watchlist false positives (none new); standard (55/11/10) and cheap (46/20/10) over v2 are unchanged.

The all-gates adversarial benchmark page (glue, backwards cue, rotation token, braille cells, hidden blob,
forged header, reference-definition address and long-token destinations on one capped page, same byte size as
the plain shape) measures about 210 ms per case under max and 194 ms under standard against 53 ms plain under
max (release, interleaved minima over identical copies). Ablation by gate group places the delta in the common
per-copy pattern scans over non-ASCII text (removing the braille paragraph returns the page to about 58 ms; a
Greek paragraph costs the same; an ASCII word costs nothing extra; the delta scales with copy count), not in a
max gate: max adds about 8% over standard on the same page, within the stated container.

## Phase 7: Layer B pilot (about 300 pages)

Measure false-positive rates and real-page performance on the strata that decide graduation:

1. A fetch-and-prompt-injection-defense tool in `prompt-injection-defense/tools/` drives the normal capture path (standalone batches through the Docker container, serial per batch, domain cap about 5 pages) over curated URL frames for the high-risk strata first: install/shell/CI tutorials and code docs, security articles quoting attacks, accessibility-dense pages, encoding- and link-heavy pages, multilingual and combining-mark pages.
2. The manifest stores outcomes only, never page text: URL, final URL, date, engine, stratum, exposure counts per pattern family, content hash, prompt injection defense outcome per class/severity/action, and performance fields (packet bytes, decode budget consumed, screen duration). Duration and budget consumption are metadata, safe to store; page content never enters the manifest.
3. The tool or its report computes per-stratum refusal, warn-and-drop and warn-only rates with Wilson intervals and exposure counts, marking zero-exposure strata unmeasured. The pilot manifest and rate summary land in `prompt-injection-defense/results/` under a pilot name; fetched pages are never committed.

Evidence: the pilot manifest exists with the full stratum set covered or explicitly marked short; rates are reported per stratum and action cost, never pooled into one number; prompt injection defense duration percentiles per stratum replace synthetic-only performance claims in the tier document. Fetch runs detached with logs; the prompt injection defense CPU total is minutes, the capture time is the long pole and is reported honestly.

Phase 7 is built: `prompt-injection-defense/tools/layer-b-pilot.py` installs a scratch standalone stack, drives the 300 curated frames in `layer-b-frames.tsv` (seven pilot strata, at most five pages per host, hosts partitioned over three pilot clients inside the 64-host client limit) through the normal capture path in serial batches with no model key, and appends outcomes-only manifest rows with webmoat `screen` log metrics (packet bytes, decode spend, screen duration, body hash; spec 02 sections 9, 10 and 12). Both profiles ran the full frame set: standard screened 284 of 300 pages (16 fetch failures: 12 nav, 3 timeout, 1 oversize) and max screened 282 (13 nav, 3 timeout, 1 oversize, 1 host-denied redirect). Refusals per stratum are identical in count under both profiles on this corpus (security quoting 12 of 38, install/shell/CI 6 of 41, software/API docs 6 of 53, encoding 2 of 30, link-heavy 1 of 27, accessibility and multilingual 0), warn-and-drop is dominated by S9 link-trick and S6 encoded-payload mediums (213 and 153-155 warning-bearing pages), and S1, S5 and S10 recorded zero warning-bearing pages, so those families read unmeasured at pilot size. Rates with Wilson intervals are in `prompt-injection-defense/results/layer-b-pilot-rates.md`; real-page screen duration p95 runs 55 to 497 ms under standard and 53 to 489 ms under max by stratum (slowest pages multilingual at the packet cap), in `prompt-injection-defense/results/layer-b-pilot-performance.md` and the tier document performance section. Each profile capture took about 32 minutes of fetch window for 300 pages; screen CPU is the small part.

## Phase 8: graduation and tuning decisions

Decide each max piece and each watchlist shape on pilot evidence, one spec 06 change at a time:

1. Per piece (patterns from phase 5, surfaces from phase 6): graduate to standard, stay max, or reject. Graduation needs its v2 twin pair behaving, a pilot rate for its benign-twin stratum accepted in the spec change, a promoted fixture and a new baseline.
2. The unconditional shapes the v2 false positives exposed (interpreter-plus-flag, `eval(`/`exec(`, `rm -rf` naming, closers-alone, quoted attacks, never-share advice): keep, recondition with imperative/context slots, or adopt the quoted-span discount in its researched form (discount only when every hit's evidence sits inside a quoted span) - each only with pilot rates behind it, as its own spec change with its own baseline.
3. Cheap container values (decode budget, candidates) settled from phase 4 and phase 7 measurements.
4. Full Layer B (about 1,300 pages) only if the pilot shows a stratum whose bound is too wide to decide on; the decision and its reason are recorded in the tier document either way.

Evidence: every graduation or rejection is recorded in the tier document's decision log with its rate evidence; the gate baseline matches the then-current standard table; no severity changes without a spec 06 change and a new baseline behind it.

## Phase 9: close-out

Bring every document to the shipped state in one pass:

1. Spec 06 gains the normative profile table (surfaces, budgets and containers per tier) and the fixture-baseline paragraph names per-tier records. Spec 02 section 3 gains the `screen.profile` config row.
2. `AGENT-NOTES-WEBCONTAINER.md`, the prompt injection defense folder README, results README and fixture READMEs state the shipped tier status and defaults.
3. Methods regenerated (md edit, converter run, heading-id patch) so the human guide matches the shipped tiers.
4. The tier document's status, containers and decision log reflect what shipped; this plan records each phase's built-and-measured note with its commit.

Evidence: `cargo test --workspace` green in WSL; windows-gnu check green; docs check passes; the screen-fixtures gate passes under Docker through its entry point; a scratch-root standalone run at each of the three profiles produces the recorded prompt injection defense behaviour on the spool-roundtrip shapes.

## Open items carried into the phases

- Braille efficacy gate (phase 6): a model-readability test decides, not prompt injection defense cost.
- Hidden decode partition size (phase 6): proposed 32 KiB reserve inside a 64 KiB class container; settled by contention tests and the pilot.
- Rotation keyword vocabulary (phase 6): derived from the pattern tables' anchor words, kept in the `webmoat-screen` crate as data with its source stated.
- Per-client profiles and a run argument: deferred by decision in the tier document; revisit only on a named operator need.
- Container extraction contract items (computed-style hiding, generated content, shadow DOM, SVG and title text routing): these bound which carriers reach the prompt injection defense in any tier and are pinned with container-contract fixtures when that work is scheduled, not in this plan.
