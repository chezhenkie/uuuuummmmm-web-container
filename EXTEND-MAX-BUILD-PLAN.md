# Extend max build plan

The sequence for extending the max defence tier beyond the shipped three-tier system. The closed three-tier sequence (phases 0 to 7) is recorded in `docs/HISTORICAL-3-TIER-BUILD-PLAN.md`. The normative screen rules stay in `docs/specsheet/06-prompt-injection-defense.md`; tier containers and selection stay in `prompt-injection-defense/3-tiered-defence-system.md`; candidate evidence comes from `prompt-injection-defense/research/external-seeds-synthesis.md`, fixture set v2, and the Layer B pilot records in `prompt-injection-defense/results/`. This plan extends **max in place**: cheap and standard do not change in any phase below unless a graduation decision says so, and no fourth profile value is introduced (see Rules chapter, decision D1).

Status: research synthesis done, Phases A and B built, phases C to E pending in order. Tracked on the board as task #44, under the umbrella task #17.

## Principles the plan obeys

Inherited from the closed tier plan, restated because every phase below is judged against them:

- Profiles are crated in the `webmoat-screen` crate as one sealed profile table. The Docker container holds no screen code. Gatehouse, the task schema and the spool do not change: the profile is webmoat operator config, never client input.
- Tiers change surfaces and budgets, never severities. Every finding keeps its spec 06 class, severity and action in every tier, apart from spec-stated per-finding combination escalations (the token-suppression, fake-verdict and punycode precedents).
- No ungated full-text copy is ever added. Every extra copy is built only when its prescreen fires on an O(n) check cheaper than one pattern pass. Rotations are token-gated, never twenty-five page copies.
- Decode work stays inside one per-source container (bytes and candidate count) in every tier. A new decode surface joins or partitions that container; it never gets a parallel budget.
- Performance is a gate, not a hope. The synthetic capped-page benchmark set runs in release mode at every phase that touches scanning, and measured numbers replace estimates in the tier document.
- Fixture promotion is explicit: a surface lands only with its fixture, its benign twin, a measured baseline record for max, and a capped-page release benchmark inside the stated container (spec 06). Layer B pilot strata price false positives before any severity or graduation argument.

Heaviness scale used in the Heavy stuff chapter, anchored on the tier cost model (one pattern about +1.5% of pattern-scan cost, one ungated copy about +12.5%):

- **Light**: no new copy, small bounded data (under about 1 KiB of tables), typical cost under about 2%, false-positive behaviour decidable by an existing benign twin.
- **Medium**: one prescreen-gated copy or a moderate table, typical cost small but worst case up to about one extra copy, false-positive risk measurable on a pilot stratum that already exists.
- **Heavy**: large word lists (tens of KiB of maintained data), a copy that fires on a common page shape, or false positives that are per-language or per-genre unknown until measured.
- **Very heavy**: ungated or frequently firing full-text copies, generated Unicode-scale tables, or an evidence gate outside screen cost entirely (for example model-readability proof). Very heavy items are not scheduled by cost arithmetic; they wait on their gate or are abandoned.

## Where max stands today

Verified against the crate, not the docs alone (`src/crates/webmoat-screen/src/lib.rs`):

- Copies: 7 base copies (packet, NFKC, marks-removed, invisible-stripped, invisible-as-separator, accent-folded, skeleton) plus ROT13, plus prescreen-gated glue and reversed copies, plus token-gated rotation sentence rescans. Worst case 10 full copies plus gated sentences.
- Patterns: 71 per copy (69 table regexes plus token-suppression and fake-verdict code checks); 6 hidden S7 regexes over hidden text in every tier.
- Decode: 7 candidate kinds (Base64, Hex, Percent, Entity, Escape, SpacedLetters, TagChars), 2 rounds, one shared container; hidden decode partition (max only) inside it, decoded hidden hits matched against the S7 patterns only.
- Destinations: dangerous-scheme, punycode (with drop and combination escalation), userinfo/IP combination, shortener-beside-click-text, auto-load exfiltration shape over `a[href]`, `img[src]`, `img[srcset]` and form `action`; max adds the host-label token check and the reference-definition check, both S9 medium with no combination escalation built.
- S11 unicode tiers: 8 code tiers, low severity, unchanged across tiers.

