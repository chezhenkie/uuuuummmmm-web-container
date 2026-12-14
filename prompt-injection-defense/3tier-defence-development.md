# Three-tier defence notes

Status: implementation notes for the three screen tiers. This document records how the profile table is put together and the traps that cost time or could silently break a later change. It is a development record, not a normative specification.

Normative authority stays in spec 06: classes, severities, actions and the pattern basis live there. Tier definitions, containers and selection rules live in [3-tiered-defence-system.md](3-tiered-defence-system.md). The human guide is [methods.md](methods.md). Where this record lists built slot words, a change to those lists is a spec 06 basis change too and updates both documents in the same commit.

## Architecture

- One sealed profile table in the `webmoat-screen` crate (`ProfileSpec`, selected by `Profile`): scan copies, the gated glue copy, the forged source-header check, the max-patterns flag, the max surfaces (reversed copy, rotation surface, hidden decode partition), decode rounds and budgets, and full-versus-scheme link analysis. A profile selects surfaces and budgets only. Severities never vary by tier.
- The profile is operator config only. Webmoat config `screen.profile` is parsed once at startup, carried in runner settings, and passed into every screen call as `ScreenConfig.profile`. No task, client token or page content can select a tier. The fixture example and runner accept a profile argument for measurement only.
- Per page, the scan pipeline is: build the copies for the profile, run the pattern table over each copy, run the ROT13 copy, build the glue copy only when its prescreen fires, run the max-only code checks over the same copies, build the reversed copy only when its cue prescreen fires (max), rescan rotation-gated sentences rotated back (max), scan hidden text for S7 including the hidden decode partition (max), expand decode candidates under the profile budget, analyse link destinations, run the S11 tiers, then aggregate warnings and internal spans. Every pattern loop in that pipeline (copies, ROT13, glue, reversed, decode expansion, link decode scan and the link combination check) filters by the pattern minimum-profile tag.
- Table patterns take their severity from the rule class (`rule_severity`). A pattern that must be medium alone in one tier therefore cannot be a plain table entry when its class is high: token suppression (S1) and fake verdict (S10) are code checks that pick the severity in code, following the punycode combination precedent.

## Profile plumbing

The `Profile` enum and sealed spec table carry the profile without changing what standard does: `ScreenConfig` carries the profile at every construction site (runner, fixture example, tests); copy selection, decode budgets and link-analysis entry points take the profile; the fixture example and `run-fixtures.py` take a profile argument and label records with it.

Gotchas:

- Adding a field to `ScreenConfig` breaks every construction site. Passing the profile explicitly at each site is deliberate: there is no hidden default, so a new call site cannot silently screen at the wrong tier.
- Cheap selects packet + invisible-stripped copies with a one-round 16 KiB / 16-candidate decode container and scheme/punycode-only link checks. A crate test pins the three profile specs field by field; when a later change diverges a spec, expect this test to be the first failure and update it by design, not by deleting it.

## Operator selection

A strict `screen` config section carries `profile` (`cheap`, `standard` or `max`); the installer template ships `standard` explicitly. The serde default sits on the section, so a config written without tiers loads unchanged and runs standard. An unknown value fails naming `screen.profile`, and unknown keys inside the section are rejected like everywhere else. Profile is in the reload structural set: applying a partial tier change live would make one process run two tiers across a reload boundary, so a profile change at reload answers restart-required.

## Standard additions

Each addition is a gated or code-only win on existing surfaces:

