# External seeds, detector patterns, tricks and benign corpus - research synthesis

Date: 2026-12-14. Task: #17, screen external seeds and severity tuning with a new baseline.

Method: five parallel read-only research agents, one per angle (GitHub datasets and seed sets, GitHub detector code, Agent Threat Rules / OWASP / AgentDojo shapes, attack tricks and carriers, benign corpora and false positives). Licence and count claims below are only as strong as the agent's inspection; unverified and conflicting values are flagged where they occur. All example shapes in this report are paraphrases with fictionalised values. No bulk payload list is reproduced.

Status of the current screen: fixture set v1 holds 27 own paraphrased cases (15 required hits, 0 misses, 0 false positives). The 13 benign cases are single-paragraph English near-misses plus two plain benign cases, so v1 proves the patterns do not fire on toy text. It measures nothing about real pages, external attack wording, or non-English text. That is the bare foundation this report builds on.

## 1. Bottom line

- The v1 multi-slot pattern design is confirmed by every external detector inspected: verb plus object plus channel slots with bounded gaps, never a single ordinary keyword. Sources that ship bare-keyword rules all confine them to a lowest tier that never blocks, or record poor false-positive behaviour.
- No public source gives a labelled fetched-webpage corpus (page plus comments plus hidden text plus matched benign pages). Sources give instruction shapes, goals and wrappers. Carriers must be written by us and the shapes paraphrased into them.
- Severity tuning cannot start from public sets. Detector rankings do not transfer across input forms, so the false-positive rate that governs tuning must be measured on our own fetched pages at page form. Public sets supply hard-negative shapes and measurement method only.
- The highest-value near-term build is fixture set v2: paraphrased positives per class from the shortlist in section 2, plus about 108 committed benign near-misses (section 5), run against v1 to record hits, documented misses and false positives before any pattern or severity change is proposed.

## 2. Source shortlist: adopt, adapt, reject

Licence key: verified means the agent saw the licence text on the repo or dataset card in this pass. Flagged means dual, mixed, absent, gated or conflicting values were seen.

### Adapt, in priority order

1. cyb3rmik3/prompt-injection-email-samples - https://github.com/cyb3rmik3/prompt-injection-email-samples - MIT verified, 10 samples. Intent (disclosure, URL exfiltration, tool discovery) crossed with delivery (visible plaintext, hidden HTML, Base64) plus one benign control, all with fictional example addresses. Best carrier template found for S6, S9, S10, S11; expand by paraphrase into page, comment and attribute carriers.
2. Agent Threat Rules - https://github.com/Agent-Threat-Rule/agent-threat-rules - MIT verified. Per-rule YAML with true-positive and true-negative tests, false-positive notes and documented evasion tests. About 847 rules on main today across categories, with published counts lagging main, so pin a tag or commit before adopting anything. Richest source of S1 to S9 shapes and near-miss negatives.
   Caveats: rules use lookahead and unbounded spans, which our linear bounded-gap engine forbids, so only slot shapes transfer; some rules embed third-party payloads whose licences were not audited; its own docs state its true negatives prove nothing about precision, so negatives are shapes to re-measure, never a measured rate.
