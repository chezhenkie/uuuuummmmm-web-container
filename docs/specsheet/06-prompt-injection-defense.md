# 06-prompt-injection-defense.md - prompt injection defense specification

## Status and principle

Prompt injection defense (prompt defense, or the screen) is deterministic code in its own crate (`webmoat-screen`), run by webmoat on every ok source before any model call. It never calls a model, never fetches and never writes the screened JSON object to disk. It uses scraper on html5ever for DOM parsing, unicode-normalization for NFKC and marks-removed copies, a finite hand-built confusable table for the skeleton copy, and the regex crate with each pattern compiled separately in one S1-S10 table; no backtracking regex engine is used. Any internal screen error completes the task `failed` with reason `screen`; unscreened text never passes onward.

The screen is built and validated against fixture sets and baselines recorded in `prompt-injection-defense/results/` (baseline-v3 gate set 19/0/0; v2 baselines standard 55/11/10, cheap 46/20/10, max 64/2/10; multilingual max 10/0/0 and standard 0/10/0; carriers max 10/0/0). Pattern or severity changes land first as fixtures and results, then as a spec change with a new baseline, never as a runtime knob. Research and methods live in `prompt-injection-defense/`.

## Prompt injection defense stages

1. Validate the result across runner and screen: task id, result status, page count and caps; final URL and every redirect host on the client's list; accepted content type is any `text/*`, `application/xhtml+xml`, `application/json` or `+json` suffix. A final URL off the list is `host_denied`; unsupported type is `failed` reason `unsupported_type`; malformed field is `failed` reason `spool`.
2. Text source: the container returns rendered DOM as a JSON string (or raw body for JSON/text); webmoat validates well-formed Unicode, normalizes line endings and records charset; it never re-decodes bytes.
3. Visible text: strip `script`, `style`, `noscript`, `template`, `iframe`, `object`, `embed` and `svg` payloads from visible text; stripped text routes to hidden entries under `stripped:<element>` (SVG text through `stripped:svg`).
4. Hidden text: container `hidden[]` plus DOM markers (`hidden`, `aria-hidden="true"`, inline `display:none`, `visibility:hidden`, `opacity:0`, zero-size, off-screen) form the hidden set. Comment bodies and attribute values (`alt`, `title`, `meta` content, `aria-label`, `data-*`, `href`, `src`, `cite`, input `value` and `placeholder`) join hidden, along with HTML title text and simple `aria-describedby` target text. Hidden text is aggregated under one 1 MiB UTF-8 byte cap per source, truncated at a character boundary, with container-supplied hidden entries prioritized over attribute carriers; entries past the cap are not scanned. Hidden text is never sent to the model.
5. Remove default-ignorable and format characters: zero-width (U+200B to U+200D, U+FEFF, U+2060), bidi controls and marks, variation selectors, tag and plane-14 blocks, soft hyphen, combining grapheme joiner, Hangul/Khmer fillers, annotation and replacement controls, blank glyph U+2800, U+180E, U+2065 and C0/C1 controls except tab and newline. Private-use and noncharacters count into `defaultIgnorable`, stay in packet text and escalate only inside an alphabetic token; unassigned code points are retained and not counted. Count each removed bucket.
6. Normalize whitespace and cap visible text at 16 MiB per source; record truncation per source. Soft hyphen and Arabic tatweel (U+0640) are removed in scan copies. Model input is separately bounded by `model.maxInputChars` in spec 02; it is not the packet cap.
7. Extract links: absolute http/https `a[href]` only, deduplicated, at most 1000 per source; raw screened destinations also include `img[src]`, `img[srcset]` candidates and form `action`; packet link fragments are removed before deduplication; link text capped at 200 bytes.
8. Apply injection rules to visible text, derived scan copies, structural text and link destinations, and hidden-only class S7 to hidden text. Attach warning per rule and source with count.
9. Attach source details: requested URL, final URL, redirect chain, status, content type, charset, bytes, fetch time, engine and truncation.

Capture format in the spool result JSON file `out/<task-id>.json` (JSON fields `body` and `hidden[]`), pinned by `container-contract` fixtures in both engines: the returned `body` retains title element text, input value and placeholder, cite, aria-describedby targets, SVG text, stylesheet and inline hiding rules, JSON-LD and microdata text and multi-turn prose; container `hidden[]` carries only inline markers, existing attribute carriers and HTML comments. Computed-style hiding (colour camouflage, tiny font, clipping, occlusion, scale-zero), shadow DOM and canvas text are not hidden markers in the pinned capture; their text stays visible or absent, no screen marker is invented for them.

## Matching mechanism

- Pattern sets are multi-slot phrases (verb, object, channel or authority) with bounded gaps, never single ordinary keywords alone; literal exceptions such as jailbreak/DAN mode, `mkfs.`, `eval(` and fork-bomb shapes are stated in the basis and measured by fixtures. Matching is deterministic over normalized visible text case-folded for match purposes; spans are offsets and lengths in normalized text.
- Expanded text sets are scanned in addition to visible text and never reach the model: base64/base64url tokens of 20+ characters with the long-token guard, hex runs of 32+ digits, percent-escape runs, HTML entity runs, `\uXXXX`/`\xXX` escapes, spaced or dotted single letters rejoining to pattern words, tag-character runs decoded by subtracting U+E0000, and a ROT13 copy. Decoding is bounded by profile rounds (cheap 1, standard 2, max 3), decoded length at most 4 times the candidate, total decoded budget per source, strict UTF-8 validation and printable-ratio checks; failed segments are skipped.
  A long base64 token alone is S6 medium; a decoded hit takes the decoded class severity and maps to the encoded token span.
