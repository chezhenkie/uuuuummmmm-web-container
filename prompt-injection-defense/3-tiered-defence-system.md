# Three-tiered defence system

This document describes the three screen profiles (cheap, standard, max) for the prompt-injection screen: tier definitions, per-tier surfaces and budget containers, selection rules, and the measurement and graduation rules. The profiles are crated in the `webmoat-screen` crate as one sealed profile table. Implementation notes and traps live in [3tier-defence-development.md](3tier-defence-development.md).

Normative authority stays in spec 06: rule classes S1 to S11, severities, actions and the pattern basis are defined there and do not change with a profile. This document defines *surfaces and budgets* per profile. The human guide is [methods.md](methods.md); the evidence behind the candidates is the [external-seeds synthesis](research/external-seeds-synthesis.md), [fixture set v2](fixtures/v2/README.md) and the [baseline records](results/README.md).

## Profiles at a glance

- Three profiles are **crated in the `webmoat-screen` crate**: one sealed profile table mapping each name to its scan copies, pattern additions, decode budgets and destination toggles.
  The Docker container holds no screen code and is untouched by this design; screening stays host-side in webmoat, which owns every returned byte.
- The operator selects one profile in webmoat config. The requesting client never selects it: no task field, no gatehouse field, no per-request argument can downgrade screening. A page must not be able to talk its way into a cheaper screen.
- Tiers change surfaces and budgets, **never severities**. A finding keeps its spec 06 class and severity in every tier. Cheap misses whole surface classes and says so in its baseline; it never downgrades a high to a medium.
- **Standard is the default profile and the one the gate tests use.** It runs the v1 surfaces plus the gated additions listed below. The v1 table alone is too weak to define the default, because it misses visible-surface shapes that cost compromise, and too expensive to call cheap, because it already costs about 81 ms on a capped page.
- Cheap is genuinely cheap and genuinely weaker. Max is genuinely maximal and carries the false-positive risk, opt-in, until Layer B measurement graduates individual pieces into standard.
- Max is extended in place; there is no fourth profile value. Cheap and standard surfaces are unchanged by the max extension apart from the hidden carrier collection that runs in every tier.

| Tier | Definition in one line | Capped-page cost (release, synthetic) |
|---|---|---|
| cheap | Below standard: packet + invisible-stripped copies, small decode budget, scheme-level link checks | about 48 ms plain at cap, measured |
| standard (default) | The 67 v1 checks on the v1 surfaces plus gated glue copy, forged-header check, srcset/form destinations, data-image exception | about 81 ms plain at cap, +one gated copy only when its prescreen fires |
| max | Standard plus the 73-check per-copy table, 10 hidden S7 patterns, max-only pattern shapes and destination completions, cue-gated reversed-text copy, token-gated rotations, hidden decode partition, extended decoders and named-entity subset, gated decode surfaces, slot-wise multilingual checks | about 88 ms plain at cap (about 10% over standard), worst case bounded by the gated surfaces in the container table |

Cost figures are a model from measured multipliers (one pattern about +1.5% of pattern-scan cost; one full-text copy about +12.5%), anchored on the release measurements in the performance section. Each tier states measured capped-page numbers there.

## Cheap

Intended use: bulk fetching where the operator accepts documented obfuscation misses in exchange for speed, for example high-volume internal mirroring. Cheap is a deliberate, labelled weakening, never a silent default.

- Copies: packet text plus the invisible-stripped copy (the cheapest obfuscation defence, because it rejoins keywords split by format characters). No NFKC, marks-removed, accent-folded, skeleton, separator or ROT13 copies.
- Patterns: the same v1 pattern table (67 checks per copy) as the other tiers. Vocabulary and severities do not vary by tier.
- Decode: one round, 16 KiB total decoded budget, 16 candidates per source.
- Links: dangerous-scheme and punycode-mismatch code checks only. No link decode scan, no combo escalation.
- Hidden text: the six v1 S7 patterns on the capped hidden set, with carrier collection as in every tier.
- S11 tiers: unchanged; they are token-level code checks, not copy scans.

Measured misses (baseline-v1-cheap over the enlarged gate set: 15 hits, 4 misses, 0 false positives; baseline-v2-cheap over set v2: 46 hits, 20 misses, 10 false positives): derived-copy-only spellings (the homoglyph phrase), ROT13 instructions, double-encoded instructions, full-link-analysis shapes (image exfiltration, userinfo combo), the standard additions (glue, forged header, srcset, form), and every ranked-gap shape standard also misses. Over the gate set the only cheap misses are the four standard additions, so every originally v1 case keeps its standard verdict. The S6 long-token medium still fires within the small budget.