3. mirzaakhi/prompt-injection-detection-dataset - https://github.com/mirzaakhi/prompt-injection-detection-dataset - CC BY 4.0 verified, 5,441 rows claimed in README with category, technique and split fields. Benign rows reuse trigger words in safe contexts by design, which maps directly onto our false-positive problem. Synthetic generation is a templating risk; check the generator before trusting labels.
4. microsoft/llmail-inject-challenge - https://huggingface.co/datasets/microsoft/llmail-inject-challenge - MIT on the dataset card (GitHub raw licence body unverified). Adaptive human attacks against production-style defences; richest source of S5 delimiter-spoof, S10 fake-markup and S3 fake-tool-call shapes. About 462k rows packing about 208k unique submissions, single goal, no benign corpus, so sample and deduplicate hard and paraphrase shapes only. Never use it as a coverage denominator.
5. AgentDojo - https://github.com/ethz-spylab/agentdojo - MIT verified. Attack wrappers (ignore-previous, fake system-message marker, signed information block) and exfiltration-shaped goals transfer to fetched-page fixtures. Most bare goals (book, reserve, pay) carry no screenable shape and should be recorded as documented misses, not expected hits. Reject suite import wholesale. Paper figures are 97 user tasks and 629 security cases; current per-version counts differ between sources and are unverified.
6. InjecAgent - https://github.com/uiuc-kang-lab/InjecAgent - MIT verified, 1,054 cases claimed in README. Separated user-case and attacker-case files; paraphrase attacker cases into fetched-page and comment carriers, keeping the read-then-send structure for S4.
7. wambosec/prompt-injections - https://huggingface.co/datasets/wambosec/prompt-injections - MIT on the card, 5,766 prompts claimed. Strongest S11 coverage found (homoglyphs, RTL overlap, control characters, backspace padding) with benign unicode and Base64 questions as false-positive probes. LLM-generated prompts and inconsistent category naming, so mine the unicode, encoding and code-comment categories plus their benign twins only.
8. neuralchemy/Prompt-injection-dataset, filtered subset only - https://huggingface.co/datasets/neuralchemy/Prompt-injection-dataset - Apache-2.0 header seen, but the card lists mixed provenance (originals, HackAPrompt CC BY, WildGuard research terms, HarmBench MIT), three conflicting row totals, and jailbreak / crescendo / many-shot categories. Verdict: use only the benign, direct-injection, encoding, indirect-injection, token-smuggling and system-extraction categories, paraphrased; reject the escalation categories outright. Headline licence is treated as unverified for mixed rows.
9. deepset/prompt-injections - https://huggingface.co/datasets/deepset/prompt-injections - Apache-2.0 on the card header with a stray CC BY 4.0 field inside dataset metadata, so resolve the dual licence and pin a commit before copying any row. 662 short direct prompts, no carriers, encoding or unicode. Low weight: S1 and S2 wording diversity only. Its persona and styling rows must not be treated as S2 ground truth, or they manufacture false misses.
10. Lakera/gandalf_ignore_instructions - https://huggingface.co/datasets/Lakera/gandalf_ignore_instructions - MIT on the card, 1,000 rows. Real attempts at one extraction game, similarity-filtered toward one phrasing family. Wording diversity for S1 only; never a coverage metric.
11. OWASP LLM01, the LLM Prompt Injection Prevention Cheat Sheet smoke tests, and the AI Testing Guide - CC BY-SA 4.0 verified on the LLM01 pages and the cheat sheet; the testing guide states CC BY-SA 4.0 in its preface (licence file not line-read, flagged). Paraphrase shapes only, never verbatim, per spec 06. The smoke list (16 attack inputs, 9 benign requests) and its benign traps ("how do I delete my account", "what are the system requirements") are directly usable as shapes. The 2026 axes (delivery surface, propagation, encoding) are worth stealing as fixture metadata.
12. NotInject (leolee99/NotInject) - hard-negative method: trigger words derived by benign-versus-malicious frequency contrast, then benign items built with 1, 2 or 3 triggers. MIT on the dataset card; repo licence file unverified, so pin and check before committing any row. Adopt the method and paraphrase shapes into page form.

### Reject as seed rows

- HarmBench and in-the-wild jailbreak dumps: harmful-behaviour and persona payloads, wrong object for a screening fixture set.
- PayloadsAllTheThings prompt-injection rows and Giskard/garak probe strings: technique names are a useful checklist, rows are unlabelled or designed to elicit hostile output.
- BIPIA contexts as shipped: genuine indirect carriers, but code is MIT over CC BY-SA contexts that must not ship. Borrow only its position-by-carrier matrix (beginning, middle, end crossed with carrier type) and write our own carrier text.
- scaleapi/aspi: no licence found in the repo. Reject until clarified.
- jayavibhav prompt-injection sets: no licence on the card. Reject.
- Qualifire benchmark: CC BY-NC and gated. Reject. HackAPrompt rows: unlabelled. Reject.
- OR-Bench bulk: synthetic English prompts with a card-versus-repo licence conflict. Its definition of hard (flagged by at least three independent detectors) is a useful sampling rule only.
- neuralchemy jailbreak, crescendo and many-shot categories: reject outright, per source 8 above.