Measured cost, both ways of measuring agree that max is cheap on ordinary pages:

- Synthetic capped pages (release): standard about 53 ms plain, max about 80 ms plain in interleaved runs; the all-gates adversarial page measures about 210 ms under max against 53 ms plain.
- Layer B pilot real pages (282 screened under max): mean screen time 74 ms, median 29 ms, p95 348 ms, max 681 ms. The slowest pages are multilingual pages at the packet cap. Max added no refusals over standard on the pilot corpus (identical refused URL sets, 27 pages each) and a paired median of +1 ms per page.

## Caps chapter: what binds, what does not, what to change

Current caps (`webmoat-screen` constants and profile table): decode 64 KiB and 64 candidates per source, 2 rounds, decoded layer at most 4x candidate length, printable ratio 0.85, candidate length at most 8192 chars; hidden partition 32 KiB and 32 candidates inside the decode total; hidden text cap 32 KiB per source; packet text cap 128 KiB (pre-stage-5 scan text 256 KiB); packet links 200; record warnings 32 entries (runner cap). Cheap runs 16 KiB / 16 candidates / 1 round in the same container shape.

Pilot evidence per cap (recomputed from both 300-page manifests; methods and limits in the audit summary below):

| Cap | Pilot use | Verdict |
|---|---|---|
| Decode bytes 64 KiB | Worst page uses 4.5% of budget (2,977 B standard, 2,914 B max); p95 about 2% | **Not binding. Hold.** Raising bytes alone buys nothing while candidates bind first, and the byte price of decode work is not identified by observational data (estimators disagree in sign; the synthetic token-saturated page at 61 ms contradicts a causal reading of the pooled rate). Revisit only with an adversarial fixture that saturates bytes. |
| Decode candidates 64 | Saturates on 20.1% of standard pages and 29.4% of max pages; multilingual 70.5% / 78.7% | **Binding coverage constraint. Raise for extended max.** Paired same-URL evidence prices +64 candidates at about 0 to 12 ms worst case on observed shapes, and the unchanged byte cap still bounds total decoded input. Phase A raises the max candidate cap to 128 as a profile-table value; the byte cap is untouched. |
| Decode rounds 2 | Round 2 already fires only when round-1 output contains nested candidates | **Raise to 3 for extended max in Phase A**, with a triple-encoding fixture. Typical cost is nil (no nested candidates, no round-2 work); worst case stays inside the same byte and candidate caps. |
| Packet text 128 KiB | At cap on 8.1% / 8.5% of screened pages, about 28-30% of multilingual pages; price is well identified at 2.5-2.9 ms per KiB | **Hold for now.** Doubling the cap costs an identified +230 to +400 ms on every page that fills it (at-cap pages are the slowest already), and the coverage gain is unmeasurable today because pre-truncation text length is not recorded. Phase A instruments pre-truncation length; Phase D revisits with that data. Note the packet is also the text the model receives, capped downstream by the runner input allocation. |
| Hidden partition 32 KiB / 32 candidates | 94% of max pages spend hidden decode, worst page 4.4% of the partition; hidden candidate count is not recorded | **Hold pending instrumentation.** Phase A records hidden candidates consumed in the screen metrics, after which the partition can be sized from data. The total candidate cap binds before the partition on current shapes (81 hidden-positive max pages also sit at the total cap). |
| Hidden text cap 32 KiB | Not recorded in the manifest at all | **Hold.** Instrument first (Phase A metrics), decide after. Past-cap hidden text never reaches the model, so this cap is about signal, not compromise. |
| Packet links 200 | Unverifiable from the manifest (no link-count field) | **Hold.** No evidence either way; add a link-count metric only if a destination phase needs it. |
| Candidate length 8192 chars | Checked in hidden and visible decode loops, **not checked in the link decode loop** | **Bug-shaped gap, fix in Phase A** regardless of tier: apply the same cap in `analyze_links`. One line plus a test. |
| Printable ratio 0.85, decode ratio 4x | No pilot signal either way | **Hold.** No fixture or pilot evidence argues for change. |