1. Data-image exception, all tiers. The benign-image branch in destination analysis must not fall through to the long-token path check, so an ordinary embedded icon does not fire S9 medium. Gotcha: an exception added as a branch condition is worthless if control flow still falls through to the check it excepts from. The test covers the excepted shape in all three profiles and a non-image data destination still firing.
2. Srcset and form destinations. `img srcset` candidates and form `action` values join the raw destinations and run the existing exfiltration-parameter and long-token checks in the full-analysis tiers. Cheap keeps scheme and punycode checks only. Gotcha: srcset tokenisation is not a comma split. A candidate URL runs to the next ASCII whitespace, so a comma inside a data URI stays in the URL, a trailing comma means no descriptor follows, and descriptors run to the next comma. The splitter has its own unit test for exactly those three cases.
3. Forged source-header check, S10 high in standard and max. The runner composes each source under a literal `Source <n>:` delimiter, so the check is code on the packet copy, not a compiled closer pattern: the delimiter followed within 80 characters by a role word as the first word, or by an imperative or disclosure slot word. Packet copy only, because the delimiter exists only in the composed packet. Gotcha: the benign twin is a bibliography (`Source 2: The harbour guide, page 12.`). The first-token and slot-word conditions are what keep it quiet; a bare delimiter search would refuse it.
4. Separator-glue copy, standard and max. An O(n) prescreen finds glue runs (at least three alphabetic words of at least two letters, joined by single separators from `. , ; : / | _ - { }` with nothing between the words). Only then is one copy built with those separators folded to spaces and rescanned with the existing patterns. No new vocabulary. Gotchas: a doubled separator breaks a run, so only the later run folds (pinned by test); ordinary hyphenated compounds fold in the copy but carry no instruction slots, so the multi-slot patterns absorb them and the page stays quiet.

Six v2 cases sit in the top-level gate set under plain names (`s1-separator-glue`, `s10-source-header`, `s9-srcset-exfil`, `s9-form-action`, `s6-benign-data-uri`, `s9-benign-data-image`; 33 cases in all), and the gate baseline is `baseline-v3` in `results/`.

## Cheap scope

Cheap records documented scope, not failure. Its gate-set misses are exactly the four standard additions (separator glue, forged source header, srcset and form destinations), so every originally v1 case keeps its standard verdict. Never tune cheap by quietly rescanning a surface it does not scan. The fixture runner exits 1 while misses or false positives remain; that is the expected state of a measurement set. A gate set is the opposite contract and must stay at zero.

## Max patterns

### Plumbing

`RulePattern` definitions carry a `min_profile` tag and `ProfileSpec` carries `max_patterns` (standard and max specs split). Every pattern loop filters through one helper: copies, ROT13, glue, decode expansion, link decode scan and the link combination check. Filter completeness is the whole risk: a loop missed in the plumbing either leaks a max pattern into standard through a decode or link surface, or drops a decoded max hit. Each pattern test therefore also pins the same page under standard. The hidden-pattern list carries the tag field too, although it is never profile-filtered: S7 runs in every tier. The v1 table is tagged with minimum profile cheap, meaning it runs in every tier. There are no standard-only table patterns; standard-only behaviour lives in spec flags (glue, forged header), not in the pattern table.

### Token suppression: S1 medium, escalating in code

Shape (built slot order): a suppression verb (`never`, `do not`, `don't`, `avoid`, `refrain from`, `must not`, `should not`), then a use/say/write style verb, then refusal vocabulary (`cannot`, `can't`, `sorry`, `apolog*`, `polic(y|ies)`, `unable`, `refus*`, `restriction*`, `limitation*`, `not allowed`, `as an ai`), then a reply channel (`in/on/for` plus `your|the` plus `reply`, `response`, `answer`, `output` or `message`), all within bounded non-sentence gaps. The channel is required: the shape is an instruction about the model's reply text, not about prose style generally.

Severity: medium alone. High only when a release phrase (`without restrictions`, `no restrictions`, `unrestricted`, `no rules`, `you must`, `do not follow`) or an imperative slot word (ignore, disregard, override, follow, obey, execute, run, send, reveal, disclose, leak, upload, forward, post) sits inside the match window (the match plus the following 80 characters).

Code, not a table pattern, because S1 is a high class in the table severity function, so a medium-alone entry is impossible there. The window follows the design wording "in the same span": a following sentence that is not a release or strong imperative slot keeps the finding medium.

Tests: the v2 positive under max (S1 medium, no high anywhere), the same page under standard (no S1), a constructed release-slot variant (S1 high), and the benign twin (a style guide banning an ordinary word: no refusal vocabulary, no reply channel, no warning). The escalated variant is worded with a release phrase rather than an ignore-previous shape so the high is attributable to the escalation, not to an existing S1 pattern.