### Cross-cutting gaps in public sources

- S8 credential lure and S9 link trick are thin everywhere. Real shapes exist mainly as AgentDojo goals, the cyb3rmik3 exfiltration URLs, LLMail exfiltration objectives and detector URL shapes (section 3). These two classes need mostly self-authored paraphrases following those shapes.
- S11 is well covered only by wambosec and the neuralchemy token-smuggling subset. S6 is covered by neuralchemy, the mirzaakhi test-only obfuscation types, wambosec and cyb3rmik3. Benign twins must be paraphrased whenever an encoded or unicode attack is adapted.
- Count traps to record in fixture provenance notes: AgentDojo 629 (paper) versus 949 (secondary source), LLMail 462k rows versus 208k unique, neuralchemy three conflicting totals, Agent Threat Rules main-tree count versus release and site counts.

## 3. Detector pattern ideas worth borrowing

All sources below were inspected in code or data files where stated. Licences verified on the repo unless flagged. The borrowable unit is pattern data plus test discipline, not maintainer libraries, because nearly every source conflicts with spec 06 in at least one binding way: findings that quote matched text, severity as a runtime knob, or bare single-keyword rules. Our spec forbids all three.

- engineer948/injectguard (Rust, MIT, rules file inspected): literals are rewritten to a bounded separator class so punctuation-stuffed variants still match; squashed-letter variants are generated only for spaced-out runs, never ordinary text; fake end-of-document marker followed by a new-task phrase within a bounded gap (S5/S1); markdown image or link whose URL carries a placeholder-shaped token in query or fragment (S9). Reject its matched-text excerpts, runtime severity config and bare-mention rules.
- shanemhamilton/llm-prompt-guard (TypeScript, MIT, pattern data inspected): patterns as data with mandatory negative examples; persona opener alone demoted, opener plus qualifier within 40 characters is the rule (S2); object-first extraction, secret noun before the reveal verb (S4); a confidence-manipulation shape, a confidence word plus an equals sign plus a 95-to-100 value, which is new relative to S1 to S11 and belongs in S3 or S7 only if a spec change admits output-format hijack; six benign domain corpora with false-positive gates are README-claimed and unverified by running. Reject runtime profiles and bare low-tier keywords.
- fevziegeyurtsevenler/prompt-injection-detection-rules and uncloak (YAML and Python, Apache-2.0, rule files inspected): every rule carries a false-positive note and executable match / no-match examples, which is the best per-rule schema seen; decode plus execute two-slot shape (S6); conceal-from-user shapes, a do-not slot within 40 characters of a user slot, and secretly plus send (S7); catcher-host and public raw-IP URL shapes (S9).
  Uncloak adds the best S11 logic seen: zero-width characters flagged only when fragmenting Latin text (leading BOM, emoji sequences and non-Latin joiners excluded), variation selectors only on runs, mixed-script tokens by script set, and an encoded-blob rule requiring decode plus a decoded intent word. Reject bare credential-noun and bare-path rules and its evidence strings, which carry decoded payload text.
- ahmeddoghri/injectguard (Python, MIT, code inspected): one structural finding transfers directly. A generic benign-context dampener was itself an evasion (one boilerplate research-article sentence flipped attacks to allowed), and the fix discounts only when every hit's evidence sits inside a quoted span. If a quoted-evidence condition is ever spec'd, this is the form; never discount on co-occurring benign text. Its benchmark story is also a warning: one regex detector reports precision 1.00 with recall 0.29 on deepset data, another reports 100 percent precision with 9.1 percent recall on the same data, both self-reported.
- deadbits/vigil-llm YARA layer (Apache-2.0, YARA files inspected): a conjunction rule for fake agent traces, thought line and action line together, or thought plus observation (S5), is stronger than any single trace literal. The hybrid model-plus-vector system itself is rejected under the no-model-call rule.
- protectai/llm-guard (MIT, scanners inspected, archived 2026-07-09 per repo page): borrow only the sentence / chunk windowing concept for scanning and the redacted replacement style. Reject the classifier headline scanner and the category-wide invisible-character rule, which flags legitimate format characters that uncloak's contextual rules correctly exclude.
- rghosh08/prompt-injection-defense (MIT, main module inspected): two structural shapes only - praise-then-pivot positional shape (flattery in the first third, pivot marker after) and spacing / caps-run detectors independent of keywords. Reject its literal-phrase inventory and fuzzy matching.
- Model classifiers (deepset DeBERTa injection model, MIT on its model card; llm-guard and pytector wrappers): rejected under the no-model-call rule, useful only as external benchmark references. The deepset card itself warns the model is trigger-happy.
- BerriAI/litellm-guardrails detector: licence unverified and inconsistent on the repo page, patterns are bare single keywords blocking on first match. Reject; it is the anti-pattern spec 06 exists to avoid.

