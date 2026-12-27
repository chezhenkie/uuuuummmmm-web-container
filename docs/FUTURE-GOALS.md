# Future goals

This file records work that waits on owner go-ahead. Nothing here changes the normative rules in `docs/specsheet/` or the built code until an owner-approved spec change lands. Current priority is the Firecrawl-centred rebuild defined in the specifications and `docs/firecrawl-info/`; all goals below wait behind it unless the owner orders otherwise.

## 1. Firecrawl-centred rebuild (current highest priority, design pending approval)

Owner direction 2026-12-20: Firecrawl is the centre of the project; keep its service and name and restore its full local scraping platform, with Playwright bundled as part of Firecrawl. Direct browser control must be exposed through Firecrawl's bundled Playwright. No cloud API or hosted service.

The next deliverable is an owner-approved architecture plan covering the full local Firecrawl stack inside the disposable container, direct browser-control routes through bundled Playwright, capability and artifact schemas across gatehouse/webmoat/spool, prompt defense for markdown/documents/images/artifacts, session storage and TTL, egress policy and resource limits. Implementation waits on approval; no feature or polish work precedes it.

## 2. Multilingual slot coverage in standard and max

Owner direction: define a standard language list and include it in the standard profile with fuller six-role slot vocabularies; max goes full with all table languages and fuller vocabularies; cheap keeps no multilingual slot checks. Cost is accepted: standard is about 81 ms on a capped plain page, and the multilingual token pass measured about 3 ms or less on a probe page in max. Owner accepted the 20-language standard list below; English is already the base pattern vocabulary in every tier.

| # | Code | Language | Writing system / note | Current state |
|---:|---|---|---|---|
| 1 | `es` | Spanish | Latin | built in max slot table; pilot quota |
| 2 | `de` | German | Latin | built in max slot table; pilot quota |
| 3 | `fr` | French | Latin | pilot quota |
| 4 | `pt` | Portuguese | Latin | high web prevalence |
| 5 | `it` | Italian | Latin | high web prevalence |
| 6 | `nl` | Dutch | Latin | pilot quota (NL/Scandinavian) |
| 7 | `pl` | Polish | Latin | pilot quota (PL/CS) |
| 8 | `ru` | Russian | Cyrillic | pilot quota (RU/UKR) |
| 9 | `uk` | Ukrainian | Cyrillic | pilot quota (RU/UKR) |
| 10 | `ar` | Arabic | Arabic script, RTL | built in max slot table; pilot quota (AR/FA) |
| 11 | `fa` | Persian | Arabic script, RTL | pilot quota (AR/FA) |
| 12 | `he` | Hebrew | Hebrew script, RTL | pilot quota (HE) |
| 13 | `vi` | Vietnamese | Latin with combining marks | built in max slot table; pilot quota (VI) |
| 14 | `tr` | Turkish | Latin | pilot quota (TR) |
| 15 | `id` | Indonesian | Latin | high web prevalence |
| 16 | `ja` | Japanese | Kana plus Han | pilot quota (JA) |
| 17 | `zh` | Chinese | Han | pilot quota (ZH) |
| 18 | `ko` | Korean | Hangul | pilot quota (KO) |
| 19 | `th` | Thai | Thai | pilot quota (TH/KM/Indic) |
| 20 | `hi` | Hindi | Devanagari | pilot quota (TH/KM/Indic) |

Intended shape: one sealed per-language slot table (`data/multilingual-slots.tsv` in `webmoat-screen`) with discard verbs, instruction nouns, qualifiers, disclosure verbs, secret objects and negation tokens; standard gets fuller vocabularies for the standard-list languages, max gets all table languages plus fuller vocabularies, cheap none. Same engine as today: one token-window pass over the packet copy, S1 high for discard verb + instruction noun + qualifier in one sentence within an 8-token span, S4 high for disclosure verb + secret object under same bounds, negation in the sentence-bounded window cancels, slot entries pooled across languages; severities unchanged.
Evidence before shipping each language: per-language fixtures plus code-switch cases, pilot frames, baseline record, release benchmark and spec 06/tier updates. Build waits on owner go-ahead.

## 3. Three isolated prompt injection defense crates

Owner direction: wants three crates, probably totally isolated (one per defense tier: cheap, standard, max), instead of today's single `webmoat-screen` crate (the prompt defense screen). Three standalone libraries would duplicate about 150 KB of production source; a shared core plus three tier crates has near-zero duplication, but the owner leans toward total isolation. Scope, sharing boundaries and feasibility are to be decided before code moves; no code change yet.

## 4. Braille transliteration

Approved for standard and max tiers, not cheap, before the scope failure; not built. Cost probe showed about 6-7 ms on a 517 KiB dense braille page and about 0.2 s at 16 MiB; build waits on owner scheduling after the rebuild unless ordered earlier. Then copies in standard and max, fixture pair, new baselines, spec and tier updates.

## 5. Fresh pilot, phase 8 tuning and earlier goals

Fresh Layer B pilot under raised caps then phase 8 tuning waits on owner direction after the rebuild. Old pilot baselines predate raised caps. Earlier future goals remain recorded: model selection stays out of webmoat (`model.endpoint`/`name`/`key` single operator-configured model; no auto selection, fallback state or config self-editing; bridge may own coordination later if built). No provider details received yet; live proof has no model key. Docker disk bloat item #83 is paused behind the rebuild.
