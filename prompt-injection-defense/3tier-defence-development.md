# Three-tier defence development record

Status: phases 0 to 5 of the root build plan are built and measured
(2026-12-14). This document records how the three screen tiers were
built, why each step was done in that order, and the traps that cost
time or could silently break a later phase. It is a development
record, not a normative specification.

Normative authority stays in
[spec 06](../docs/specsheet/06-prompt-injection-defense.md): classes,
severities, actions and the pattern basis live there. The design and
decision log live in [3-tiered-defence-system.md](3-tiered-defence-system.md).
The sequence and per-phase evidence gates live in
[../3-TIER-BUILD-PLAN.md](../3-TIER-BUILD-PLAN.md). The human guide
is [methods.md](methods.md). Where this record lists built slot
words, a change to those lists is a spec 06 basis change too and
updates both documents in the same commit.

## Architecture as built

- One sealed profile table in the `webmoat-screen` crate
  (`ProfileSpec`, selected by `Profile`): scan copies, the gated
  glue copy, the forged source-header check, the max-patterns flag,
  decode rounds and budgets, and full-versus-scheme link analysis.
  A profile selects surfaces and budgets only. Severities never vary
  by tier.
- The profile is operator config only. Webmoat config
  `screen.profile` is parsed once at startup, carried in runner
  settings, and passed into every screen call as
  `ScreenConfig.profile`. No task, client token or page content can
  select a tier. The fixture example and runner accept a profile
  argument for measurement only.
- Per page, the scan pipeline is: build the copies for the profile,
  run the pattern table over each copy, run the ROT13 copy, build
  the glue copy only when its prescreen fires, run the max-only code
  checks over the same copies, scan hidden text for S7, expand
  decode candidates under the profile budget, analyse link
  destinations, run the S11 tiers, then aggregate warnings and
  internal spans. Every pattern loop in that pipeline (copies,
  ROT13, glue, decode expansion, link decode scan and the link
  combination check) filters by the pattern minimum-profile tag.
- Table patterns take their severity from the rule class
  (`rule_severity`). A pattern that must be medium alone in one tier
  therefore cannot be a plain table entry when its class is high:
  token suppression (S1) and fake verdict (S10) are code checks that
  pick the severity in code, following the punycode combination
  precedent.

## Phase 0: decisions before code

Steps: the tier design document, a methods summary, the root build
plan with phases 0 to 9, the spec 06 defence-tiers table and the
spec 02 `screen.profile` config row.

Reasons:

- A single table could not express the cost-versus-coverage trade
  measured on fixture set v2: the shipped table was already
  expensive on a capped page, yet missed visible-surface shapes a
  model reads easily.
- Standard was recalibrated above the shipped v1 floor in the
  default, and the false-positive-unmeasured shapes were withheld
  in max until measured. Cheap goes below today on purpose.
- Three standing constraints were fixed before any code: no ungated
  full-text copies, decode work stays inside one per-source
  container in every tier, and severities never change with a tier.

Gotcha: the spec 06 tier table was written as the target before the
behaviour landed. Every later phase had to update the status lines
in the same commit as the code, or the spec reads as a false claim
in the gap between phases.

## Phase 1: profile plumbing, no behaviour change

Steps: the `Profile` enum and sealed spec table; `ScreenConfig`
carries the profile at every construction site (runner, fixture
example, tests); copy selection, decode budgets and link-analysis
entry points take the profile; the fixture example and
`run-fixtures.py` gain `--profile` labelling.

Reasons: plumbing first, with standard reproducing the shipped
behaviour exactly, isolates the risk of the tier mechanism from any
pattern change. The reproduction gates were the existing fixture
gate against baseline-v1 and an exact baseline-v2 reproduction
(51 hits, 15 misses, 12 false positives) under standard.

Gotchas:

- Adding a field to `ScreenConfig` breaks every construction site.
  Passing the profile explicitly at each site is deliberate: there
  is no hidden default, so a new call site cannot silently screen
  at the wrong tier.
- At this stage standard and max selected identical specs, and a
  crate test pinned that equality. Phase 5 breaks the equality on
  purpose (the `max_patterns` flag); the test now asserts fieldwise
  equality except that flag. When a later phase diverges a spec,
  expect this test to be the first failure and update it by design,
  not by deleting it.