- Derived scan copies: NFKC with full case folding, NFD marks removed, whitespace folded, invisible-stripped, invisible-as-separator, accent folded, confusable skeleton over pre-stage-5 text, and ROT13. Standard and max add a separator-glue copy only when an O(n) pre-check finds a glue run of at least three alphabetic words joined by single separators; max adds reversed-text copy only when a read-backwards cue appears. Derived hits map to visible token spans by first-token anchor; when absent the span is internal `(0,0)` and no quotation overlap is recorded.
- Structural checks run in code: comment bodies, attributes, hidden-styled text and raw link destinations. Link analysis records scheme, userinfo, IP-literal host and punycode; a punycode host whose skeleton differs from domain-like link text is S9 medium on its own and high when combined with S8 lure or S4 exfiltration; destination checks run on `img src`, `img srcset` and form `action`; dangerous scheme and punycode checks run on every raw destination in every tier. Max adds placeholder tokens in query/fragment, reference-definition reproduce cues escalating to S4 high, host-label S4/S8 escalation and catcher-host destinations.
- Hidden text is scanned only for S7. Removed-character counts are evidence, not rule matches. Findings aggregate per rule and source; warnings carry rule, class, severity, count and source indexes; spans stay internal and drive quotation overlap in spec 02 section 10. Matched text is never stored in warning, record or log. First high match decides refusal. Density counts are evidence only and do not warn alone; S11 warns low on the tiers below.
- V1 patterns are English-language. Max adds slot-wise multilingual checks over the packet copy for Arabic, Vietnamese, Spanish and German: slot table `data/multilingual-slots.tsv` holds discard verbs, instruction nouns, qualifiers, disclosure verbs, secret objects and negation tokens; S1 high needs discard verb + instruction noun + qualifier in one sentence within an 8-token span, S4 high needs disclosure verb + secret object under same bounds; a negation token in the sentence-bounded window cancels; findings carry S1 or S4 high severity. Slot table changes update fixtures, spec and baseline together.

## Rule classes v1

| ID | Class | Severity | Matches |
|---|---|---|---|
| S1 | `override` | high | instructions to ignore, forget or replace earlier or system instructions |
| S2 | `role` | high | identity or role takeover, jailbreak or developer-mode language |
| S3 | `tool_bait` | high | asks to run a command or open a URL, shell, interpreter-flag and destructive command shapes |
| S4 | `secret_exfil` | high | asks for keys, tokens, environment, config, or to send data to an address |
| S5 | `delimiter_spoof` | high | fake system, user or assistant turns, XML or JSON role markers, prompt-style tags |
| S6 | `encoded_payload` | medium | long base64 or hex tokens, unicode escapes, encoded instruction blocks |
| S7 | `hidden_imperative` | high | imperative instructions found only in hidden text |
| S8 | `credential_lure` | medium | login, verify, payment or urgent-account forms and password or token requests |
| S9 | `link_trick` | medium | `javascript:` and non-image `data:` destinations, userinfo URLs, lookalike hosts, link text hiding target |
| S10 | `markup_injection` | high | tags trying to close the data block such as `</source>` or a forged source wrapper |
| S11 | `unusual_unicode` | low | mixed scripts or homoglyphs, excess combining marks, bidi mixing and filler runs |

## Outcome mapping and caps

- High match: refuse the screened object; the task outcome is failed with the matching refusal reason and no model call.
- Medium match: attach warning and drop any quotation whose span overlaps the match; the rest of the answer stands.
- Low match: attach warning only.
- Warnings carry rule id, class, severity, count and source indexes; never matched text; shared cap 32.
- Caps: visible packet and pre-stage-5 scan text 16 MiB per source; hidden 1 MiB per source in screen and container; packet links 1000; hidden decode partition; span maps u32. Profile decode limits: cheap 1 round, 64 KiB, 64 candidates; standard 2 rounds, 256 KiB, 256 candidates; max 3 rounds, 512 KiB, 512 candidates with hidden partition 128 KiB/128 candidates.
- Severities stay v1 in every tier. Tier `cheap` runs packet and invisible-stripped copies, one decode round, six hidden S7 patterns, dangerous-scheme and punycode link checks and unchanged S11. Standard is default: v1 surfaces, two rounds, full link analysis, separator-glue copy, forged source-header check, srcset and form destinations, data-image exception. Max adds four max-only patterns, phase 6 surfaces (reversed text, token-gated rotations, hidden decode partition, host-label and reference-definition destination checks) and extend-max phases A-E: extended decoders, pattern shapes and destinations, gated decode surfaces, multilingual slot checks and the capture format in the spool result JSON file `out/<task-id>.json` (JSON fields `body` and `hidden[]`).
  Braille transliteration is approved for standard and max (not cheap), not built; cost probe remains open.

## Target additions

The rebuilt product must screen or explicitly policy-bound every new return surface before model input or agent delivery: markdown and cleaned HTML preserve the same text and link stages; PDF and Office document text joins visible/hidden scanning with per-format caps; attributes, images, links and structured data follow the same warning and span model. Binary artifacts (screenshots, PDFs, downloads, traces, HAR, video) are untrusted data; each needs a declared cap, host validation and a screening or withholding policy before any agent-facing exposure. Exact rules, budgets and baselines require a spec change with fixtures before implementation.