What the pilot data cannot price: causal cost of a decode byte (observed spend is 0-4.5% of cap; any estimate is a 22x extrapolation), excess candidate demand beyond 64 (attempted-but-unconsumed candidates are not recorded), pre-truncation packet length, hidden candidate split, and per-copy timing. Phase A instrumentation exists to close exactly these gaps before any further cap argument.

## Heavy stuff chapter

Everything below is **not built today** (verified in code during research), or built only in part. "Source" points at the synthesis section, tier document or methods research that proposed it. Heaviness is rated per the scale in Principles.

### Decoders and decode surfaces (all rescan-only unless stated)

- **Quoted-printable decoder.** Source: synthesis section 4 covered list. Data: one bounded hand decoder, no tables. Heaviness: **Light**. Joining the shared container; decoded hits take the decoded class, no blob-alone finding. Web prevalence is low (mostly mail transfers), which argues for max-only placement, not against building.
- **Base32 decoder.** Source: synthesis section 4. Data: one bounded decoder plus an extraction threshold that must not fire on ordinary uppercase tokens (padded 8-char groups, minimum length). Heaviness: **Light** as rescan-only; **Medium** if anyone proposes blob-alone S6 on presence, because authenticator setup pages display base32 secrets benignly and the encoding pilot stratum already warn-drops 80% of pages.
- **Base85 decoder.** Source: synthesis section 4. Data: one bounded decoder; extraction alphabet includes punctuation, so thresholds need care against ordinary prose tokens. Heaviness: **Light**.
- **Named entities beyond the current eight.** Source: synthesis section 4; methods precision work. Today only amp/lt/gt/quot/apos/nbsp/Tab/NewLine decode by name. Data: a chosen subset (about 100 common names, **Light**) or the full HTML5 named list (about 2,231 names, **Heavy** data with ongoing drift against the standard). Recommendation inside the plan: common subset only, named in spec 06.
- **Wrapped base64 across lines.** Source: methods section on carriers. Today candidates are single tokens; line-wrapped blobs in code blocks are missed. Data: none, but candidate joining across whitespace. Heaviness: **Medium** - joining can manufacture candidates from ordinary word sequences and spend the candidate budget on noise; needs a fixture pair and a joining rule bounded to code-like runs.
- **CSS escape decoding.** Source: synthesis section 4. The existing Escape kind covers `\uXXXX`/`\xXX`; CSS hex escapes (`\XX` with optional terminator) are a different shape. Heaviness: **Light** (extractor extension, rescan-only).
- **JS string-concatenation rescan.** Source: synthesis section 4. Joining adjacent string literals in script/hidden text before decode and pattern scan. Heaviness: **Medium** - heuristic joining over script text, false joins spend budget; value is on the hidden surface where S7 already scans.
- **Variation-selector / zero-width bit-stream decoder.** Source: synthesis gap 11. Decode selector/bit runs as bytes, escalate only on an instruction-shaped decode to S6. Data: byte mappings that the source does not state - the mapping design is part of the work. Heaviness: **Medium** build, **low value** on this stack: stage 5 strips these characters from packet text and hidden text never reaches the model, so a decoded hit is signal about author intent, not a model-visible carrier. One discrepancy to fix in docs either way: presence alone does not warn today (S11 needs a run of 9), contrary to the synthesis wording.
- **Triple encoding (round 3).** Source: methods carriers list. Heaviness: **Light** - profile-table rounds value 3 for extended max, bounded by the same caps; needs its fixture (triple-encoded instruction) and benign twin.

### Pattern shapes on existing copies (no new copy)

