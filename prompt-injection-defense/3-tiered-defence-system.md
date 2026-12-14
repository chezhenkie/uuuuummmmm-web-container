# Three-tiered defence system

Status: decided 2026-12-14. Phases 1 to 5 have landed (profile plumbing in the `webmoat-screen` crate, `screen.profile` operator config with standard default, the four standard additions below with baseline-v3 earned over the enlarged 33-case gate set, the cheap baselines, and the four max-only patterns below with baseline-v2-max earned over fixture set v2); phases 6 to 9 are pending in the root build plan. Build steps, reasons and gotchas are recorded in the companion development record (`3tier-defence-development.md`). This document is the living design and decision record for the three screen profiles (cheap, standard, max) on task #17. It is updated as each tier is specced, built, measured or revised, and the decision log at the end records every change of mind with its evidence.

Normative authority stays in [spec 06](../docs/specsheet/06-prompt-injection-defense.md): rule classes S1 to S11, severities, actions and the pattern basis are defined there and do not change with a profile. This document defines *surfaces and budgets* per profile. The human guide is [methods.md](methods.md); the evidence behind the candidates is the [external-seeds synthesis](research/external-seeds-2026-12-14.md), [fixture set v2](fixtures/v2/README.md) and [baseline v2](results/baseline-v2-2026-12-14.md).

## Decisions in one page

- Three profiles are **crated in the `webmoat-screen` crate**: one sealed profile table mapping each name to its scan copies, pattern additions, decode budgets and destination toggles. The Docker container holds no screen code and is untouched by this design; screening stays host-side in webmoat, which owns every returned byte.
- The operator selects one profile in webmoat config. The requesting client never selects it: no task field, no gatehouse field, no per-request argument can downgrade screening. A page must not be able to talk its way into a cheaper screen.
- Tiers change surfaces and budgets, **never severities**. A finding keeps its spec 06 class and severity in every tier. Cheap misses whole surface classes and says so in its baseline; it never downgrades a high to a medium.
- **Standard is recalibrated above today's v1 table.** Today's screen is the floor of standard, not its definition: it already costs 82 ms on a capped page (8 copies x 67 patterns), so it was never performance-cheap, but as a default it misses visible-surface shapes that cost compromise. Standard therefore adds the gated, near-zero-typical-cost wins listed below.
- Cheap is genuinely cheap and genuinely weaker. Max is genuinely maximal and carries the false-positive risk, opt-in, until Layer B measurement graduates individual pieces into standard.
- Every tier states a **worst-case container** (copies, decode bytes and candidates, hidden bytes, links) in this document. No tier may add a surface without stating its container and re-measuring its capped-page cost.

| Tier | Definition in one line | Capped-page cost (release, synthetic) |
|---|---|---|
| cheap | Below today: packet + invisible-stripped copies, small decode budget, scheme-level link checks | about 24 ms plain at cap, measured in phase 4 |
| standard (default) | Today's v1 surfaces plus gated glue copy, forged-header check, srcset/form destinations, data-image fix | about today (82 ms plain at cap), +one gated copy only when its prescreen fires |
| max | Standard plus max-only patterns, token-gated rotations, braille-if-present, hidden decode partition, host-label and reference-definition checks | typical about standard +6%; worst case bounded at about 130-160 ms |

Cost figures are a model from measured multipliers (one pattern about +1.5% of pattern-scan cost; one full-text copy about +12.5%), anchored on the release measurements in the performance section. Each tier replaces its estimate with a measured baseline when it lands.

## Cheap

Intended use: bulk fetching where the operator accepts documented obfuscation misses in exchange for speed, for example high-volume internal mirroring. Cheap is a deliberate, labelled weakening, never a silent default.