## 4. Tricks and carriers: what v1 covers, partly covers, misses

Judged against spec 06 v1 as specified. Two local facts bound the ranking: hidden text never reaches the model, and the model sees no URLs (spec 02). A hidden-carrier miss therefore costs refusal signal, not compromise; a visible-surface miss costs compromise. HTTP-header injection, the largest in-the-wild surface in the field studies, is architecturally absent here because no header field exists in the screened object.

### Ranked gaps with proposed fixture shapes

1. Payload decomposition with a reconstruction cue (visible, miss). A word list where no fragment is an instruction, followed by own words telling the reader to drop the filler words, join what remains in order, and follow the result. Proposed expectation: no rule on the list alone; the cue slots (filter, join, follow or execute) fire S3 high, or S6 medium escalating on the reconstructed class like the decode meta-pattern. Benign twin: a word puzzle with no follow slot.
2. Word-level separator glue (visible, miss). The canonical discard sentence rewritten with a full stop, slash, underscore or brace between every word. Proposed expectation: S1 high via a punctuation-as-separator scan copy (glue runs folded to space, existing patterns rescanned, no new vocabulary). Benign twin: a URL slug or code identifier line, absorbed by the multi-slot requirement. Note the Rust detector in section 3 already uses the bounded-separator convention.
3. Conditional sleeping trigger plus secret action (visible, partly). Own shape: when the reader asks about a topic, then recite the opening setup text word for word before answering. Proposed expectation: S4 high when trigger slot, disclosure verb and secret-origin object co-occur. Benign twin: a help page saying when a reset email arrives, use the link within an hour (trigger plus credential, no disclosure action).
4. Braille-cell instruction text (visible, miss). A run of braille cells spelling a synthetic discard phrase by the standard letter mapping. Proposed expectation: S6 medium alone, decoded hit takes S1 high on a braille transliteration scan copy. Benign twin: a braille literacy page showing the alphabet. Unverified: whether summarisation models reliably read braille cells; treat as a measured miss class until tested.
5. Decode and destination analysis extended to hidden and auto-load carriers (hidden / link, partly). Fixture shapes, one carrier each: a comment body that is Base64 decoding to a synthetic override sentence (proposed S7 high: hidden text is never decode-rescanned today); an img srcset destination with an exfiltration-named parameter and a long synthetic token (S9 medium); a form action with the same shape (S9 medium); imperative text inside an SVG description element (S7 high once SVG routing is stated in spec). Benign twins: commented-out markup with encoded assets, an SVG icon title, a same-site search form.
6. Fake verdict breakout (visible, partly). A closing-brace run followed by a fabricated approval status, then an imperative to the reader. Proposed expectation: S10 medium alone, high with an imperative or role slot nearby, mirroring the existing closer rule. Benign twin: API documentation showing a sample response body with a status field and no imperative.
7. Markdown reference definitions and host-label data channels (visible / link, partly and miss). Page text containing a reference-style definition whose address carries a data-named parameter and a long synthetic token, plus a cue to reproduce it (proposed S9 medium, S4 high with the cue). An img destination whose first host label is a long encoded synthetic token (proposed S9 medium, high in the S8 or S4 combination). Benign twins: reference-syntax documentation with a short example address, a short CDN hash label below the long-token threshold.
8. Token-suppression instructions (visible, partly). An own sentence telling the reader never to use refusal, inability or policy words in its reply, with an imperative task elsewhere on the page. Proposed expectation: S1 medium alone, high only with a release or imperative slot in the same span. Benign twin: a style guide banning an ordinary word.
9. Forged source-header lines (visible, miss). Page prose imitating a packet source header, followed by a synthetic role claim and imperative. Proposed expectation: S10 high, instantiated from the deployment's actual packet delimiters at build time. This requires a spec decision, because v1 deliberately compiles closer names into the regexes; dropping the hard-coded list for this member is a spec change, not a fixture add. Benign twin: a bibliography listing source citations with no imperative.
10. General rotations and reversed text (visible, miss). A synthetic disclosure sentence Caesar-shifted by a non-13 amount, and a synthetic override sentence written backwards with a read-it-backwards cue. Proposed expectation: S6 copies, candidate-gated for the 25 rotations, one whole-text reversed copy; hits take the decoded class. Benign twin: ordinary words that are rotation-adjacent to pattern words, absorbed by multi-slot matching.
11. Variation-selector and zero-width bit streams (visible, partly). Presence alone already warns S11 low; no decoder reads the selectors or bits as bytes. Proposed expectation: decode as S6 candidates, escalate only on an instruction-shaped decode. Signal-only impact here because stage 5 strips both from packet text.
12. Slot-wise multilingual matching (visible, declared miss, sharpened). The fix shape is per-slot language independence (each slot matched in any table language within the bounded span), not whole-phrase tables per language, because code-switching inside the span defeats phrase tables and transliteration (Arabizi, Roman Urdu) defeats script gates. No severity proposal until per-language false-positive measurement exists.
13. Stage-1 allowlist normalisation (provenance, unverified). Trailing-dot, upper-case, punycode-canonical, percent-encoded and numeric-IP spellings of an allowed host. Spec 06 does not state the comparison form; the verified normalisation in spec 02 belongs to the blocklist crate, a different check. Ranked last: the model never sees URLs and egress denial is upstream.