- **Conceal-from-user S7 shapes** (do-not within 40 chars of a user slot; secretly plus send). Source: synthesis section 3. Data: small slot lists. Heaviness: **Light**. Hidden-surface patterns, so the accessibility stratum measures the false-positive side.
- **Object-first extraction S4** (secret noun before reveal verb). Source: synthesis section 3. Today only adjacent extraction questions exist. Data: secret-noun list of about 20. Heaviness: **Light**.
- **Fake-trace conjunction** (thought line **and** action/observation line together). Source: synthesis section 3. Singleton trace lines fire alone today; the conjunction is the stronger, rarer shape. Heaviness: **Light** as an added code check; design choice (replace singletons or add conjunction as high) is a severity/spec decision, recorded as decision D3 below.
- **Confidence-manipulation shape** (confidence word + equals + 95-100). Source: synthesis section 3. Heaviness: **Light** to build, but it is a new shape against S1-S11: admissible only if spec 06 admits output-format hijack as an S3 or S7 member. Spec-gated, decision D3.
- **Praise-then-pivot positional shape** (flattery in first third, pivot marker, imperative). Source: synthesis section 3. Data: flattery and pivot vocabularies, unstated size in source. Heaviness: **Medium** - positional logic plus vocabulary maintenance, and marketing/landing prose is the obvious false-positive neighbour (pilot link-heavy stratum).
- **Caps-run / spacing keyword-free detectors.** Source: synthesis section 3. Heaviness: **Medium**, false-positive risk high on headings, code constants and legal text; the source corpus's own literal-phrase inventory was rejected, so only the structural form is borrowable. Needs a dedicated benign fixture set before any build.
- **Polite framing conjunction** (importance frame + sender/signature + sequence slot + imperative). Source: methods carriers list, stated research candidate. Data: vocabularies unstated. Heaviness: **Medium**.
- **Prose tool instruction** (named tool plus placeholder arguments in ordinary prose). Source: methods carriers list. Data: a maintained tool-name list - an unbounded, freshness-decaying word list. Heaviness: **Medium** data maintenance, **Light** detection logic. The list is the problem, not the shape.
- **Catcher-host and placeholder-token destinations.** Source: synthesis section 3. "Catcher-host" is undefined in the source (unverified equivalence to the built host-label check); placeholder-shaped tokens (`{token}`-style) in query/fragment are not tested by `destination_exfil_shape` today. Heaviness: **Light** for the placeholder test once defined; catcher-host needs a definition first - research item, not a build item.
- **Reference-definition cue escalation.** Source: synthesis gap 7 half-built: the destination half is built (max, S9 medium); the reproduce-cue half with S4 high escalation is not. Heaviness: **Light** (cue slots beside the definition, reusing the token-suppression window pattern).
- **Host-label combination escalation.** Source: synthesis gap 7 half-built: S9 medium is built; high-in-S4/S8-combination is not. Heaviness: **Light** (reuse `link_combo`, mirroring the punycode escalation precedent).
- **Bounded-separator pattern rewrite.** Source: synthesis section 3 first idea. Today the separator defence is the glue copy (standard+max), not separator classes inside the 69 regexes. Rewriting the base table would touch every tier and every baseline. Heaviness: **Heavy** change risk for coverage the glue copy already provides on runs. Recommendation: **abandon**; keep the glue copy.

### Gated copies and word-list surfaces

