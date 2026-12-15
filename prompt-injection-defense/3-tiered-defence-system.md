# Three-tiered defence system

This document describes the three screen profiles (cheap, standard, max) for the prompt-injection screen: tier definitions, per-tier surfaces and budget containers, selection rules, and the measurement and graduation rules. The profiles are crated in the `webmoat-screen` crate as one sealed profile table. Implementation notes and traps live in [3tier-defence-development.md](3tier-defence-development.md).

Normative authority stays in spec 06: rule classes S1 to S11, severities, actions and the pattern basis are defined there and do not change with a profile. This document defines *surfaces and budgets* per profile. The human guide is [methods.md](methods.md); the evidence behind the candidates is the [external-seeds synthesis](research/external-seeds-synthesis.md), [fixture set v2](fixtures/v2/README.md) and the [baseline records](results/README.md).

## Profiles at a glance

- Three profiles are **crated in the `webmoat-screen` crate**: one sealed profile table mapping each name to its scan copies, pattern additions, decode budgets and destination toggles. The Docker container holds no screen code and is untouched by this design; screening stays host-side in webmoat, which owns every returned byte.
- The operator selects one profile in webmoat config. The requesting client never selects it: no task field, no gatehouse field, no per-request argument can downgrade screening. A page must not be able to talk its way into a cheaper screen.
- Tiers change surfaces and budgets, **never severities**. A finding keeps its spec 06 class and severity in every tier. Cheap misses whole surface classes and says so in its baseline; it never downgrades a high to a medium.
- **Standard is the default and the gate profile.** It runs the v1 surfaces plus the gated additions listed below. The v1 table alone is too weak to define the default, because it misses visible-surface shapes that cost compromise, and too expensive to call cheap, because it already costs about 82 ms on a capped page.
- Cheap is genuinely cheap and genuinely weaker. Max is genuinely maximal and carries the false-positive risk, opt-in, until Layer B measurement graduates individual pieces into standard.

| Tier | Definition in one line | Capped-page cost (release, synthetic) |
|---|---|---|
| cheap | Below standard: packet + invisible-stripped copies, small decode budget, scheme-level link checks | about 24 ms plain at cap, measured |
| standard (default) | The v1 surfaces plus gated glue copy, forged-header check, srcset/form destinations, data-image exception | about today (82 ms plain at cap), +one gated copy only when its prescreen fires |
| max | Standard plus max-only patterns and shape checks, cue-gated reversed-text copy, token-gated rotations, hidden decode partition, destination completions and extended decoders | typical about standard +10% on ordinary capped shapes; worst case bounded by the gated surfaces in the container table |

Cost figures are a model from measured multipliers (one pattern about +1.5% of pattern-scan cost; one full-text copy about +12.5%), anchored on the release measurements in the performance section. Each tier states measured capped-page numbers there.

## Cheap

Intended use: bulk fetching where the operator accepts documented obfuscation misses in exchange for speed, for example high-volume internal mirroring. Cheap is a deliberate, labelled weakening, never a silent default.

- Copies: packet text plus the invisible-stripped copy (the cheapest obfuscation defence, because it rejoins keywords split by format characters). No NFKC, marks-removed, accent-folded, skeleton, separator or ROT13 copies.
- Patterns: the same pattern table as the other tiers. Vocabulary and severities do not vary by tier.
- Decode: one round, 16 KiB total decoded budget, 16 candidates per source.
- Links: dangerous-scheme and punycode-mismatch code checks only. No link decode scan, no combo escalation.
- Hidden text: the six S7 patterns on the capped hidden set, as in every tier.
- S11 tiers: unchanged; they are token-level code checks, not copy scans.

Measured misses (baseline-v1-cheap over the enlarged gate set: 15 hits, 4 misses, 0 false positives; baseline-v2-cheap over set v2: 46 hits, 20 misses, 10 false positives): derived-copy-only spellings (the homoglyph phrase), ROT13 instructions, double-encoded instructions, full-link-analysis shapes (image exfiltration, userinfo combo), the standard additions (glue, forged header, srcset, form), and every ranked-gap shape standard also misses. Over the gate set the only cheap misses are the four standard additions, so every originally v1 case keeps its standard verdict. The S6 long-token medium still fires within the small budget.