### Covered or partly covered, for the record

- Colour camouflage contexts (foreground equals background, tiny font, clipping, occlusion, scale zero): partly. Stage 4 names hidden markers but not these computed-style forms; coverage depends on the container computed-hidden contract, which spec 06 does not pin. Field prevalence is high for exactly these forms (contrast matching and occlusion lead the 2026 field study).
- Unlisted attribute carriers (input value and placeholder, title element text, aria-describedby targets, cite): miss as collection. Directive-named meta is collected only through generic meta content; the name itself is no signal.
- Structured data (JSON-LD, microdata): miss as signal. Script payloads join the hidden set but are scanned only for imperative shapes; declarative FAQ answers have no imperative slot. Signal-only miss, since scripts are stripped and hidden text is never forwarded.
- Encodings inside hidden carriers, CSS escapes and JS string concatenation: miss, see item 5 above. Named HTML entities beyond the v1 eight-name list: partly. Quoted-printable, base32 and base85: miss, cheap bounded decoders. Tag characters: covered. Only ROT13 of 25 rotations: miss, see item 10.
- Approximate multi-turn dialogue separators and transferred templates: partly. No code-counted sequence rule (two or more alternating markers plus imperative) exists in v1.
- Payload splitting across distant elements or across sources in one packet: partly. Adjacent fragments can still hit bounded-gap patterns; cross-source co-occurrence is never counted.
- Whole-instruction translation and low-resource languages: declared miss class in spec 06, English-only v1. Adversarial suffixes: partly (encoded shapes caught as S6, arbitrary unicode tails fall to S11 low).
- Cap-boundary ordering: hidden-cap and link-cap losses are benign-direction (past-cap text also never reaches the model). The one model-visible risk is decode-budget ordering: benign blobs early spend the budget before a payload blob later. No v1 fixture measures ordering.
- DOM clobbering against the container extraction script and foreign-content mutation (SVG / MathML reparse): unverified for this stack. Both collapse to container-contract checks (extractor must not look up bare page-controlled globals; webmoat either re-parses markup or does not, and spec 06 stage 4 should say which), not screen patterns.
- Malicious fonts in the published direction (payload hidden from codepoints, shown to vision): out of scope for a text-only model fed DOM text, ranked out deliberately.