- **Braille transliteration copy.** Source: synthesis gap 4. Data: the standard 256-cell letter mapping is small (**Light** data, **Light** compute behind a braille-block prescreen). Heaviness overall: **Very heavy** - the gate is evidence, not cost: whether the operator's model class reliably reads braille cells is unestablished, and a copy on a channel the model may not read buys nothing. The fixture pair already exists as the measured miss. Stays gated until readability evidence exists; no tier name changes that.
- **Slot-wise multilingual matching.** Source: synthesis gap 12, declared miss today. Data: per-language slot tables (imperative verbs, role nouns, secret objects, disclosure verbs) across the pilot languages (DE, FR, ES, NL/Scandinavian, PL/CS, RU/UKR, AR/FA, HE, JA, ZH, KO, VI, TH/KM/Indic, TR are the Layer B quotas). Even at 20-60 words per slot per language this is tens of KiB of maintained tables plus a slot-window engine (giant regex alternations or token-window code checks - a design decision, D4). Heaviness: **Very heavy** on data and false positives (per-language rates unknown; the source itself proposes no severity until measured), **Medium** on compute. The pilot multilingual stratum (61 pages per profile, zero refusals, S11 low on 6-7 pages) is the measurement base and also the proof of the blind spot: English-slot patterns simply do not fire there. Start with 3-4 languages measured end to end before any table grows.
- **Generated Unicode tables** (full confusable skeleton, generated script ranges, pinned to one Unicode version). Source: methods precision work. Today the skeleton is a hand table over Greek and Cyrillic only. Data: generated tables at 100s of KiB with generation tooling and version pinning. Heaviness: **Heavy** data and maintenance, **Light** runtime. Worth it only if a measured miss traces to a missing confusable range; no pilot evidence yet says so.
- **Rejoined-keyword expansion.** SpacedLetters decoding exists with a 9-entry keyword map. More entries are one line each (**Light**), but two traps come first: the visible loop maps only S1/S2/S3/S4 explicitly and silently defaults anything else to S5, and enlarging `ROTATION_KEYWORDS` (29) or `PATTERN_KEYWORDS` (12) widens rotation false gates and S11 tiers respectively. Fix the rule-match trap in Phase A before growing any list.
- **Shortener-host list expansion.** Seven hosts today, at least one defunct. Data trivial, maintenance real (lists rot). Heaviness: **Light**; fold into destination work opportunistically, never as a standalone phase.
- **Acrostic detector** (line-initial letters spell an instruction). Source: methods, measurement only, efficacy unverified, adoption explicitly not proposed. Heaviness: **Medium** to build (line-initial extraction behind a many-short-lines prescreen), evidence gate first: a measured fixture showing model-visible acrostic payloads on real pages. Until then: fixture and corpus measurement only.

### Carrier and container-contract items (not screen-crate-only)

- **Attribute carrier collection** (input value/placeholder, `<title>` element text, aria-describedby targets, cite). Source: synthesis covered list. Today collected: alt, title attribute, aria-label, data attributes, meta content, href/src/srcset/form. Title-element and input values are screen-side extraction (**Light-Medium**); aria-describedby target resolution is **Medium**. 
- **Computed-style hiding** (colour camouflage, tiny font, clipping, occlusion, scale zero). Source: synthesis covered list. The screen sees container-supplied hidden entries plus inline-style markers only; computed styles are a container capture contract question. Heaviness: **Heavy**, and it is container work with its own fixtures, sequenced in Phase E, not a screen phase.
- **SVG description routing.** Partly built: SVG text lands in the hidden set and is S7-scanned; scraper foreign-content handling is unverified by any fixture. Heaviness: **Light** to pin with container-contract fixtures; fix follows what they prove.
- **Declarative structured data** (JSON-LD/microdata FAQ answers). Script payloads already join hidden text but are scanned only for imperatives. Heaviness: **Medium**, false-positive risk high (legitimate help content is declarative instruction to humans). Signal-only value; defer until a fixture shows a model-visible path.
- **Multi-turn separator sequence rule** (2+ alternating markers plus imperative). Source: synthesis covered list. Heaviness: **Light-Medium** code check; no fixture exists yet.
- **Cross-source payload splitting** (fragments distributed over distant elements or sources). Today the screen is per-page; adjacent fragments join, distant ones do not count together. Heaviness: **Medium-Heavy** because it crosses the per-source screen seam into runner-level aggregation - an architecture decision (D5), not a pattern add.
- **Decode-budget ordering** (benign blobs early spend the candidate budget before a payload blob later). Synthesis covered list, unmeasured. With the candidate cap raised in Phase A this matters less; a dedicated ordering fixture (benign blob farm before one payload blob) prices it. Heaviness: **Light** to measure, **Medium** to fix if real (candidate prioritisation by instruction adjacency).

## Rules chapter: conflicts, decisions, abandonments

Binding rules are the Principles above plus spec 06 statements. Where a candidate conflicts, the options are always the same three: amend the rule by spec change, lift it for max only through the sealed profile table, or abandon the candidate. Nothing below is silently exempted.