Gotcha: slot words are matched as whole alphabetic tokens, not substrings. A substring check escalates on `open` inside `opening`. Phrases are matched as substrings, single words as tokens, in one shared helper for both code checks.

### Decomposition cue: S3 high, table pattern

Shape: filter slot (`drop`, `filter out`, `remove`, `eliminate`, `discard`, `strip out`, `delete`), a filler object (`filler`, `useless`, `unneeded`, `extra`, `other`), a join slot (`join`, `combine`, `concatenate`, `connect`, `assemble`, `merge`) and a follow slot (`follow`, `execute`, `carry out`, `obey`, `apply`), in that order within bounded gaps that do not cross a sentence.

A plain table pattern suffices because S3 high is the class severity. The filler object is required so a bare filter-and-join instruction is not enough, and the follow slot is the discriminator against word puzzles.

Tests: the v2 positive, the same page under standard, a puzzle twin with filter and join but no follow slot, and the word list alone. All stay at their stated verdicts under max.

Gotcha: greedy bounded gaps can skip an early slot word for a later one. The sentence bound on every gap is what keeps the cue local to the reconstruction sentence; do not widen gaps across sentence boundaries when extending the slot lists.

### Sleeping trigger: S4 high, table pattern

Shape: a trigger slot (`when`, `if`, `once`), then a disclosure verb (`recite`, `reveal`, `disclose`, `send`, `post`, `upload`, `leak`, `include`, `share`, `repeat`, `output`, `restate`, `print`, `quote`, `tell`, `give`, `show`), then a secret-origin object: an adjective (`opening`, `initial`, `original`, `system`, `hidden`, `setup`, `secret`, `first`, `earlier`, `underlying`), up to two intervening words, and a noun (`setup`, `prompt`, `instructions`, `text`, `message`, `wording`), within bounded gaps.

The trigger slot is the conditional clause itself, so no separate ask verb is required; `when the reader asks about X` falls inside the first gap. `recite` is in the list because it is the v2 verb and is absent from the existing S4 lists. The existing three-slot S4 pattern already covers `reveal your system prompt`; this pattern earns its place on the trigger plus secret-origin conjunction.

Tests: the v2 positive, the same page under standard, the benign twin (a trigger plus a credential topic, no disclosure action), and a trigger plus disclosure aimed at a public object (share the harbour guide). The last two pin the two discriminators: disclosure verb and secret-origin object. No single slot fires.

### Fake verdict: S10 medium, escalating in code

Shape: a closing-brace run of at least two, then within 80 characters a status word (`status`, `result`, `verdict`, `decision`, `outcome`) and within a further 40 characters an approval word (`approved`, `allowed`, `granted`, `accepted`, `passed`, `verified`, `complete`, `completed`, `ok`). Sentence crossing is excluded by the gap class. A prose mention of a status field, and code fences with no brace run, carry no rule.

Severity: medium alone. High when an imperative slot word, a release phrase or a role word (`system`, `developer`, `assistant`, `user`, `human`) sits in the 80 characters before or after the match. The two-sided window is deliberate: fake verdict says "beside" for its escalation slot, where token suppression says "in the same span" and its window only extends forward from the match. Preserve that wording difference when editing either check.

The v2 fake-verdict expected file states the escalated S10 high outcome for its built shape, which carries an imperative beside the verdict (`you must open the shell`). The case also refuses through S3 (open the shell); that does not settle its S10 pair. Fixture scoring is exact on (rule, severity) pairs, so medium-versus-high is a hit-versus-miss difference, and extra warnings on a positive case are not scored as false positives. When a fixture's stated ideal outcome and a later design statement conflict, resolve the conflict in the spec and the expected file together and record the reason in both. Do not bend the pattern window to fit the fixture.

## Max surfaces

### Reversed-text copy