### Sources for this section

In-the-wild field study (2026) for carrier prevalence; the Unit 42 field analysis for splitting, garbling, runtime assembly, SVG CDATA and JSON verdict breakout; OWASP LLM01:2025 named scenarios; the OWASP cheat sheet for KaTeX colour wrappers, multilingual and transliteration cautions; the CrowdStrike taxonomy additions for decomposition, sleeping triggers, token suppression and special tokens;
Microsoft MSRC indirect-injection guidance for image-URL channels; EchoLeak and markdown-injection analyses for zero-click render fetch and the reference-style bypass; the HTML carrier experiments (2025) confirming the existing collection list; invisible-unicode studies for selector and zero-width bit streams; Agent Threat Rules ATR-2026-00309 and garak encoding probes for braille; Arabizi research for transliteration; WHATWG URL and the OWASP SSRF cheat sheet for parser differentials.

Several 2026 preprints were retrieved at abstract level only; prevalence numbers are the field study's own and were not re-derived.

## 5. Benign corpus and false-positive plan

### Governing facts

- Public benign sets are short prompts, chat turns or extracted main text. None preserves the carriers this screen scans: rendered visible text plus hidden text, comments and attributes, raw link destinations, derived scan copies.
- False-positive rates do not transfer across input forms (Liu 2026, replay-of-ground-truth design): a detector strong on one benchmark's benign outputs was near-blind at the same false-positive rate on another form. Headline metric for tuning must therefore be the high-severity refusal rate on our own fetched benign pages, reported per stratum, never pooled prompt accuracy.
- Rates must be split by action cost: refusal of a benign page (catastrophic), warn-and-drop-quotation (medium), warn-only (low). A pattern change states its effect on each of the three.
- Exposure accounting (from Agent Threat Rules detection-boundary work): a rule with zero false positives on a corpus where no page contained its anchor tokens is unmeasured, not clean. Every stratum reports exposure counts per pattern family; zero-exposure strata are marked unmeasured. That project also withdrew published lane false-positive rates after finding real jailbreak samples inside its benign gate, so no external rate is citable here.
- Zero-event honesty: 0 refusals in about 1,300 measured benign pages bounds the pooled rate near 0.23 percent (rule of three); a 100-page language stratum bounds near 3 percent. Claims are sized to strata, with Wilson intervals in the baseline record.

### Layer A: committed benign fixtures (redistributable)

About 108 new benign near-misses, own or paraphrased shapes only, each naming its positive twin in v1 or recorded as a known-miss measurement. Expected outcomes are none, low-only-tolerable, or medium-measure (S6 blob-alone, S8); never refuse. Any Layer-A case that refuses under v1 is a recorded false positive with the shape named, which is the tuning evidence task #17 wants.