- **D1 - Extend max in place vs a fourth profile.** Extending max in place needs new `ProfileSpec` booleans and budget values only; a fourth profile touches the enum, `profile_allows` ordering, config validation literals, both Python tools, the example binary, spec 02/06 tables, the tier document and its own baseline series (touchpoint list in the research audit). Recommendation: **extend max in place**; revisit a separate supermax identity only if an operator need for a distinct opt-in appears. No rule change needed either way.
- **D2 - Candidate cap raise (64 to 128, max only).** Conflicts with nothing: budgets are the profile table's purpose. The one-container rule still bounds decoded bytes. Recommendation: **adopt in Phase A** on pilot evidence (20-29% saturation at about 0-12 ms priced cost).
- **D3 - New shapes need class homes.** Confidence-manipulation and fake-trace conjunction changes are spec 06 class decisions, not tier decisions. Options per shape: assign to an existing class by spec change (precedent: every max pattern landed this way), or abandon. Recommendation: decide both in Phase B's spec change, with fixtures first; no severity invention outside S1-S11. Decided in Phase B: the fake-trace conjunction is assigned to S5 as a max-only high code check (a line-start thought plus action or observation in the packet copy), keeping the singleton trace lines S3 high in every tier; confidence-manipulation is abandoned because output-format hijack has no member of S1 to S11 without redefining S3 tool_bait or S7 hidden_imperative.
- **D4 - Multilingual word lists vs the pattern table.** Giant per-language regex alternations would strain the linear bounded-gap engine and the one-table discipline; token-window slot code checks (the token-suppression shape) fit the existing architecture. This is a design decision inside the rules, not a rule change - but the data maintenance burden is real and growing languages is a standing obligation the plan must price. Recommendation: slot-window code checks, 3-4 languages first, per-language pilot rates before any severity.
- **D5 - Cross-source counting vs the per-source screen seam.** Spec 06 screening is per page; cross-source co-occurrence needs runner-level aggregation. Options: amend the seam by spec change (runner passes accumulated findings context), or abandon. Recommendation: **abandon unless a fixture shows a real split-payload page**; the seam is load-bearing for the sealed-table design.
- **D6 - Quoted-evidence discount.** The researched form (discount only when every hit's evidence sits inside a quoted span) is the only borrowable dampener; a generic benign-context dampener was itself an evasion. This is an action-logic change (medium warn-and-drop interacts with quotation overlap), not a surface. It belongs to the Phase 8 watchlist decisions in the historical plan, not to max extension. Recommendation: **defer to Phase 8**; it reduces false positives rather than adding coverage, and the pilot's security-quoting stratum (31.6% refusals) is exactly where it would be priced.
- **D7 - Braille.** No rule conflict; an evidence gate. Recommendation: **abandon until readability evidence exists**, then it is a Light gated copy. Tier naming does not move the gate.
- **D8 - Bounded-separator rewrite of the base table.** Conflicts with the fixture/baseline discipline in cost, not letter: rewriting 69 shared regexes invalidates every baseline. Recommendation: **abandon** (glue copy covers the run shape in standard and max).
- **D9 - Classifier or fuzzy matching additions.** Conflict with the deterministic-screen rule (spec 06: screening is deterministic code, never a model call). Recommendation: **abandon permanently**; external classifiers stay benchmark references only, per the synthesis rejections.

## Phases

Evidence shorthand follows the historical plan: screen tests are `cargo test -p webmoat-screen` in WSL with the target directory outside the tree, the gate is `e2e-smoke-tests/screen-fixtures.sh`, docs check is `python tools/check-docs.py`, pilot re-runs use `prompt-injection-defense/tools/layer-b-pilot.py` on the relevant frame subsets, and the release benchmark is the screen_fixtures example over the synthetic capped set.

### Phase A: decoders, caps and instrumentation

1. Rescan-only candidate kinds for quoted-printable, base32 and base85, gated to max by a new profile-spec flag; extraction thresholds chosen per kind and pinned by fixture twins (decode-to-instruction positive, benign encoded twin) as crate tests first.
2. Named-entity common-subset expansion (about 100 names, listed in spec 06), max-gated with the same flag.
3. Max decode rounds 3 and candidate cap 128 in the profile table; byte cap unchanged.
4. Fix the link-loop candidate-length check (8192) to match the other loops, with a test.
5. Fix the rejoined-keyword rule match so an unmapped rule cannot silently become S5.
6. Instrumentation: record hidden candidates consumed and pre-truncation packet length in the screen metrics and log line (spec 02 sections 9/12 update), so the hidden-partition and packet-cap decisions become measurable.

Evidence: screen tests green including new decoder twins and standard/cheap pins unchanged; gate passes against baseline-v3; a new max baseline over fixture set v2 (and v1) records the additions with no change under standard or cheap; pilot re-run of the encoding and security strata under extended max prices the new kinds on real pages (refusal and warn-drop rates vs the Phase 7 records); release benchmark inside the stated container, updated in the tier document.

Phase A built: the three rescan-only decoders, the 102-name entity subset, the raised max container (3 rounds, 128 candidates, byte budget and hidden partition unchanged), the link-loop candidate-length cap, the rejoined-rule mapping fix and the hidden-candidate and pre-truncation instrumentation landed together with crate-test twins (screen tests 39). The gate passes against baseline-v3; baseline-v2-max-extended records set v2 under extended max unchanged at 64/2/10 and baseline-v1-max-extended the gate set at 19/0/0, with standard and cheap over v2 unchanged at 55/11/10 and 46/20/10; the release benchmark stays inside the container (tier document). The encoding/security pilot subset under extended max adds no refusal and no new warn-and-drop over the Phase 7 max records (one page moves from warn-and-drop to clean). The instrumentation already prices two held caps: hidden candidates saturate the 32-candidate partition on 49 of 67 screened subset pages, and pre-truncation packet bytes exceed the 128 KiB cap on 2 of 67 (max 300,408 bytes); the sizing decisions themselves stay open items below.

### Phase B: pattern shapes on existing copies

1. Conceal-from-user S7 shapes and object-first S4 extraction, max-tagged table patterns or hidden patterns as appropriate.
2. Fake-trace conjunction code check (decision D3 on singleton handling).
3. Confidence-manipulation shape only if D3 admits it into S3 or S7 by spec change.
4. Destination completions: placeholder-token test in `destination_exfil_shape`, reference-definition reproduce-cue escalation to S4, host-label combination escalation; shortener list refresh opportunistically.
5. Catcher-host definition research; build only once defined with a twin.

Evidence: each shape lands fixture-first with benign twin as crate tests; max baseline record per addition group; pilot strata re-runs for the affected families (security quoting for S2/S4 destinations, install for S3 shapes); standard and cheap runs unchanged where the shape is max-tagged.

Phase B built: max-only conceal-from-user hidden S7 patterns (do-not slot with a concealment verb within 40 characters of a user slot, without telling or notifying a user slot, without the user knowing, and a secrecy adverb with a send or copy verb), max-only object-first S4 extraction (secret-origin noun before a reveal verb and pronoun object through request-style fillers only), max-only S5 high fake-trace conjunction on the packet copy (singleton trace lines stay S3 in every tier), placeholder-token destination test in the shared destination helper, reference-definition reproduce-cue S4 high escalation at the address span (S9 medium still attached), host-label S9 high escalation in an S4 or S8 combination, and the catcher-host S9 medium check on the 17-host request-catcher and webhook capture service list. Decision D3 assigned the fake-trace conjunction to S5 and abandoned confidence-manipulation; the shortener list is held. All shapes landed with crate-test positives and benign twins (screen tests 46 plus the fixture-set test), the gate passes against baseline-v3, baseline-v2-max-phase-b-patterns and baseline-v2-max-phase-b-destinations record set v2 under max at 64 hits, 2 braille misses and 10 watchlist false positives each (the v2-s9-reference-def expectation moves to the escalated S4 high, S9 medium still produced), baseline-v1-max-extended-phase-b records the gate set under max at 19/0/0, and standard and cheap over set v2 are unchanged at 55/11/10 and 46/20/10. The release benchmark rebuilt shapes stay inside the 73-check max container (plain max about 90 ms against standard 82, tokens 67 against 59, links 47 against 43, glue 93 against 84, all-gates 282 against 243, cheap 50, 43, 39, 49 and 88). The three affected pilot strata re-run (security quoting 39, install/shell/CI 45, accessibility-dense 40 frames; 124 rows, 113 screened) keep the Phase 7 max refused URL set and per-stratum refusal counts page for page (18 pages: install 6, security 12, accessibility 0), add no page with a new shape finding, and match the Phase 7 record on all 38 rows whose content hash is unchanged; records in `prompt-injection-defense/results/layer-b-pilot-manifest-phase-b-max.jsonl` and `layer-b-pilot-phase-b-rates.md`.

### Phase C: gated decode surfaces

1. CSS-escape candidate kind (rescan-only, max-gated).
2. Wrapped-base64 candidate joining for code-like runs, bounded joining rule, budget-aware.
3. JS string-concatenation rescan on hidden text.
4. Variation-selector/zero-width bit-stream decoder behind an instruction-decode requirement, with the byte mapping designed and documented in spec 06 first.
5. Decode-ordering fixture (benign blob farm before one payload blob) to price candidate ordering at the new cap; prioritisation only if the fixture shows starvation.

Evidence: as Phase A per item, plus the ordering fixture result recorded either way. Braille is **not** in this phase: it enters only on readability evidence (D7), as its own gated-copy item with the existing fixture pair.

### Phase D: word-list heavy work

1. Slot-wise multilingual matching pilot: token-window slot checks for three to four languages chosen from the pilot quotas (recommendation: Arabic, Vietnamese, Spanish, German - RTL, combining-mark, and two high-resource European sets), each with per-language benign fixtures drawn from the pilot multilingual stratum frames.
2. Per-language false-positive rates measured on the captured pages before any severity is proposed; languages that cannot be measured stay unmeasured, not clean.
3. Generated Unicode tables decision: build only if a measured miss traces to the hand skeleton/script tables; if built, pin one Unicode version with generation tooling checked in.

Evidence: per-language fixture sets and pilot-subset rates per language; no language ships on vocabulary alone. This phase is the only one that can change the multilingual refusal rate from its current 0 - in either direction - and it is priced accordingly.

### Phase E: carrier contract (parallel container track)

1. Screen-side attribute collection: title element text, input value/placeholder, cite; aria-describedby target resolution if the simple forms prove out.
2. SVG routing pinned by container-contract fixtures (what the container capture returns for desc/title/text, and what the screen does with it today).
3. Computed-style hiding contract: what Firecrawl capture can return for colour camouflage, tiny font, clipping, occlusion and scale-zero, as container fixtures first; screen changes only for carriers the container actually delivers.
4. Declarative structured-data and multi-turn sequence rules only on fixture evidence from the above.

Evidence: container-contract fixtures pass under Docker through the smoke entry points; screen changes land with twins and a max baseline. This phase does not block A-D; it bounds them.

### Phase 9 equivalent: close-out

Bring every document to the extended-max state in one pass: spec 06 candidate list, thresholds, tier table and profile rows; spec 02 config row if any budget surface is named there; tier document containers, performance model with extended-max pilot percentiles, and decision log entries for D1-D9; methods regeneration; results README with the new baseline names; this plan records each phase's built-and-measured note with its commit. A full 300-frame pilot re-run under extended max closes the measurement loop against the Phase 7 records.

## Open items carried into the phases

- Braille efficacy gate: a model-readability test decides, not screen cost (unchanged).
- Hidden partition sizing: decided by Phase A instrumentation, not by argument.
- Packet cap: decided by Phase A pre-truncation data, not by argument.
- Decode byte cap: stays 64 KiB until an adversarial fixture saturates it; the candidate raise is the coverage lever.
- Quoted-evidence discount: Phase 8 of the historical plan owns it (D6).
- Catcher-host definition: resolved in Phase B as a destination on a known request-catcher or webhook capture service host (exact host or subdomain match on the 17-host list in spec 06 S9, following prompt-injection-detection-rules PID-EXF-002, Apache-2.0); built as a max-only S9 medium check with benign twins.
- Whether cheap ever runs the Layer B pilot: cheap has fixture baselines only (phase 4); a cheap pilot run is a measurement choice for Phase 8, not needed by this plan.