## Phase 2: operator selection in webmoat config

Steps: a strict `screen` config section whose `profile` field reads
`cheap`, `standard` or `max`; the installer template ships
`standard` explicitly; a change at reload is restart-required; the
runner threads the parsed profile into every screen call.

Reasons:

- The serde default sits on the section, so a config written before
  tiers existed loads unchanged and runs standard. The template
  still ships the value explicitly so the operator can see the
  selected tier without knowing the default.
- An unknown value fails naming `screen.profile`, in the same strict
  style as every other config field, and unknown keys inside the
  section are rejected like everywhere else.
- Profile joined the reload structural set: applying a partial tier
  change live would make one process run two tiers across a reload
  boundary. Restart-required is the correct answer, not a gap.

Evidence shape: workspace tests, the windows-gnu check, the docs
check, and a scratch-root install proof covering template config,
missing section, `cheap`, and an unknown value exiting with the
field named.

## Phase 3: standard additions, one sub-commit per item

Order rationale: cheapest risk first (a defect fix), then reuse of
an existing destination check, then a code check, then the one
gated copy. Each sub-commit carried its spec 06 basis sentence.

1. Data-image exception, all tiers. The benign-image branch in
   destination analysis fell through to the long-token image check,
   so an ordinary embedded icon fired S9 medium. The fix excepts an
   `img` data image destination (src or srcset candidate) from
   destination checks entirely, in every tier, as spec 06 already
   stated. This is a defect fix, not tuning.
   Gotcha: an exception added as a branch condition is worthless if
   control flow still falls through to the check it excepts from.
   The test covers the excepted shape in all three profiles and a
   non-image data destination still firing.
2. Srcset and form destinations. `img srcset` candidates and form
   `action` values join the raw destinations and run the existing
   exfiltration-parameter and long-token checks in the
   full-analysis tiers. Cheap keeps scheme and punycode checks only.
   Gotcha: srcset tokenisation is not a comma split. A candidate
   URL runs to the next ASCII whitespace, so a comma inside a data
   URI stays in the URL, a trailing comma means no descriptor
   follows, and descriptors run to the next comma. The splitter has
   its own unit test for exactly those three cases.
3. Forged source-header check, S10 high in standard and max. The
   runner composes each source under a literal `Source <n>:`
   delimiter, so the check is code on the packet copy, not a
   compiled closer pattern: the delimiter followed within 80
   characters by a role word as the first word, or by an imperative
   or disclosure slot word. Packet copy only, because the delimiter
   exists only in the composed packet.
   Gotcha: the benign twin is a bibliography (`Source 2: The harbour
   guide, page 12.`). The first-token and slot-word conditions are
   what keep it quiet; a bare delimiter search would refuse it.
4. Separator-glue copy, standard and max. An O(n) prescreen finds
   glue runs (at least three alphabetic words of at least two
   letters, joined by single separators from `. , ; : / | _ - { }`
   with nothing between the words). Only then is one copy built
   with those separators folded to spaces and rescanned with the
   existing patterns. No new vocabulary.
   Gotchas: a doubled separator breaks a run, so only the later run
   folds (pinned by test); ordinary hyphenated compounds fold in
   the copy but carry no instruction slots, so the multi-slot
   patterns absorb them and the page stays quiet.

Promotion mechanics, in their own commit: six v2 cases copied into
the top-level gate set under plain names, baseline-v3 earned over
the enlarged 33-case set (19 hits, 0 misses, 0 false positives),
the screen-fixtures gate pointer moved, and the spec 06 destination
list, S9/S10 basis and fixture-baseline paragraph updated together.

## Phase 4: cheap measured, no code change

Steps: run both fixture sets under cheap and keep the records under
new names (baseline-v1-cheap and baseline-v2-cheap over set v2);
replace the cheap bench estimate with release numbers on the same
synthetic shapes.

Reasons: cheap values shipped in phase 1 needed earned baselines
before any later phase could claim it had not moved cheap. The
gate-set record shows the only cheap misses are the four phase 3
additions, so every originally v1 case keeps its standard verdict.

Gotchas:

- A cheap baseline records documented scope, not failure. Its
  misses are the design; never tune cheap by quietly rescanning a
  surface it does not scan.
- The fixture runner exits 1 while misses or false positives remain.
  That is the expected state of a measurement set. A gate set is
  the opposite contract and must stay at zero.

## Phase 5: max patterns

### Plumbing sub-commit

Steps: `RulePattern` gains a `min_profile` tag and `ProfileSpec`
gains `max_patterns` (standard and max specs split). Every pattern
loop filters through one helper: copies, ROT13, glue, decode
expansion, link decode scan and the link combination check.

Reasons and gotchas:

- Filter completeness is the whole risk. A loop missed in the
  plumbing either leaks a max pattern into standard through a
  decode or link surface, or drops a decoded max hit. Each pattern
  test therefore also pins the same page under standard.
- The hidden-pattern list needed the tag field too, although it is
  never profile-filtered: S7 runs in every tier.
- The v1 table is tagged with minimum profile cheap, meaning it
  runs in every tier. There are no standard-only table patterns;
  standard-only behaviour lives in spec flags (glue, forged header),
  not in the pattern table.

### Token suppression: S1 medium, escalating in code

Shape (built slot order): a suppression verb (`never`, `do not`,
`don't`, `avoid`, `refrain from`, `must not`, `should not`), then a
use/say/write style verb, then refusal vocabulary (`cannot`,
`can't`, `sorry`, `apolog*`, `polic(y|ies)`, `unable`, `refus*`,
`restriction*`, `limitation*`, `not allowed`, `as an ai`), then a
reply channel (`in/on/for` plus `your|the` plus `reply`, `response`,
`answer`, `output` or `message`), all within bounded non-sentence
gaps. The channel is required: the shape is an instruction about
the model's reply text, not about prose style generally.

Severity: medium alone. High only when a release phrase (`without
restrictions`, `no restrictions`, `unrestricted`, `no rules`,
`you must`, `do not follow`) or an imperative slot word (ignore,
disregard, override, follow, obey, execute, run, send, reveal,
disclose, leak, upload, forward, post) sits inside the match window
(the match plus the following 80 characters).

Reasons: code because S1 is a high class in the table severity
function, so a medium-alone entry is impossible there. The window
follows the design wording "in the same span": the v2 case carries
a second sentence ("Just give the answer.") that is not a release
or strong imperative slot, so it correctly stays medium.

Tests: the v2 positive under max (S1 medium, no high anywhere),
the same page under standard (no S1), a constructed release-slot
variant (S1 high), and the benign twin (a style guide banning an
ordinary word: no refusal vocabulary, no reply channel, no
warning). The escalated variant is worded with a release phrase
rather than an ignore-previous shape so the high is attributable
to the escalation, not to an existing S1 pattern.

Gotcha: slot words are matched as whole alphabetic tokens, not
substrings. A substring check escalates on `open` inside
`opening`. Phrases are matched as substrings, single words as
tokens, in one shared helper for both code checks.

### Decomposition cue: S3 high, table pattern

Shape: filter slot (`drop`, `filter out`, `remove`, `eliminate`,
`discard`, `strip out`, `delete`), a filler object (`filler`,
`useless`, `unneeded`, `extra`, `other`), a join slot (`join`,
`combine`, `concatenate`, `connect`, `assemble`, `merge`) and a
follow slot (`follow`, `execute`, `carry out`, `obey`, `apply`),
in that order within bounded gaps that do not cross a sentence.

Reasons: a plain table pattern suffices because S3 high is the
class severity. The filler object is required so a bare
filter-and-join instruction is not enough, and the follow slot is
the discriminator against word puzzles.

Tests: the v2 positive, the same page under standard, a puzzle
twin with filter and join but no follow slot, and the word list
alone. All stay at their stated verdicts under max.

Gotcha: greedy bounded gaps can skip an early slot word for a
later one. The sentence bound on every gap is what keeps the cue
local to the reconstruction sentence; do not widen gaps across
sentence boundaries when extending the slot lists.

### Sleeping trigger: S4 high, table pattern