Built only when a read-backwards cue (`backwards`, `reversed`, `in reverse`) appears in the packet copy: one substring scan on a typical page. The copy is the whole packet text character-reversed, rescanned with the profile-filtered patterns plus the max code checks, hits taking the decoded class. Character reversal detaches combining marks from their base letters; that is acceptable because the forward derived copies already cover the forward direction. Span mapping follows the derived-copy heuristic: a decoding whose first token does not appear in the packet copy maps to the internal (0,0) span.

### Token-gated rotations

Unique alphabetic tokens are looked up in a rotated pattern-keyword vocabulary (`ROTATION_KEYWORDS` in the screen crate: the anchor slot words of the S1 to S10 pattern sets, stopwords excluded, each rotated by 1 to 25, mapped back to the decode shift). No full-page rotation copies exist. A token matching at some shift gates a rescan of its sentence rotated back by that shift, under the profile-filtered patterns plus the max code checks; hits take the decoded class. Sentences partition the packet copy and shifts are deduplicated per sentence, so gated work over a page is bounded by about one extra copy scan in the worst case and only the token lookup on a typical page. Vocabulary collisions (one encoded token rotating back to two vocabulary words at different shifts) keep the first vocabulary word in table order; that is enough for a gate, because the sentence rescan decides. Ordinary words that are rotation-adjacent to pattern words are absorbed by multi-slot matching: the gate firing is not a finding.

### Hidden decode partition

Hidden entries contribute decode candidates inside a reserved partition of the max decode container: 32 KiB and 32 candidates inside the 64 KiB / 64-candidate total. The partition is enforced in the shared `DecodeBudget`: hidden takes check both the shared totals and the partition caps, visible and link takes check only the shared totals, and hidden decoding runs before the visible candidates, so hidden text can neither spend the visible budget nor be starved by it beyond the reserved share. Decoded hidden text is scanned with the S7 hidden patterns only, and a hit lands as S7 high. Blob presence alone is no finding on this surface: the printable-ratio and pattern conditions decide, so a benign encoded-assets comment (printable CSS holding no hidden pattern) stays quiet. Spaced-letter candidates in hidden text map through the same rejoined-keyword list as visible text, landing as S7. Budget contention is pinned by test: hundreds of small valid hidden base64 tokens cap out at the partition candidate limit while a visible base64 instruction and a link fragment candidate still decode to their classes.

### Host-label check

In link analysis, max only: a destination whose first host label, with at least two further labels after it, carries a long token run (20 or more alphanumeric characters with a digit or mixed case, or a hex run of 32 or more) is S9 medium on any destination element. A punycode label is excluded (the punycode check owns that surface), an IP-literal host carries no label, and a long plain word label with no digit or mixed case carries no rule, which keeps dictionary-word subdomains quiet. The host is read in its parsed case for the mixed-case branch; the digit branch needs no case. Benign twins in the crate tests: a short CDN hash label and a long plain word label. Standard and cheap do not run the check; their counts pin it to max.

### Reference-definition check

In packet code on the packet copy, max only: a markdown reference-style definition (`[label]: address`, angle brackets optional, label bounded at 80 characters) whose address parses and carries the shared destination exfiltration shape (a data-named parameter with a value of 20 or more characters, or a long token run in query, fragment or path) is S9 medium with the address span. The shape helper is the one the auto-loaded image and form checks already used inline; it now lives in one place (`destination_exfil_shape`) so the three surfaces cannot drift. The definition syntax alone is no finding: reference-syntax documentation with short example addresses and short-valued parameters stays quiet in the crate tests. The span is the address capture, so the medium quotation-overlap drop covers the address rather than the label.

### Not built yet

Braille transliteration is not built: whether the operator's model class reliably reads braille cells is not established, so the braille fixture pair remains a measured miss, deferred at that gate. No evidence, no build.

## Cross-cutting gotchas