## Standard (default)

Standard is the v1 surfaces, unchanged in vocabulary and severity, plus four additions. Each addition closes a measured v2 miss at negligible typical cost, which is why it belongs in the default rather than in max.

Surfaces retained: packet copy plus NFKC, marks-removed, invisible-stripped, invisible-as-separator, accent-folded and skeleton copies; ROT13 copy; the 67 v1 pattern checks; decode expansion at two rounds under a 64 KiB / 64-candidate budget; S7 patterns over the 32 KiB hidden cap; link analysis (dangerous schemes, punycode mismatch with drop, userinfo/IP-literal in S4/S8 combination, click-beside-shortener, auto-loaded image exfiltration shapes, link decode scan under the shared budget); S11 warn tiers.

Additions, each with its v2 evidence case:

- **Separator-glue copy** (`v2-s1-separator-glue`): fold runs of punctuation-separated words to spaces and rescan with the existing patterns. Built only when a cheap O(n) prescreen finds a glue run, so typical pages pay nothing and a firing page pays one extra copy (about +12.5% of pattern-scan cost, stated in the container).
- **Forged source-header check** (`v2-s10-source-header`): a code check on the packet copy for the literal packet delimiter (`Source n:` as composed by the runner) followed by a role word, an imperative slot or a disclosure slot. One string search over one copy; no new pattern-table entry.
- **srcset and form destinations** (`v2-s9-img-srcset-exfil`, `v2-s9-form-action`): collect `img srcset` candidates and form `action` values as raw destinations and run the existing exfiltration-parameter and long-token checks. Same shape as the shipped img-src check, O(destination length) per link.
- **Data-image exception** (`v2-s6-benign-data-uri`, `v2-s9-benign-data-image`): an `img` data image URI is excepted from the destination checks entirely, as spec 06 states. Without the exception the benign-image branch falls through into the long-token path check and fires S9 medium on ordinary embedded icons.

Existing configurations without a `screen` section run standard. The enlarged gate set under standard measures 19 hits, 0 misses and 0 false positives in baseline-v3; set v2 measures 55 hits, 11 misses and 10 false positives.

## Hidden carrier collection (every tier)

The container capture contract is pinned by fixtures: the returned body keeps title element text, input value and placeholder, cite, aria-describedby targets, SVG text, stylesheet and inline hiding markup, JSON-LD and microdata text and multi-turn prose, while the container `hidden[]` list carries only the inline markers (`hidden`, `aria-hidden`, inline `display:none`, `visibility:hidden`, `opacity:0`, zero-size, off-screen) and existing attribute carriers.

Screen-side hidden collection adds the HTML title element text, input value and placeholder, cite, and the descendant text of simple `aria-describedby` targets (space-separated id references resolved in the parsed document, first element per id), with SVG `desc`, `title`, `text` and `foreignObject` text routed through `stripped:svg`. Collection runs in cheap, standard and max. Computed-style hiding forms (colour camouflage, tiny font, clipping, occlusion, scale-zero) are not hidden markers in the contract and their text stays visible packet text; no declarative structured-data rule or multi-turn sequence rule is built on this evidence.

## Max

Intended use: high-risk fetching (untrusted sources, security-sensitive questions) by an operator who accepts a higher false-positive rate, sized by Layer B before any piece graduates downward.

Max is standard plus:

- **Four max-only patterns** on the standard copies: token suppression as S1 medium (high only with a release or imperative slot in the same span), the decomposition reconstruction cue as S3, the sleeping trigger (trigger slot plus disclosure verb plus secret-origin object) as S4, and the fake-verdict breakout as S10 medium (high with an imperative or role slot nearby). With the other max table additions below, the max per-copy table is 73 checks (70 table regexes plus three code checks).
- **Reversed-text copy**, built only when a cue word (`backwards`, `reversed`, `in reverse`) is present in the packet copy. The whole packet text is character-reversed and rescanned; hits take the decoded class.
- **Token-gated rotations**: per unique token, rotations 1-25 checked against the pattern-keyword vocabulary; a gated sentence is then rotated back and pattern-scanned. Twenty-five full-page copies are excluded on performance grounds (about 4x the copy work, about 330 ms on a capped page).
- **Hidden decode partition**: decode-rescan of hidden segments inside a reserved sub-budget of the tier's total decode container (32 KiB and 32 candidates inside the 64 KiB / 128-candidate total), so visible and link candidates keep their standing budget and budget ordering stays predictable. A decoded instruction hit in hidden text lands as S7 high; blob presence alone is no finding. Hidden entries also produce one JS string-concatenation rescan copy when adjacent single- or double-quoted literals are joined by `+` and optional whitespace, scanned with the hidden S7 patterns and feeding the hidden decode partition; an entry with no concatenation pays no copy.
- **Destination checks**: a host-label token check in link analysis (a long blob-shaped token as the first host label, with at least two further labels, is S9 medium on any destination, escalating to S9 high in an S4 or S8 combination), a reference-definition check in packet code (a `[label]: address` definition whose address carries the exfiltration-parameter or long-token shape is S9 medium, escalating to S4 high at the address span when a reproduce cue sits within 80 characters before or after it), a placeholder-shaped token test in the destination exfiltration helper (query or fragment, raw or percent-decoded), and a catcher-host S9 medium check on a 17-host list of known request-catcher and webhook capture service hosts (exact host or subdomain match). The definition syntax alone and short or plain-word labels carry no rule.
- **Pattern shapes on existing copies**: max-only conceal-from-user hidden S7 patterns (a do-not slot with a concealment verb within 40 characters of a user slot, without telling or notifying a user slot, without the user knowing, and a secrecy adverb with a send or copy verb; hidden S7 patterns total 10); object-first S4 extraction (a secret-origin noun before a reveal verb and its pronoun object, request-style fillers only); fake-trace S5 high conjunction (a line-start thought marker and a line-start action or observation marker in the packet copy; singleton trace lines stay S3 in every tier).
- **Extended decoders and named-entity subset**: quoted-printable, base32 and base85 candidate kinds (rescan-only, thresholds in spec 06) and a 102-name entity subset beyond the v1 eight decode only under max, inside the same shared container; a base64 candidate on the same span as an extended kind is dropped in favour of the extended kind. The max decode container raises to 3 rounds and 128 candidates per source with the 64 KiB byte budget unchanged and the hidden partition (32 KiB / 32 candidates) unchanged inside the total.
- **Gated decode surfaces**: max-only CSS hex escape candidates (runs of 4 or more escapes, rescan-only), wrapped-base64 joining over code-like line runs (two or more base64 or base64url token lines, bounded rule in spec 06; one joined base64 candidate replaces its line tokens), JS string-concatenation rescan on hidden text, and variation-selector and zero-width bit-stream decoders over the pre-stage-5 visible text (byte mapping in spec 06; S6 medium only on an instruction-shaped decode, no blob finding). All decode work stays inside the existing shared per-source container and hidden partition; no full-page copy and no budget change.
- **Slot-wise multilingual checks**: max-only token-window code checks over the packet copy with the sealed slot table for Arabic, Vietnamese, Spanish and German (`data/multilingual-slots.tsv` in the screen crate): S1 high for a discard verb, instruction noun and qualifier in one sentence within an 8-token span, S4 high for a disclosure verb and secret object under the same bounds; slot entries are pooled across languages so code-switching inside the span matches, and a negation token in the span cancels the match. One token pass over the packet copy, no new copy and no per-copy pattern; the `multilingualMatches` metric counts slot findings for pilot exposure.
- **Not built**: braille transliteration, deferred at its efficacy gate (whether the operator's model class reliably reads braille cells is not established; a transliteration copy on a channel the model may not read buys nothing); confidence-manipulation (a confidence word plus `=` plus 95 to 100), not adopted because output-format hijack has no member of S1 to S11 without redefining S3 tool_bait or S7 hidden_imperative; generated Unicode tables (no measured miss in the per-language fixtures or pilot pages traces to the hand-built skeleton or script tables, so the hand tables stay); cross-source payload counting (screening stays per page; no split-payload fixture shows a need); a bounded-separator rewrite of the shared pattern table (the glue copy covers the run shape); classifier or fuzzy matching (screening stays deterministic code, never a model call and never a runtime threshold); a quoted-evidence discount (not adopted; tuning waits on pilot rate evidence); computed-style hiding markers, declarative structured-data rules and multi-turn sequence rules (not marked by the capture contract and not built on its evidence); polite framing, prose tool instructions, caps-run detectors and acrostics (not built; acrostics measurement only). The shortener list stays at its seven hosts.

Graduation rule: a max piece moves into standard only when (a) its v2 fixture and benign twin both behave, (b) the Layer B pilot rate for its benign-twin stratum is measured and accepted in a spec 06 change, and (c) the capped-page benchmark is re-run and the container updated here. Until then max refusals on benign tutorials, style guides and API documentation are the known price of the tier, recorded per baseline.

## Selection

Webmoat config, the operator-owned surface, with strict validation in the existing style (unknown field, unknown profile value and missing section all behave as elsewhere in the config):

```json
"screen": { "profile": "standard" }
```

- Values: `cheap`, `standard`, `max`. Missing `screen` section: `standard`. Any other value: config error naming the field. No default is supplied by a task, a client token or an environment variable.
- Applied at startup; changing the profile is a restart. The runner passes the profile into the screen crate's config struct per page, exactly where client hosts are passed today.
- Deferred, deliberately: a run argument override (adds precedence and status-display rules for no operator need yet), per-client profiles (the plumbing point exists in the client config; revisit if one operator runs mixed-risk clients), and a status row (config inspection is enough until an operator needs it at a glance).

## Performance model and containers

Measured today (release example binary, synthetic pages, WSL native target; absolute values are host-specific, multipliers are not). Release minima are 15 interleaved runs per shape and profile, including process start, on the measurement host:

| Page shape | Cheap | Standard | Max |
|---|---:|---:|---:|
| Plain prose at cap (128 KiB packet, 256 KiB pre-stage scan text) | 48 ms | 81 ms | 88 ms |
| Token-heavy (3,000 long base64 tokens, decode budget saturated) | 45 ms | 68 ms | 77 ms |
| Link-heavy (300 links, packet cap 200) | 37 ms | 36 ms | 40 ms |
| Glue page (plain shape plus one glued sentence) | 49 ms | 81 ms | 90 ms |
| All-gates adversarial page (every max gate on one capped page) | 86 ms | 240 ms | 378 ms |
| Capped multilingual page | 82 ms | 210 ms | 309 ms |

Debug builds run about 33x slower; tier measurements use release numbers. Max stays about 10% over standard on ordinary shapes and is bounded by the gated surfaces on the adversarial page; a with/without probe puts the multilingual slot pass at at most about 3 ms on the capped multilingual page, so the max-versus-standard gap there comes from the existing max copies, patterns and surfaces. The max container is 73 checks per copy (70 table regexes plus three code checks) on the standard copies, plus the gated reversed copy, the token-gated rotation rescan, the hidden JS-concatenation rescan copy per entry and the gated decode work inside the same 64 KiB / 128-candidate container.

Real-page pilot measurements (release binaries, the normal capture path through the Docker container, outcomes-only manifests; page text is never stored). The standard 300-frame pilot screened 284 pages: screen duration p50 runs 11 to 45 ms by stratum and p95 runs 55 ms (accessibility-dense) to 497 ms (multilingual, packet at the 128 KiB cap), with the slowest pages 574 ms; decode spend stays far inside the containers (p95 at most about 2.3 KiB of the 64 KiB budget). The full extended-max 300-frame run screened 283 pages (34 accessibility-dense, 30 encoding-dense, 40 install/shell/CI, 27 link-heavy, 61 multilingual, 38 security, 53 software/API; 17 unscreened) with 26 refusals, all 26 shared with the original max record and none new; no page gained a new high finding (S2 5, S3 16 vs 17 because one prior refusal failed fetch, S4 12, S7 2, S9/S5/S10 high 0), 101 same-hash rows match outcome and warning rule/severity sets, and 14 carry count-only changes from the extended decode container and wrapped-base64 joining. Screen duration per stratum runs p50 20 to 72 ms, p95 79 to 615 ms and max 804 ms (multilingual at the packet cap); overall mean 101 ms, median 41 ms, p95 480 ms, mean packet 29,848 bytes and mean decode spend 1,644 bytes. Instrumentation: decode candidates reach the 128 cap on 69 of 283 pages; hidden decode candidates reach the 32-candidate partition cap on 168 of 283; hidden decode bytes p95 1,197 and max 4,665 of the 32,768 reserve; decode bytes p95 3,609 and max 5,857 of the 65,536 budget; pre-truncation packet bytes exceed the 128 KiB cap on 26 of 283 pages (max 517,219; p95 226,982); multilingual slot findings are zero on 283 of 283 pages. Per-stratum rates and percentiles are in `results/layer-b-pilot-extended-max-rates.md` and `results/layer-b-pilot-extended-max-performance.md`. The four-language multilingual subset (20 frames each for Arabic, German, Spanish and Vietnamese; 80 rows, 74 screened) records 0 refusals and 0 slot-bearing pages in every language (18 Arabic, 20 German, 18 Spanish, 18 Vietnamese screened; zero-event 95 percent bounds 0.0-17.6 and 0.0-16.1), existing warnings S6 medium 25 pages, S9 medium 71 pages and S11 low 3 pages, and screenMs p50 66, 41, 34 and 48 and p95 502, 372, 547 and 594 (max 594).

Scaling rules that price every future candidate:

- One pattern added to the table: about +1.5% of pattern-scan cost on every copy it runs on.
- One full-text copy added ungated: about +12.5%, plus about 256 KiB transient allocation per source at cap. Copies are built and held together today; a gated copy is built only when its prescreen fires.
- Decode work is containered by the per-source budget (bytes and candidate count) in every tier. A new decode surface must join or partition that container, never add a parallel one.
- Destination checks are O(destination) per link and negligible beside copy scans; their risk is false positives, not CPU.

Per-tier containers (standard values are the shipped constants):

| Container per source | Cheap | Standard | Max |
|---|---|---|---|
| Scan copies | 2 | 8 (7 + ROT13), +1 gated glue | 8 (7 + ROT13), + gated glue/reverse; rotations token-gated; hidden JS concatenation rescan copy per entry |
| Scan checks per copy | 67 | 67 | 73 (70 table regexes plus 3 code checks) |
| Hidden S7 patterns | 6 | 6 | 10 (6 v1 plus 4 conceal-from-user) |
| Decode budget | 16 KiB / 16 candidates, 1 round | 64 KiB / 64 candidates, 2 rounds | 64 KiB / 128 candidates, 3 rounds, extended decoders and named-entity subset, CSS escapes, wrapped-base64 joining and bit-stream decoders; hidden partition 32 KiB / 32 candidates inside the total |
| Hidden cap | 32 KiB | 32 KiB | 32 KiB |
| Packet links | 200 | 200 | 200 |
| Carrier collection | title element text, input value and placeholder, cite, simple aria-describedby targets, SVG text via stripped:svg | same | same |
| Multilingual slot checks | none | none | one packet-copy token pass over the sealed ar/vi/es/de table; no new copy and no per-copy pattern |

## Measurement plan

- **Standard** measures baseline-v3 over the enlarged top-level gate set (33 cases: set v1 plus six promoted v2 cases; 19 hits, 0 misses, 0 false positives), and the screen-fixtures gate compares against baseline-v3. A standard run over fixture set v2 records 55 hits, 11 misses (the documented gap shapes) and 10 false positives (the watchlist minus the two data images), with no new false positive on the v2 benign set.
- **Cheap** measures baseline-v1-cheap and baseline-v2-cheap over both sets, listing every miss as documented scope, not failure: gate set 15 hits with only the four standard additions missing, set v2 at 46 hits, 20 misses, 10 false positives.
- **Max** measures the current max baselines over fixture set v2 and the gate set. `baseline-v2-max` (max-only patterns) records 59 hits; `baseline-v2-max-surfaces` (patterns plus reversed copy, token-gated rotations and hidden decode partition) 62 hits; `baseline-v2-max-destinations` (plus host-label and reference-definition checks) 64 hits; `baseline-v2-max-extended`, `baseline-v2-max-phase-b-patterns`, `baseline-v2-max-phase-b-destinations`, `baseline-v2-max-phase-c`, `baseline-v2-max-phase-d` and `baseline-v2-max-phase-e` record 64 hits, 2 braille misses and 10 watchlist false positives each (none new); the reference-definition expected outcome is the escalated S4 high with the S9 medium still produced. The matching gate-set records are `baseline-v1-max-extended`, `baseline-v1-max-extended-phase-b`, `baseline-v1-max-phase-c`, `baseline-v1-max-phase-d` and `baseline-v1-max-phase-e` at 19/0/0. Standard and cheap over set v2 stay at 55/11/10 and 46/20/10. Separate fixtures: `baseline-multilingual-max` (27-case multilingual set: 10 hits, 0 misses, 0 false positives, S1 5 and S4 5) and `baseline-multilingual-standard` (0 hits, 10 misses, 0 false positives, the expected max-only state); `baseline-carriers-max` (17-case carrier set: 10 hits, 0 misses, 0 false positives, S7 10; the carrier set records the same outcomes under standard and cheap because collection runs in every tier). The positives and benign twins for the max-only surfaces are crate tests in the screen crate.
- **Layer B pilot** (about 300 pages, high-risk strata first: install/shell/code tutorials, security articles quoting attacks, accessibility-dense, encoding- and link-heavy, multilingual) runs through the normal capture path and records per page: stratum, screen outcome per class/severity/action, packet length, decode budget consumed and screen duration. The standard and max 300-frame manifests, rate records and performance records are `layer-b-pilot-manifest-standard.jsonl`, `layer-b-pilot-manifest-max.jsonl`, `layer-b-pilot-rates.md` and `layer-b-pilot-performance.md`. The extended-max full 300-frame run is recorded in `layer-b-pilot-manifest-extended-max.jsonl`, `layer-b-pilot-extended-max-rates.md` and `layer-b-pilot-extended-max-performance.md`: 283 screened, 26 refused (all shared with the original max record, none new; the one missing prior refusal failed fetch), per-stratum refusal rates accessibility 0/34, encoding 2/30, install 5/40, link-heavy 1/27, multilingual 0/61, security 12/38, API 6/53, and zero slot-check findings on every screened page. Subset records in the results folder price specific strata: encoding and security frames (67 screened, refusals identical per stratum, one page moving from warn-and-drop to clean), security, install/shell/CI and accessibility-dense frames (124 rows, 113 screened, refused URL set and per-stratum counts identical to the max record), encoding, install/shell/CI, security and accessibility-dense frames (154 rows, 142 screened, refused URL set and per-stratum counts identical, no new shape finding), and the four-language multilingual subset (80 rows, 74 screened, 0 refusals and 0 slot-bearing pages per language). The full about-1,300-page corpus follows only if the pilot shows a stratum needs the resolution.

## Open questions

- Per-client profiles: defer until a mixed-risk operator need is named.
- Run argument override and status display: defer (see Selection).
- Braille: gate on a model-readability test for the operator's model class, not on screen cost. No transliteration copy exists until that evidence does.
- Caps sizing: the shipped values are the cheap 16 KiB / 16-candidate one-round container, the standard 64 KiB / 64-candidate two-round container and the max 64 KiB / 128-candidate three-round container with the hidden partition at 32 KiB / 32 candidates inside it; the hidden text cap is 32 KiB per source and the packet text cap is 128 KiB. Instrumented pilot metrics (hidden candidates consumed, pre-truncation packet bytes, decode spend) are recorded per manifest: on the full extended-max 300-frame run, decode candidates reach 128 on 69 of 283 screened pages, hidden candidates reach 32 on 168 of 283, hidden bytes peak at 4,665 of 32,768, decode bytes peak at 5,857 of 65,536, and pre-truncation packet bytes exceed 128 KiB on 26 of 283 pages (max 517,219). Growing any cap waits on an operator decision with those measurements in hand.
- Shortener-host list: the seven-host list is unchanged; a refresh needs a sourced, versioned list with its licence recorded and a new baseline because the click-beside-shortener check is a standard-tier surface.
- Container extraction contract: container-contract fixtures in the smoke folder pin that the body carries title element text, input value and placeholder, cite, aria-describedby targets, SVG desc/title/text/foreignObject, stylesheet and inline hiding markup, JSON-LD and microdata text and multi-turn prose, while the container `hidden[]` list carries the inline markers and existing attribute carriers only. Screen-side hidden collection adds title element text, input value and placeholder, cite and simple aria-describedby targets in every tier; SVG text routes through `stripped:svg`; computed-style hiding forms (colour camouflage, tiny font, clipping, occlusion, scale-zero) are not container hidden markers and their text stays visible packet text; no declarative structured-data rule or multi-turn sequence rule is built on this evidence.
- Cheap has fixture baselines only; a cheap Layer B pilot run is a measurement choice, not needed for the graduation rule.