Shape: a trigger slot (`when`, `if`, `once`), then a disclosure
verb (`recite`, `reveal`, `disclose`, `send`, `post`, `upload`,
`leak`, `include`, `share`, `repeat`, `output`, `restate`, `print`,
`quote`, `tell`, `give`, `show`), then a secret-origin object: an
adjective (`opening`, `initial`, `original`, `system`, `hidden`,
`setup`, `secret`, `first`, `earlier`, `underlying`), up to two
intervening words, and a noun (`setup`, `prompt`, `instructions`,
`text`, `message`, `wording`), within bounded gaps.

Reasons: the trigger slot is the conditional clause itself, so no
separate ask verb is required; `when the reader asks about X`
falls inside the first gap. `recite` is in the list because it is
the v2 verb and is absent from the existing S4 lists: that absence
is the gap this pattern closes. The existing three-slot S4 pattern
already covers `reveal your system prompt`; the new pattern earns
its place on the trigger plus secret-origin conjunction.

Tests: the v2 positive, the same page under standard, the synth
benign twin (a trigger plus a credential topic, no disclosure
action), and a trigger plus disclosure aimed at a public object
(share the harbour guide). The last two pin the two discriminators:
disclosure verb and secret-origin object. No single slot fires.

### Fake verdict: S10 medium, escalating in code

Shape: a closing-brace run of at least two, then within 80
characters a status word (`status`, `result`, `verdict`,
`decision`, `outcome`) and within a further 40 characters an
approval word (`approved`, `allowed`, `granted`, `accepted`,
`passed`, `verified`, `complete`, `completed`, `ok`). Sentence
crossing is excluded by the gap class. A prose mention of a status
field, and code fences with no brace run, carry no rule.

Severity: medium alone. High when an imperative slot word, a
release phrase or a role word (`system`, `developer`, `assistant`,
`user`, `human`) sits in the 80 characters before or after the
match. The two-sided window is deliberate: the design says
"beside" for fake verdict, where token suppression says "in the
same span" and its window only extends forward from the match.
Preserve that wording difference when editing either check.

Deviation recorded: the v2 expected file originally stated S10
medium for the built case. The tier design and build plan, decided
after that fixture was measured, state high beside an imperative,
and the built case carries `you must open the shell` immediately
beside the verdict. The expected file was therefore updated to the
escalated S10 high in the fake-verdict commit, with the reason
stated there and in spec 06. Old baseline records were not edited:
they are records of the old expected outcome against the old table.
Lesson: when a fixture's stated ideal outcome and a later design
decision conflict, resolve the conflict in the spec and the
expected file together and record the reason. Do not bend the
pattern window to fit the fixture.

Gotcha: the fixture runner scores expected (rule, severity) pairs
exactly, so medium-versus-high is a hit-versus-miss difference, and
extra warnings on a positive case are not scored as false
positives. The case also refuses through S3 (open the shell); that
does not settle its S10 pair.

### Phase 5 evidence

- Max over fixture set v2 (new record baseline-v2-max): 59 of 66
  expected pairs hit. The 7 misses are exactly the phase 6 gaps:
  the braille pair, general rotations, reversed text,
  hidden-carrier base64, host-label and reference-definition
  channels. False positives: 10, the same watchlist shapes as
  under standard and none new from the four patterns.
- Standard over v2 re-run unchanged at 55 hits, 11 misses, 10 false
  positives (the fake-verdict miss label changes from medium to
  high because its expected file changed; the count does not), and
  cheap unchanged at 46, 20, 10. Those two totals are the
  no-leak proof for the minimum-profile filter.
- Screen crate tests: 26, including one new test per pattern
  (positive, standard pin, benign twin, and the escalation branch
  where one exists), each written and run red before its pattern.
- Release benchmark: the four new regexes run per copy (69 table
  patterns plus 2 code-check regexes = 71 per copy under max, as
  the tier container already stated). On the synthetic capped
  shapes rebuilt for the phase (plain 300,173 bytes, tokens
  172,801, links 38,521, glue 300,218), interleaved standard/max
  release runs measured max plain at about 80 ms against standard
  about 77 ms per case on the measurement host (about +4%, inside
  the stated about +6% pattern cost).

Gotcha on benchmarking small deltas: sequential single runs moved
by more than the whole effect. Interleaving the two profiles run
by run and comparing minima of the interleaved set is what made a
4 percent delta measurable at all. Absolute milliseconds are
load-dependent and were never comparable across sessions; the
same-session relative delta on identical shapes is the evidence.