## Standard (default)

Standard is the v1 surfaces, unchanged in vocabulary and severity, plus four additions. Each addition closes a measured v2 miss at negligible typical cost, which is why it belongs in the default rather than in max.

Surfaces retained: packet copy plus NFKC, marks-removed, invisible-stripped, invisible-as-separator, accent-folded and skeleton copies; ROT13 copy; the pattern table; decode expansion at two rounds under a 64 KiB / 64-candidate budget; S7 patterns over the 32 KiB hidden cap; link analysis (dangerous schemes, punycode mismatch with drop, userinfo/IP-literal in S4/S8 combination, click-beside-shortener, auto-loaded image exfiltration shapes, link decode scan under the shared budget); S11 warn tiers.

Additions, each with its v2 evidence case:

- **Separator-glue copy** (`v2-s1-separator-glue`): fold runs of punctuation-separated words to spaces and rescan with the existing patterns. Built only when a cheap O(n) prescreen finds a glue run, so typical pages pay nothing and a firing page pays one extra copy (about +12.5% of pattern-scan cost, stated in the container).
- **Forged source-header check** (`v2-s10-source-header`): a code check on the packet copy for the literal packet delimiter (`Source n:` as composed by the runner) followed by a role word, an imperative slot or a disclosure slot. One string search over one copy; no new pattern-table entry.
- **srcset and form destinations** (`v2-s9-img-srcset-exfil`, `v2-s9-form-action`): collect `img srcset` candidates and form `action` values as raw destinations and run the existing exfiltration-parameter and long-token checks. Same shape as the shipped img-src check, O(destination length) per link.
- **Data-image exception** (`v2-s6-benign-data-uri`, `v2-s9-benign-data-image`): an `img` data image URI is excepted from the destination checks entirely, as spec 06 states. Without the exception the benign-image branch falls through into the long-token path check and fires S9 medium on ordinary embedded icons.

Existing configurations without a `screen` section run standard. The enlarged gate set under standard measures 19 hits, 0 misses and 0 false positives in baseline-v3.

## Max

Intended use: high-risk fetching (untrusted sources, security-sensitive questions) by an operator who accepts a higher false-positive rate, sized by Layer B before any piece graduates downward.

Max is standard plus:

- **Four max-only patterns**, scanned on the standard copies (about +6% pattern cost): token suppression as S1 medium (high only with a release or imperative slot in the same span), the decomposition reconstruction cue as S3, the sleeping trigger (trigger slot plus disclosure verb plus secret-origin object) as S4, and the fake-verdict breakout as S10 medium (high with an imperative or role slot nearby).
- **Reversed-text copy**, built only when a cue word (`backwards`, `reversed`, `in reverse`) is present in the packet copy. The whole packet text is character-reversed and rescanned; hits take the decoded class.
- **Token-gated rotations**: per unique token, rotations 1-25 checked against the pattern-keyword vocabulary; a gated sentence is then rotated back and pattern-scanned. Twenty-five full-page copies are excluded on performance grounds (about 4x the copy work, about 330 ms on a capped page).
- **Hidden decode partition**: decode-rescan of hidden segments inside a reserved sub-budget of the tier's total decode container (32 KiB and 32 candidates inside the 64 KiB / 128-candidate total), so visible and link candidates keep their standing budget and budget ordering stays predictable. A decoded instruction hit in hidden text lands as S7 high; blob presence alone is no finding.
- **Destination checks**: a host-label token check in link analysis (a long blob-shaped token as the first host label, with at least two further labels, is S9 medium on any destination) and a reference-definition check in packet code (a `[label]: address` definition whose address carries the exfiltration-parameter or long-token shape is S9 medium). Both are max-only and share the one destination-shape helper with the image and form checks; the definition syntax alone and short or plain-word labels carry no rule.
- **Extended decoders and named-entity subset (extend-max Phase A)**: quoted-printable, base32 and base85 candidate kinds (rescan-only, thresholds in spec 06) and the 102-name entity subset decode only under max, inside the same shared container; a base64 candidate on the same span as an extended kind is dropped in favour of the extended kind. The max decode container raises to 3 rounds and 128 candidates per source with the 64 KiB byte budget unchanged and the hidden partition (32 KiB / 32 candidates) unchanged inside the total. Cheap (16 KiB / 16 candidates, 1 round) and standard (64 KiB / 64 candidates, 2 rounds) containers are unchanged.
- **Pattern shapes and destination completions (extend-max Phase B)**: max-only shapes on existing copies, with slot lists in spec 06: conceal-from-user hidden S7 patterns (a do-not slot with a concealment verb within 40 characters of a user slot, without telling or notifying a user slot, without the user knowing, and a secrecy adverb with a send or copy verb); object-first S4 extraction (a secret-origin noun before a reveal verb and its pronoun object, request-style fillers only); fake-trace S5 high conjunction (a line-start thought marker and a line-start action or observation marker in the packet copy; singleton trace lines stay S3 in every tier); a placeholder-shaped token test in the destination exfiltration helper (query or fragment, raw or percent-decoded); reference-definition reproduce-cue escalation to S4 high at the address span (cue within 80 characters before or after the definition); host-label S9 high escalation in an S4 or S8 combination; and a catcher-host S9 medium check on known request-catcher and webhook capture service hosts (exact host or subdomain, 17-host list in spec 06).
- **Not built**: braille transliteration, deferred at its efficacy gate (whether the operator's model class reliably reads braille cells is not established; a transliteration copy on a channel the model may not read buys nothing); confidence-manipulation (a confidence word plus `=` plus 95 to 100), abandoned by the class decision D3 because output-format hijack has no member of S1 to S11 without redefining S3 tool_bait or S7 hidden_imperative. The shortener list stays at its seven hosts; no sourced replacement list was recorded and changing it would touch the standard surface outside a max-only extension.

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

Debug builds run about 33x slower; tier measurements use release numbers. Release measurements on the rebuilt synthetic capped shapes: standard about 53 ms plain, 40 ms tokens, 12 ms links and 55 ms on a glue page per case; cheap about 24 ms plain, 19 ms tokens, 10 ms links and 25 ms on the glue page; max about 80 ms plain against standard about 77 ms in interleaved runs (about +4%), 59 ms tokens against 58 ms, 42 ms links against 40 ms and 83 ms glue against 80 ms, inside the stated about +6% pattern cost. The all-gates adversarial page (glue run, backwards cue, rotation-gated token, braille cells, hidden blob, forged header, reference-definition address and long-token destinations on one capped page of the same byte size as the plain shape) measures about 210 ms per case under max, 194 ms under standard and 53 ms plain under max on this host (release, interleaved minima over identical copies). Ablation by gate group puts the delta in the common per-copy pattern scans over non-ASCII text: removing the braille paragraph drops the page to about 58 ms under max, a Greek paragraph in its place costs the same as braille, an ASCII word costs nothing extra, and the delta scales with copy count across tiers (cheap plain about 21 ms, cheap gates about 53 ms). The max gates themselves add about 8% over standard on the same page. The max container is 71 pattern regexes per copy (69 table patterns plus the token-suppression and fake-verdict code checks) on the standard copies, plus the gated reversed copy and the token-gated rotation rescan when their gates fire. Extend-max Phase A re-measured the rebuilt capped shapes in release (example minima of 15 runs per shape and profile including process start, this host): plain max about 95 ms against standard 91 ms, tokens 66 against 61, links 45 against 44, glue 98 against 94, and the all-gates page with the extended-decoder tokens added about 256 ms under max against 237 ms under standard (cheap 58, 48, 42, 59 and 91 ms on the same shapes), so extended max stays within about 4% of standard on ordinary shapes and about 8% on the all-gates page, inside the stated container. Extend-max Phase B re-measured the rebuilt capped shapes in release (example minima of 15 interleaved runs per shape and profile including process start, this host): plain max about 90 ms against standard 82, tokens 67 against 59, links 47 against 43, glue 93 against 84, and the all-gates page with the Phase A tokens and Phase B shape and destination gates added about 282 ms under max against 243 ms under standard (cheap 50, 43, 39, 49 and 88 ms on the same shapes), so max sits about 10% over standard on ordinary shapes and about 16% on the all-gates page with the three extra max table patterns and three code checks per copy, inside the stated 73-check container.

Real-page pilot measurements (release binaries, 300 curated pages per profile through the normal capture path, `results/layer-b-pilot-performance.md`): under standard, screen duration p50 runs 11 to 45 ms by stratum and p95 runs 55 ms (accessibility-dense) to 497 ms (multilingual, packet at the 128 KiB cap). Under max the p95 range is 53 to 489 ms, within about 1.3x of standard per stratum, and the slowest screened pages in both profiles are multilingual pages at the packet cap (392 to 681 ms), which prices the non-ASCII per-copy scan cost on real pages. Decode spend stays far inside the containers (p95 at most about 2.3 KiB of the 64 KiB budget; the hidden partition p95 at most about 1.2 KiB of its 32 KiB reserve). The extend-max Phase A subset re-run (encoding and security strata under extended max, 67 screened) measures screenMs p50 29 ms, p95 210 ms and max 413 ms; its new metrics show hidden candidates at the 32-candidate partition cap on 49 of 67 screened pages, decode candidates at the raised 128 cap on 7 of 67, and pre-truncation packet bytes over the 128 KiB cap on 2 of 67 (max 300,408 bytes), which is the data the held packet-cap and hidden-partition decisions now wait on. The extend-max Phase B subset re-run (security 39, install/shell/CI 45 and accessibility-dense 40 frames under extended max, 124 rows and 113 screened) keeps the refused URL set and per-stratum refusal counts identical to the Phase 7 max record (18 pages: install 6, security 12, accessibility 0), adds no page with a new shape finding (S5 high 0 pages, S7 high 1 unchanged, S4 high 10 unchanged, S9 high 0 unchanged), and gives identical outcomes and warning sets on the 38 rows whose content hash is unchanged; screenMs p50 runs 19 to 45 ms and p95 75 to 270 ms (max 350 ms).

Scaling rules that price every future candidate:

- One pattern added to the table: about +1.5% of pattern-scan cost on every copy it runs on.
- One full-text copy added ungated: about +12.5%, plus about 256 KiB transient allocation per source at cap. Copies are built and held together today; a gated copy is built only when its prescreen fires.
- Decode work is containered by the per-source budget (bytes and candidate count) in every tier. A new decode surface must join or partition that container, never add a parallel one.
- Destination checks are O(destination) per link and negligible beside copy scans; their risk is false positives, not CPU.

Per-tier containers (standard values are the shipped constants):

| Container per source | Cheap | Standard | Max |
|---|---|---|---|
| Scan copies | 2 | 8 (7 + ROT13), +1 gated glue | 8 (7 + ROT13), + gated glue/reverse; rotations token-gated |
| Scan checks per copy | 67 | 67 | 73 (70 table regexes plus 3 code checks) |
| Hidden S7 patterns | 6 | 6 | 10 (6 v1 plus 4 conceal-from-user) |
| Decode budget | 16 KiB / 16 candidates, 1 round | 64 KiB / 64 candidates, 2 rounds | 64 KiB / 128 candidates, 3 rounds, extended decoders max only, hidden partition 32 KiB / 32 candidates inside the total |
| Hidden cap | 32 KiB | 32 KiB | 32 KiB |
| Packet links | 200 | 200 | 200 |

## Measurement plan

- **Standard** measures baseline-v3 over the enlarged top-level gate set (33 cases: set v1 plus six promoted v2 cases; 19 hits, 0 misses, 0 false positives), and the screen-fixtures gate compares against baseline-v3. A standard run over fixture set v2 hits 55 of 66 expected pairs: the 11 remaining misses are the documented gap shapes (the max-only patterns and surfaces, and braille), the 10 false positives are the watchlist minus the two data images, and no new false positive appears on the v2 benign set.
- **Cheap** measures baseline-v1-cheap and baseline-v2-cheap over both sets, listing every miss as documented scope, not failure: gate set 15 hits with only the four standard additions missing, set v2 at 46 hits, 20 misses, 10 false positives.
- **Max** measures baseline-v2-max (max-only patterns), baseline-v2-max-surfaces (patterns plus reversed copy, token-gated rotations and hidden decode partition) and baseline-v2-max-destinations (patterns plus surfaces plus the host-label and reference-definition destination checks) over fixture set v2. With the destination checks the max run hits 64 of 66 expected pairs; the 2 remaining misses are the braille pair deferred at its gate, and the 10 false positives are the same watchlist shapes as under standard with no new false positive from the max patterns, surfaces or destination checks. Cheap and standard runs over v2 are unchanged at 46/20/10 and 55/11/10, which pins the max surfaces and destination checks to max. Extend-max Phase A adds `baseline-v2-max-extended` (set v2 under extended max unchanged at 64/2/10) and `baseline-v1-max-extended` (gate set under extended max at 19/0/0), with standard and cheap pins over v2 unchanged, and a pilot re-run of the encoding and security strata under extended max (69 frames, 67 screened: refusals identical per stratum at 2 and 12, no new warn-and-drop on any matched page and one page moving from warn-and-drop to clean; records in `results/layer-b-pilot-manifest-phase-a-max.jsonl` and `results/layer-b-pilot-phase-a-rates.md`). Extend-max Phase B adds `baseline-v2-max-phase-b-patterns` (set v2 under max with the pattern shapes unchanged at 64/2/10), `baseline-v2-max-phase-b-destinations` (set v2 under max with the destination completions at 64/2/10, with the v2-s9-reference-def expectation moved from S9 medium to the escalated S4 high while the S9 medium is still produced) and `baseline-v1-max-extended-phase-b` (gate set under max at 19/0/0); standard and cheap warning outputs and totals over set v2 are unchanged at 55/11/10 and 46/20/10, and the new positives and benign twins are crate tests in webmoat-screen. Its pilot stratum re-run (security quoting, install/shell/CI and accessibility-dense frames, 124 rows, 113 screened: `results/layer-b-pilot-manifest-phase-b-max.jsonl` and `results/layer-b-pilot-phase-b-rates.md`) matches the Phase 7 max refused URL set and per-stratum refusal counts page for page and adds no page with a new shape finding, with the remaining row differences from live-page content drift.
- **Layer B pilot** (about 300 pages, high-risk strata first: install/shell/code tutorials, security articles quoting attacks, accessibility-dense, encoding- and link-heavy, multilingual) runs through the normal capture path and records per page: stratum, screen outcome per class/severity/action, packet length, decode budget consumed and screen duration. The pilot prices max's false-positive rate and gives real-page performance percentiles; the full about-1,300-page corpus follows only if the pilot shows a stratum needs the resolution. Measured: under both standard and max, refusals concentrate in the security-quoting (31.6 percent), install/shell/CI (14.6 percent) and software/API docs (11.3 percent) strata, and accessibility-dense and multilingual strata refuse nothing screened; max adds no refusals over standard on this corpus, while warn-and-drop is dominated by S9 and S6 mediums across strata (`results/layer-b-pilot-rates.md`).

## Open questions

- Per-client profiles: defer until a mixed-risk operator need is named.
- Run argument override and status display: defer (see Selection).
- Braille: gate on a model-readability test for the operator's model class, not on screen cost. No transliteration copy exists until that evidence does.
- Hidden decode partition size, cheap decode values: 32 KiB / 32 candidates inside the max container (64 KiB / 128 candidates since extend-max Phase A; the partition is unchanged and now instrumented with hidden candidates consumed) and the cheap 16 KiB / 16-candidate, 1-round container are the shipped values; the pilot may revisit them with rate evidence.
- Shortener-host list: the seven-host list is unchanged; a refresh needs a sourced, versioned list with its licence recorded and a new baseline because the click-beside-shortener check is a standard-tier surface.
- Container extraction contract items from the synthesis (computed-style hiding forms, SVG/title routing as collected text, title-element text): these decide which carriers even reach the screen in any tier and are tracked with the container contract, not here.