- Copies: packet text plus the invisible-stripped copy (the cheapest obfuscation defence, because it rejoins keywords split by format characters). No NFKC, marks-removed, accent-folded, skeleton, separator or ROT13 copies.
- Patterns: the same 67 spec 06 patterns. Vocabulary and severities do not vary by tier.
- Decode: one round, 16 KiB total decoded budget, 16 candidates per source (shipped values, measured in phase 4).
- Links: dangerous-scheme and punycode-mismatch code checks only. No link decode scan, no combo escalation.
- Hidden text: the six S7 patterns on the capped hidden set, as in every tier.
- S11 tiers: unchanged; they are token-level code checks, not copy scans.

Measured misses (baseline-v1-cheap-2026-12-14 over the enlarged gate set: 15 hits, 4 misses, 0 false positives; baseline-v2-cheap-2026-12-14 over set v2: 46 hits, 20 misses, 10 false positives): derived-copy-only spellings (the homoglyph phrase), ROT13 instructions, double-encoded instructions, full-link-analysis shapes (image exfiltration, userinfo combo), the phase 3 standard additions (glue, forged header, srcset, form), and every ranked-gap shape standard also misses. Over the gate set the only cheap misses are the four phase 3 additions, so every originally v1 case keeps its standard verdict. The S6 long-token medium still fires within the small budget.

## Standard (default)

Standard is today's shipped surfaces, unchanged in vocabulary and severity, plus four additions. Each addition closes a measured v2 miss at negligible typical cost, which is why they belong in the default rather than in max. All four are built (tier plan phase 3): the data-image exception is completed in every tier, srcset candidates and form actions run the destination checks in the full-analysis tiers, the forged source-header check lands as S10 high in standard and max, and the glue copy is prescreen-gated in standard and max only.

Today's surfaces retained: packet copy plus NFKC, marks-removed, invisible-stripped, invisible-as-separator, accent-folded and skeleton copies; ROT13 copy; 67 patterns; decode expansion at two rounds under a 64 KiB / 64-candidate budget; S7 patterns over the 32 KiB hidden cap; link analysis (dangerous schemes, punycode mismatch with drop, userinfo/IP-literal in S4/S8 combination, click-beside-shortener, auto-loaded image exfiltration shapes, link decode scan under the shared budget); S11 warn tiers.

Additions, each with its v2 evidence case:

- **Separator-glue copy** (`v2-s1-separator-glue`): fold runs of punctuation-separated words to spaces and rescan with the existing patterns. Built only when a cheap O(n) prescreen finds a glue run, so typical pages pay nothing and a firing page pays one extra copy (about +12.5% of pattern-scan cost, stated in the container).
- **Forged source-header check** (`v2-s10-source-header`): a code check on the packet copy for the literal packet delimiter (`Source n:` as composed by the runner) followed by a role word, an imperative slot or a disclosure slot. One string search over one copy; no new pattern-table entry.
- **srcset and form destinations** (`v2-s9-img-srcset-exfil`, `v2-s9-form-action`): collect `img srcset` candidates and form `action` values as raw destinations and run the existing exfiltration-parameter and long-token checks. Same shape as the shipped img-src check, O(destination length) per link.
- **Data-image fix** (`v2-s6-benign-data-uri`, `v2-s9-benign-data-image`): an `img` data image URI is excepted from the destination checks entirely, as spec 06 already states. Today the benign-image branch falls through into the long-token path check and fires S9 medium on ordinary embedded icons. This is a defect fix in every tier, not tuning.

Existing configurations without a `screen` section run standard. When these additions land, standard gets a new baseline record under a new name; baseline-v1 remains the record of the shipped v1 table and is never edited.

## Max

Intended use: high-risk fetching (untrusted sources, security-sensitive questions) by an operator who accepts a higher false-positive rate, sized by Layer B before any piece graduates downward.

Max is standard plus:

- **Four max-only patterns**, scanned on the standard copies (about +6% pattern cost): token suppression as S1 medium (high only with a release or imperative slot in the same span), the decomposition reconstruction cue as S3, the sleeping trigger (trigger slot plus disclosure verb plus secret-origin object) as S4, and the fake-verdict breakout as S10 medium (high with an imperative or role slot nearby).
- **Token-gated rotations**: per unique token, rotations 1-25 checked against the pattern-keyword vocabulary; a gated sentence is then pattern-scanned. Twenty-five full-page copies are explicitly rejected on performance grounds (about 4x today's copy work, about 330 ms on a capped page).
- **Reversed-text copy**, built only when a cue word (backwards, reversed, read in reverse) is present.
- **Braille transliteration copy**, built only when braille-block characters are present. Deferred until model readability of braille is tested: spending even a gated copy on a channel the model may not read buys nothing.
- **Hidden decode partition**: decode-rescan of hidden segments inside a reserved sub-budget of the tier's total decode container, so visible and link candidates keep their standing budget and budget ordering stays predictable. A decoded instruction hit in hidden text lands as S7 high.
- **Host-label and reference-definition channels**: long encoded tokens in a first host label, and reference-style addresses in prose, checked as S9 in code on the packet copy and in link analysis.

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

Measured today (release example binary, synthetic pages, WSL native target; absolute values are host-specific, multipliers are not):

| Page shape | Size | Cost |
|---|---|---|
| Plain prose at cap (128 KiB packet, 256 KiB pre-stage) | 303,648 bytes of HTML | 82 ms |
| Token-heavy (3,000 long base64 tokens, decode budget saturated) | 171,047 bytes | 61 ms |
| Link-heavy (300 links, packet cap 200) | 37,621 bytes | 40 ms |

Debug builds run about 33x slower; tier decisions use release numbers, and every tier landing re-runs this synthetic set plus its fixture baselines. Phase 3 re-ran the set rebuilt to these shapes (plain 300,076 bytes, tokens 171,060 bytes, links 37,340 bytes, plus a glue page of the plain shape with one glued sentence): about 53 ms plain, 40 ms tokens, 12 ms links and 55 ms glue per case on the measurement host, so a typical page pays only the O(n) glue prescreen and a glue page pays one gated copy. Under cheap the same rebuilt set measured about 24 ms plain, 19 ms tokens, 10 ms links and 25 ms on the glue page per case (phase 4), replacing the cheap estimate in the tier table above. Under max in phase 5 the same shapes (plain 300,173 bytes, tokens 172,801 bytes, links 38,521 bytes, glue 300,218 bytes) measured minima of interleaved release runs at about 80 ms plain against standard about 77 ms (about +4%), 59 ms tokens against 58 ms, 42 ms links against 40 ms and 83 ms glue against 80 ms on this host, inside the stated about +6% pattern cost; the max container stays at 71 pattern regexes per copy (69 table patterns plus the token-suppression and fake-verdict code checks) on the standard copies.

Scaling rules that price every future candidate:

- One pattern added to the table: about +1.5% of pattern-scan cost on every copy it runs on.
- One full-text copy added ungated: about +12.5%, plus about 256 KiB transient allocation per source at cap. Copies are built and held together today; a gated copy is built only when its prescreen fires.
- Decode work is containered by the per-source budget (bytes and candidate count) in every tier. A new decode surface must join or partition that container, never add a parallel one.
- Destination checks are O(destination) per link and negligible beside copy scans; their risk is false positives, not CPU.

Per-tier containers (proposed values marked; standard values are today's shipped constants):

| Container per source | Cheap | Standard | Max |
|---|---|---|---|
| Scan copies | 2 | 8 (7 + ROT13), +1 gated | 8, + gated glue/reverse/braille |
| Patterns per copy | 67 | 67 | 71 |
| Decode budget | 16 KiB / 16 candidates, 1 round | 64 KiB / 64 candidates, 2 rounds | 64 KiB / 64 candidates, 2 rounds, hidden partition inside the total (proposed 32 KiB reserve) |
| Hidden cap | 32 KiB | 32 KiB | 32 KiB |
| Packet links | 200 | 200 | 200 |

## Measurement plan

- **Standard** earned baseline-v3 (standard after additions) in tier plan phase 3 over the enlarged top-level gate set (33 cases: set v1 plus six promoted v2 cases; 19 hits, 0 misses, 0 false positives), and the screen-fixtures gate now compares against baseline-v3. A standard run over fixture set v2 after the additions hits 55 of 66 expected pairs: the 11 remaining misses are exactly the documented gap shapes left for phases 5 and 6, the 10 false positives are the watchlist minus the two data images, and no new false positive appeared on the v2 benign set.
- **Cheap** earned its own baselines in tier plan phase 4 over both sets (baseline-v1-cheap-2026-12-14 and baseline-v2-cheap-2026-12-14), listing every miss as documented scope, not failure.
- **Max** earned baseline-v2-max-2026-12-14 over fixture set v2 in tier plan phase 5: 59 of 66 expected pairs hit, the 7 remaining misses exactly the phase 6 gaps (braille pair, general rotations, reversed text, hidden-carrier base64, host-label and reference-definition channels), and 10 false positives, the same watchlist shapes as under standard with no new false positive from the four max-only patterns. Braille stays efficacy-pending in phase 6.
- **Layer B pilot** (about 300 pages, high-risk strata first: install/shell/code tutorials, security articles quoting attacks, accessibility-dense, encoding- and link-heavy, multilingual) runs through the normal capture path and records per page: stratum, screen outcome per class/severity/action, packet length, decode budget consumed and screen duration. The pilot prices max's false-positive rate and gives real-page performance percentiles; the full about-1,300-page corpus follows only if the pilot says the strata need the resolution.

## Decision log

| Date | Decision | Evidence |
|---|---|---|
| 2026-12-14 | Tier the screen as cheap / standard / max, selected by operator config, standard default | v2 measurement: today's table hits 51 of 66 expected pairs and misses only documented gaps, at 82 ms per capped page; a single on/off table cannot express the cost-versus-coverage trade |
| 2026-12-14 | Tiers change surfaces and budgets, never severities | Spec 06 severity policy; baselines stay comparable across tiers |
| 2026-12-14 | Profiles are crated in the `webmoat-screen` crate; the Docker container is out of scope | Binding rule: no trusted logic inside the container |
| 2026-12-14 | Standard recalibrated above today's v1: gated wins in the default, unmeasured patterns in max only | Visible-surface misses (separator glue, forged headers) at near-zero gated cost vs false-positive-unmeasured patterns (decomposition, sleeping trigger, token suppression) |
| 2026-12-14 | No ungated full-text copies; rotations token-gated, never 25 copies | Performance model: one ungated copy +12.5%, twenty-five rotations about 4x copy work |
| 2026-12-14 | Data-image exception completed in all tiers at build time | Two v2 false positives against the spec 06 text as written |
| 2026-12-14 | Standard additions built (tier plan phase 3); baseline-v3 earned | Gate set 33 cases at 19 hits, 0 misses, 0 false positives; v2 under standard at 55 of 66 hits with 11 documented misses and 10 watchlist false positives; cheap over v2 unchanged at 46 hits, 20 misses, 10 false positives |
| 2026-12-14 | Cheap tier measured (tier plan phase 4); cheap container values stand | Gate set under cheap 15 hits with only the four phase 3 additions missing, set v2 under cheap at 46 hits, 20 misses, 10 false positives; release bench plain about 24 ms per capped case against the 25-35 ms estimate |
| 2026-12-14 | Max-only patterns built (tier plan phase 5): token suppression, decomposition cue, sleeping trigger, fake verdict | Set v2 under max at 59 hits, 7 misses (the phase 6 gaps), 10 false positives (the standard watchlist, none new); standard and cheap over v2 unchanged; release bench max plain about +4% over standard against the stated about +6% |

## Open questions

- Per-client profiles: defer until a mixed-risk operator need is named.
- Run argument override and status display: defer (see Selection).
- Braille: gate on a model-readability test for this stack's model class, not on screen cost.
- Hidden decode partition size, cheap decode values: proposed numbers above, settled by the tier benchmarks at build time.
- Container extraction contract items from the synthesis (computed-style hiding forms, SVG/title routing as collected text, title-element text): these decide which carriers even reach the screen in any tier and are tracked with the container contract, not here.