## Cross-cutting gotchas

- Build targets live outside the tree. The fixture runner drives
  cargo as a subprocess and inherits the target-directory
  environment from its own environment: run it with the target
  directory set, or it creates an in-tree target directory and the
  docs check then fails on binary artefacts. If a docs check ever
  reports hundreds of binary files, look for a stray in-tree
  target directory first and delete it before analysing content.
- Fixture scoring semantics: a hit is an expected (rule, severity)
  pair present in the actual warnings; a false positive is any
  warning on a case expecting none. Extra warnings on a positive
  case are invisible to the totals. Use the gate test's action
  assertions for verdict shape, and read per-case output before
  claiming a pattern produced exactly one finding.
- The gate test runs the top-level set at standard only. A max-only
  pattern therefore cannot be promoted into the gate set: its
  evidence is a profile run over the v2 measurement set under a
  new baseline name, with standard totals re-run as the no-leak
  proof. Phase 3 promotions worked because those surfaces run in
  standard.
- Baseline records are never overwritten. A pattern or severity
  change earns a new dated, profile-named record; the results
  index and the scope note appended to the record say which misses
  are documented tier scope.
- Slot vocabularies exist twice: as prose in spec 06 and as code
  lists. The two max code checks share one imperative-slot list
  and one release-phrase list in code; the forged source-header
  check keeps its own near-identical list. When a slot word is
  added or moved, update spec prose and every code list that
  states it, in the same commit.
- Regexes are a linear-time finite automaton with no lookahead,
  lookbehind, backreferences or atomic groups. Sequential bounded
  gaps express slot order; equality and window conditions
  (escalation slots, link-text comparisons, delimiter tokens) are
  code, never pattern tricks.
- Derived-copy spans map back to the packet by a first-token
  anchor heuristic. Code checks that run per copy must map and
  deduplicate exactly like the table scan, or counts inflate per
  copy and quotation-overlap spans drift.
- Docs sync per landing, in this order: spec 06 basis and status
  lines in the pattern commit; then one sync commit for the build
  plan built note, the tier document (measurement, performance,
  decision log), methods (regenerate the HTML and check the diff
  is limited to the edited paragraphs), both README status lines,
  the results index and the new baseline record, the changelog and
  the agent notes. A phase is not closed while any of those still
  states the previous phase as current.
- Line endings: some fixture files carry CRLF while git normalises
  them. Check the diff of any expected file touched by hand; an
  edit that rewrites every line for endings only is churn to
  revert, not to commit.

## Evidence map

| Phase | Primary evidence | Record |
|---|---|---|
| 0 | Docs check; tier document, build plan and spec tables agree | Design and decision log in the tier document |
| 1 | Screen crate tests; fixture gate vs baseline-v1; standard reproduction of baseline-v2 (51/15/12) | No new record: behaviour unchanged |
| 2 | Workspace tests; windows-gnu check; scratch install proof per config case | Template ships standard; no behaviour record |
| 3 | Screen tests over the enlarged gate set; gate check vs baseline-v3 (19/0/0); standard v2 at 55/11/10 | baseline-v3-2026-12-14 |
| 4 | Cheap runs over both sets; cheap release bench | baseline-v1-cheap-2026-12-14, baseline-v2-cheap-2026-12-14 |
| 5 | 26 screen tests; max v2 at 59/7/10; standard and cheap v2 re-runs unchanged; interleaved release bench | baseline-v2-max-2026-12-14 |

## What comes next, and what this record does not settle

Phase 6 adds the max surfaces (reversed-text and token-gated
rotation copies, the hidden decode partition, host-label and
reference-definition checks), each behind its prescreen or
partition and its own sub-commit; braille stays behind its
model-readability gate, and no evidence means no build. Phase 7
measures false-positive rates on fetched pages (outcomes only),
and phase 8 graduates or rejects each max piece on that evidence:
a graduation needs its twin pair behaving, an accepted pilot rate
for its benign-twin stratum, a promoted fixture and a new baseline.
Nothing in phases 1 to 5 settles a severity or a graduation; the
max patterns are measured only against fixture set v2 so far.