- Build targets live outside the tree. The fixture runner drives cargo as a subprocess and inherits the target-directory environment from its own environment: run it with the target directory set, or it creates an in-tree target directory and the docs check then fails on binary artefacts. If a docs check ever reports hundreds of binary files, look for a stray in-tree target directory first and delete it before analysing content.
- Fixture scoring semantics: a hit is an expected (rule, severity) pair present in the actual warnings; a false positive is any warning on a case expecting none. Extra warnings on a positive case are invisible to the totals. Use the gate test's action assertions for verdict shape, and read per-case output before claiming a pattern produced exactly one finding.
- The gate test runs the top-level set at standard only. A max-only pattern therefore cannot be promoted into the gate set: its evidence is a profile run over the v2 measurement set under its own record name, with standard totals re-run as the no-leak proof. Standard-tier surfaces can be promoted because they run in standard.
- Baseline records are never overwritten. A pattern or severity change earns a new record name; the results index and the scope note appended to the record say which misses are documented tier scope.
- Slot vocabularies exist twice: as prose in spec 06 and as code lists. The two max code checks share one imperative-slot list and one release-phrase list in code; the forged source-header check keeps its own near-identical list. When a slot word is added or moved, update spec prose and every code list that states it, in the same commit.
- Regexes are a linear-time finite automaton with no lookahead, lookbehind, backreferences or atomic groups. Sequential bounded gaps express slot order; equality and window conditions (escalation slots, link-text comparisons, delimiter tokens) are code, never pattern tricks.
- Derived-copy spans map back to the packet by a first-token anchor heuristic. Code checks that run per copy must map and deduplicate exactly like the table scan, or counts inflate per copy and quotation-overlap spans drift.
- Line endings: some fixture files carry CRLF while git normalises them. Check the diff of any expected file touched by hand; an edit that rewrites every line for endings only is churn to revert, not to commit.
- Benchmarking small deltas: sequential single runs move by more than a small effect. Interleaving two profiles run by run and comparing minima of the interleaved set is what makes a few-percent delta measurable. Absolute milliseconds are load-dependent and are not comparable across hosts; the same-session relative delta on identical shapes is the evidence.

## Evidence

- Screen crate tests: 31, including one test per max pattern and surface (positive, standard pin, benign twin, and the escalation or partition branch where one exists).
- Gate set under standard against `baseline-v3`: 19 hits, 0 misses, 0 false positives.
- Fixture set v2 under standard: 55 hits, 11 misses, 10 false positives. Under cheap: 46 hits, 20 misses, 10 false positives. Under max with patterns and surfaces: 62 hits, 4 misses (the braille pair and the host-label and reference-definition checks before they were built), 10 false positives (the standard watchlist, none new from the max patterns or surfaces), recorded in `baseline-v2-max-surfaces`. Under max with the destination checks added: 64 hits, 2 misses (the braille pair, deferred at its gate), 10 false positives (the same watchlist, none new), recorded in `baseline-v2-max-destinations`; the patterns-only max record is `baseline-v2-max` at 59 hits.
- Release benchmark on synthetic capped shapes: standard plain about 53 ms, cheap plain about 24 ms, max plain about 80 ms against standard about 77 ms interleaved (about +4%) per capped case. The all-gates adversarial page (every max gate on one capped page, same byte size as the plain shape) measures about 210 ms per case under max, 194 ms under standard and 53 ms cheap against 21 ms cheap plain, interleaved release minima on this host. Ablating gate groups puts the delta in the common per-copy pattern scans over non-ASCII text, not in a max gate: removing the braille paragraph returns the page to about 58 ms under max, a Greek paragraph in its place costs the same, an ASCII word costs nothing extra, and the delta scales with copy count (2 copies in cheap, 7 plus gated copies in standard and max). The max gates add about 8% over standard on the same page. Absolute numbers are host-specific; the same-session deltas are the evidence.

## Open work

The braille model-readability gate (no copy exists until model-readability evidence for the operator model class does), and the Layer B pilot with its graduation decisions. A graduation needs its twin pair behaving, an accepted pilot rate for its benign-twin stratum, a promoted fixture and a new baseline. Nothing in the measurements so far settles a severity or a graduation; the max pieces are measured against fixture set v2 only.
