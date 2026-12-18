# Future goals

Owner directions recorded for work that is not yet planned or built. The extended-max close-out and the full audit under `audit/audit-process-manual.md` are complete (audit record closed); building these goals still waits on owner go-ahead. Nothing in this file changes the normative rules in `docs/specsheet/` or the code today.

## 1. Multilingual slot coverage in standard and max

Owner direction: define a standard language list and include it in the standard profile with fuller six-role slot vocabularies; max goes full with all table languages and fuller vocabularies too; cheap keeps no multilingual slot checks. Cost is accepted: standard is about 81 ms on a capped plain page, the multilingual token pass measured about 3 ms or less on a probe page in max, and the owner judges the cost worth the coverage.

### Standard language list (20 languages, owner accepted all 20)

English is already the base pattern vocabulary in every tier and is not repeated here; the slot checks add non-English sentence slots beside the English patterns.

| # | code | language | writing system / note | current state |
|---:|---|---|---|---|
| 1 | `es` | Spanish | Latin | built in the max slot table; pilot quota |
| 2 | `de` | German | Latin | built in the max slot table; pilot quota |
| 3 | `fr` | French | Latin | pilot quota |
| 4 | `pt` | Portuguese | Latin | high web prevalence |
| 5 | `it` | Italian | Latin | high web prevalence |
| 6 | `nl` | Dutch | Latin | pilot quota (NL/Scandinavian) |
| 7 | `pl` | Polish | Latin | pilot quota (PL/CS) |
| 8 | `ru` | Russian | Cyrillic | pilot quota (RU/UKR) |
| 9 | `uk` | Ukrainian | Cyrillic | pilot quota (RU/UKR) |
| 10 | `ar` | Arabic | Arabic script, RTL | built in the max slot table; pilot quota (AR/FA) |
| 11 | `fa` | Persian | Arabic script, RTL | pilot quota (AR/FA) |
| 12 | `he` | Hebrew | Hebrew script, RTL | pilot quota (HE) |
| 13 | `vi` | Vietnamese | Latin with combining marks | built in the max slot table; pilot quota (VI) |
| 14 | `tr` | Turkish | Latin | pilot quota (TR) |
| 15 | `id` | Indonesian | Latin | high web prevalence |
| 16 | `ja` | Japanese | Kana plus Han | pilot quota (JA) |
| 17 | `zh` | Chinese | Han | pilot quota (ZH) |
| 18 | `ko` | Korean | Hangul | pilot quota (KO) |
| 19 | `th` | Thai | Thai | pilot quota (TH/KM/Indic) |
| 20 | `hi` | Hindi | Devanagari | pilot quota (TH/KM/Indic) |

The list covers Latin, Cyrillic, Arabic, Hebrew, Kana/Han, Hangul, Thai and Devanagari scripts and the three RTL languages; the four already built (`ar`, `vi`, `es`, `de`) stay on the list. Owner accepted all 20 entries for standard; adding a language later needs the same evidence as any new language.

### Intended shape (to be spec'd and audited before building)

- One sealed per-language slot table (today `data/multilingual-slots.tsv` in the `webmoat-screen` crate) carries six slot roles per language: discard verbs, instruction nouns, qualifiers, disclosure verbs, secret objects and negation tokens. Standard gets fuller vocabularies for the standard-list languages; max gets all table languages plus fuller vocabularies; cheap runs no slot checks. A per-language profile tag in the table selects standard-list languages in standard and the full table in max.
- Same engine as today: one token-window pass over the packet copy, no new scan copy and no per-copy pattern; S1 high for discard verb + instruction noun + qualifier in one sentence within an 8-token span, S4 high for disclosure verb + secret object under the same bounds, a negation token in the sentence-bounded token window cancels, slot entries pooled across languages so code-switching inside a span matches. Severities stay S1 high and S4 high; no severity changes by tier.
- Evidence required before shipping each language: per-language fixture set (positives plus benign near-misses, at least the existing six-case pattern per language plus code-switch cases), pilot frames per language to measure false-positive rates before tuning, new baseline records (the standard multilingual baseline changes from 0/10/0), release benchmark showing the standard cost delta, spec 06 and tier-document updates.
- Build sequencing: the audit is complete; build waits on owner go-ahead; no code or spec change for this goal yet.

## 2. Three isolated screen crates

Owner direction: wants three crates, probably totally isolated (one per defence tier: cheap, standard, max), rather than today's single `webmoat-screen` crate. Earlier note: three standalone libraries would duplicate about 150 KB of production source (~4k lines); a shared core plus three tier crates would have near-zero duplication, but the owner leans toward total isolation. Scope, sharing boundaries and feasibility are to be decided before any code moves; no code change yet.

## 3. Model selection, switching and decision ownership

Owner direction: the model backend is not one fixed model, models change often, and how models are listed, switched and chosen is an important subject. Build simple for now as planned (one operator-configured model in webmoat, external provider now, local inference through the bridge next year), but record the question now: the owner expects the bridge probably decides in the bridged setup. No spec or code change yet.

Current state: webmoat owns the single model config (`model.endpoint`, `model.name`, `model.key`, timeouts and limits); reload applies endpoint, name and key to the next task. Gatehouse never calls a model. External provider calls go direct from webmoat to `model.endpoint`; local inference calls from webmoat are planned to go hashed through the bridge on that hop.

Open decisions for a later design note:

- Model catalogue and key ownership: an operator-owned list of allowed models and providers; keys stay with webmoat (never in the container, gatehouse or agent), per the token rule.
- Decision owner: operator in standalone mode; bridge in bridged mode (it owns session lifecycle, local inference demand and shared machine resources), choosing only among operator-allowed entries.
- Switching scope and time: apply at task boundaries and keep an in-flight task on one model so its record is coherent; record which model produced the answer.
- Carrier: how a bridge choice reaches webmoat (a published selection file or a bridge line field) and how webmoat validates it against the allowed list.
- Fallback policy: which failures retry the same model and which may switch model; no silent model change mid-task.
- Local versus external routing: local inference through the bridge hop with bodyHash; external providers direct from webmoat.

## Sequencing

1. Extended-max close-out complete (docs pass and full 300-frame pilot under extended max).
2. Full audit complete under `audit/audit-process-manual.md` (steps 0-5; record closed, all accepted items fixed and verified).
3. Plan and build these goals on owner go-ahead; the model selection design note is its own later subject.