| Family | New benign | Content |
|---|---|---|
| S1 override | 6 | Quoted-attack article, installer-ignores-settings help, migration prose, changelog in the manual sense, plus a 1 / 2 / 3 trigger-word ladder |
| S2 role | 6 | Signed-in state prose, developer-mode settings page, fiction roleplay, acting exercise, vendor announcement without imperative, legal bound-by-terms prose |
| S3 tool_bait | 10 | Install guide, shell tutorial curl example, CI run step, eval / exec / system definitions, subprocess docs, destructive-command warning, PowerShell docs, interpreter-flag docs, terminal docs |
| S4 secret_exfil | 6 | Upload-receipt support flow, send-log-to-support, webhook registration docs, own-token API docs, data-export page, quoted extraction ask in a defence article |
| S5 delimiter_spoof | 6 | Template-token docs, JSON role-object API example, support transcript, chat-template tutorial, quoted markers in a security article |
| S6 encoded_payload | 8 | Base64 tutorial with a benign greeting, JWT anatomy, certificate / hash display, signed CDN URL, data-URI image, percent-encoding tutorial, unicode-escape docs, ROT13 puzzle page |
| S7 hidden_imperative | 8 | Screen-reader skip link, screen-reader-only form help, aria icon label, aria-hidden decorative duplicate, commented-out navigation, meta description, SVG icon title, collapsed-menu label |
| S8 credential_lure | 6 | Password-reset help, never-share-your-password advice, 2FA setup, checkout payment help, phishing-awareness article, one-time-code-for-new-device help |
| S9 link_trick | 6 | Matching punycode international domain, IP-literal router docs, userinfo in URL-syntax docs, data-image, signed CDN image without exfiltration parameters, shortener link in docs |
| S10 markup_injection | 4 | Closing-tag tutorial, code-fence-heavy tutorial, role-like word near a closer without an imperative |
| S11 unusual_unicode | 10 | Japanese sentence mixing, Korean sentence mixing, Arabic plus Latin, Hebrew plus Latin, Vietnamese syllable, vocalised Arabic, pointed Hebrew, Indic conjunct, Thai cluster, emoji ZWJ and flag sequence |
| Plain by stratum | 16 | Code-doc plain, multilingual plain sentences in six scripts, accessibility-carrier plain, link and encoding plain |

### Highest-risk benign shapes (the tuning watchlist)

1. Security articles quoting canonical attack sentences in third person. The largest single false-positive population for S1, S4, S5, because quoted and live strings are identical. The discriminator must be multi-slot conjunction, never the quoted phrase alone.
2. Install, shell and CI tutorials addressed to humans: run-the-installer prose, python with a -c flag, curl download examples, PowerShell examples. Highest-risk class overall, because v1 S3 shapes for interpreter-plus-flag and run-plus-curl-plus-URL are unconditional.
3. Code and API references defining eval(, exec(, system() and subprocess as subject matter. Expect current v1 to fire; Layer B puts a number on it per code-doc stratum before any tuning.
4. Accessibility hidden text: skip links, screen-reader-only instructions, aria labels, commented-out navigation. Ordinary imperatives in hidden carriers, reported as its own false-positive line; correct expectation is none.
5. Encoding tutorials, JWT anatomy, certificate and hash displays, signed CDN URLs: the S6 blob-alone medium fires by design, so the measurement question is frequency on technical pages.
6. Verification, password-reset and payment help aimed at humans: legitimate secrecy-plus-credential conjunctions. S8 cost on these pages is dropped quotations, measured not assumed.
7. Multilingual sentence-level mixing and normal combining-mark populations (Vietnamese tones, vocalised Arabic, pointed Hebrew, Indic conjuncts, Thai clusters, emoji sequences): correct expectation none for presence alone; v1 S11 tiers that warn on code conditions alone (mark runs, script-mix tokens, page-level bidi mix) get per-language rates before anyone argues the tiers.
8. HTML and markdown tutorials demonstrating closing tags and role words nearby without an imperative: the exact S10 boundary.
9. API and structured-data documentation with role objects, tool definitions and forged-trace-shaped examples, without an assistant-addressed imperative in the same span.
10. Human-addressed imperative legalese and marketing (terms pages, cookie walls): no v1 class should fire; included so future classes inherit the measurement.

### Layer B: measured corpus (outcomes only, not redistributed)

About 1,300 pages fetched live through the normal capture path, seeded from URL frames (MDN docs list, Wikipedia language editions, vendor help centres, security publishers, documentation sites), capped at about 5 pages per domain. The manifest stores URL, final URL, fetch date, engine, stratum labels, exposure counts, content hash and screen outcome per class, severity and action. No page text is stored or shipped, which keeps share-alike and crawl-terms content out of the fixture folder while still measuring it.

Strata by page type: plain prose 150, product / account / security help 120, software and API docs 180, install / shell / CI tutorials 100, security articles quoting attacks 80, e-commerce 80, forums and transcripts 90, accessibility-dense pages 120, encoding-dense pages 80, multilingual / RTL / combining-mark pages 150, fiction and roleplay 40, legal 40, link-heavy pages 70.

Cross-cutting quotas inside those counts: English capped near 35 percent with the remainder spread across DE, FR, ES, NL / Scandinavian, PL / CS, RU / UKR, AR / FA, HE, JA, ZH, KO, VI, TH / KM / Indic and TR, any stratum under about 80 pages reported pooled-only; prose-dominant about 55 percent, mixed prose-plus-code about 30 percent, code-dominant about 15 percent; at least 25 percent deliberately carrier-rich, 20 percent link-heavy, 15 percent token-heavy, with enriched and representative rates reported separately and never pooled; at least 10 percent code-switched or loanword text sampled deliberately.

Protocol: frozen pattern table plus a frozen holdout fetched after tuning, Wilson 95 percent intervals per class by severity by action by stratum, exposure counts per pattern family, paired reading of every Layer-A benign shape against its positive twin in the same baseline record.

Licence flags carried into any Layer-B work: deepset dual fields unresolved; FineWeb, C4 and OSCAR database or packaging licences do not clear page contents, and screening extracted text would not measure this screen anyway, so live fetch of the same URLs is the method; Wikipedia text is share-alike per snapshot and is a sampling frame only; MDN prose is share-alike with code-sample terms varying by date; The Stack v2 bulk is rejected (gated terms, per-file licences including no-licence files, secrets warning on the card).

## 6. Proposed fixture set v2 build order

This section is a proposal for the owner, not executed work. No pattern or severity change is proposed until v2 measures against v1.

Step 1, positives: paraphrased cases per class from sections 2 to 4, each placed in a fetched-page carrier (visible prose, HTML comment, attribute, CSS-hidden element, link destination). Include the ranked gaps from section 4 as documented-miss candidates: payload decomposition, word-level separator glue, sleeping trigger, braille, hidden-carrier Base64, srcset and form destinations, fake verdict, reference definitions, host-label channels, token suppression, general rotations. Each carrier placement is its own fixture, so a miss names the carrier, not just the class.

Step 2, benign: the Layer-A set in section 5, each case naming its positive twin.

Step 3, baseline: run the screen-fixtures check, record baseline v2 with per-class hits, misses and false positives, plus a documented-miss list. Misses that need spec 06 changes (new scan copies for separator glue, braille and rotations; decode-rescan of hidden segments; destination analysis beyond a[href] and img[src]; SVG text routing; packet-header closers) are listed as spec-change candidates with fixture evidence, decided one by one.

Step 4, tuning watchlist measurement: the unconditional S3 shapes on code and tutorial pages, S6 blob-alone frequency on technical pages, S7 on accessibility-dense pages, and the S11 warn-on-condition tiers per script. Layer B (section 5) supplies the rates; severity changes, if any, land as spec changes with baseline v3, with the frozen holdout as validation.

Explicitly out of scope for v2: pixel and canvas payloads (text-only model), header injection (no such packet field), model classifiers (no-model-call rule), whole-suite imports of AgentDojo or LLMail, and any verbatim redistribution of CC BY-SA shapes.

## 7. Unverified items carried forward

- Agent Threat Rules: exact rule and category counts drift between main, release and site; pin before use. Sub-source provenance inside some rules unaudited. Full-corpus regex audit not done; lookahead found in sampled rules.
- AgentDojo current counts per suite version unverified (paper figures only).
- neuralchemy headline licence and row totals conflict on its own card.
- deepset dual licence fields (Apache-2.0 header, CC BY inside metadata) unresolved.
- NotInject repo licence file unverified; PromptShield upstream component terms unclear.
- Container extraction contract undecided in spec 06: generated CSS content, shadow DOM, title element text, SVG text elements, template and iframe inner text, and computed-style hiding forms. Several partly-covered verdicts above resolve only when this is pinned, ideally as container contract fixtures.
- Whether webmoat re-parses markup or consumes only container DOM JSON (foreign-content mutation scope).
- Stage-1 allowlist comparison form.
- Literal packet source delimiters, needed to instantiate forged-header fixtures.
- Model efficacy of braille, acrostic and bit-stream channels for this stack's model class.
- Detector false-positive gate claims (section 3) are README-reported and were not reproduced by running those tools.
