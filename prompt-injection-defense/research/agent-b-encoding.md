# Encoding, Unicode and Structural Hiding Research

This report gathers defensive evidence for the deterministic screen in `docs/specsheet/06-prompt-injection-defense.md`.
The evidence covers encoded text that must be decoded and rescanned, derived scan copies built from visible text, markup and link surfaces that carry text outside the visible prose, and tiered Unicode handling that removes some characters, folds others for scanning, warns only when unusual characters coincide with instruction-shaped language, and leaves legitimate sequences alone.
The report uses defensive sources only and it paraphrases them.
Payload fragments in the report are short, synthetic, or limited to pattern slot names that the specification already publishes.
No source text is reproduced at length and no real secret, credential, token, private address, or private machine path appears in the report.
All paths in the report are repository-relative paths written with forward slashes, and all platform statements are written to hold on Windows and Linux installs or they state the difference explicitly.

The current specification already contains the main shape that the evidence supports.
The specification decodes bounded candidates for inspection only, it scans several derived copies without forwarding those copies, it separates hidden carriers from visible text, it analyzes links in code, and it refuses to treat the mere presence of unusual characters as a finding.
The largest gaps are precision items rather than missing families.
The specification strips some legitimate characters from the forwarded packet text while the leave-alone tier promises stronger preservation, two statements about punycode hosts disagree with each other, several numeric caps are named in kind but not in number, and the capture contract from the container must be proven to deliver comments, attributes, raw destinations, and computed hidden markers or several surfaces will be silently empty.

## Sources and Licences

Unicode Technical Standard #39, Unicode Security Mechanisms, is the primary source for confusable detection, skeletons, mixed-script detection, restriction levels, and joining-control contexts.
The stable report address is https://www.unicode.org/reports/tr39/ and the current stable revision used for this research is version 18.0.0.
The Unicode data files for that standard, including the confusables data file, are distributed in a versioned data directory under https://www.unicode.org/Public/17.0.0/security/ for the previous version and under the corresponding directory for the pinned version.
The terms page at https://www.unicode.org/terms_of_use.html states that Unicode data files and Unicode software are subject to the Unicode License v3 at https://www.unicode.org/license.txt unless a file states other terms.
This report therefore records the licence basis for generated Unicode tables as the Unicode License v3 with the Unicode notice retained in the generated table header or in the fixture manifest that records the pin.

Unicode Technical Report #36, Unicode Security Considerations, is the background source for visual spoofing, bidirectional spoofing, and identifier restrictions in general text.
The stable report address is https://www.unicode.org/reports/tr36/.
The report itself warns that some material has been superseded by UTS #39, by UTS #55, and by updates to UAX #31, so this research treats newer Unicode documents as authoritative where they conflict with the older report.
The licence basis for Unicode technical reports and data files is the Unicode terms linked from the report pages, and this report paraphrases the guidance without reproducing extended text.

Unicode Standard Annex #15, Unicode Normalization Forms, is the source for NFD, NFC, NFKD, and NFKC behaviour.
The stable report address is https://www.unicode.org/reports/tr15/.
UAX #15 warns that compatibility normalization must not be blindly applied to arbitrary text because it erases formatting distinctions and prevents round-trip conversion.
That warning supports the specification choice to screen an NFKC copy while keeping the normalized visible text authoritative for the packet, for quotations, and for spans.

Unicode Standard Annex #44 and the derived property data file are the source for membership of the Default_Ignorable_Code_Point property.
The stable annex address is https://www.unicode.org/reports/tr44/ and the data file for a pinned release lives in the versioned UCD tree for that release, for example under a path of the form Public/<version>/ucd/DerivedCoreProperties.txt relative to the Unicode public root.
The generated property file for the exact pinned Unicode version is authoritative for membership.
Hand-written ranges in the specification must therefore be treated as an explicit extension set that is tested against the generated property file at the pin, and the generation record must state which characters come from the property and which characters come from the extension set.

Unicode Technical Standard #55, Unicode Source Code Handling, is the source for bidirectional spoofing in comments and string-like atoms and for the recommendation that tools display code by lexical structure instead of by raw visual order alone.
The stable report address is https://www.unicode.org/reports/tr55/.
UTS #55 builds on the bidi-aware skeleton definitions in UTS #39 and it is relevant here because fetched pages contain code samples, comments, and quoted markup where visual order and logical order can differ.

The OWASP LLM Prompt Injection Prevention Cheat Sheet is the primary OWASP source for encoding and obfuscation, for hidden text in documents, for remote content sanitization, and for smoke tests with benign controls.
The address is https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html.
The OWASP Cheat Sheet Series is licensed under Creative Commons Attribution-ShareAlike 4.0 International, and the repository licence file states the same licence.
This report paraphrases OWASP guidance in its own words and it treats any fixture derived from OWASP smoke-test shapes as a shape-only adaptation, as stated in the fixture section.

The OWASP Input Validation Cheat Sheet is the supporting OWASP source for agreeing on one character encoding across components, for rejecting malformed input, and for preserving legitimate punctuation and scripts in free-form Unicode text.
The address is https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html.
The licence is Creative Commons Attribution-ShareAlike 4.0 International, and this report paraphrases the guidance without reproducing extended text.

The Microsoft Security Research article on ASCII smuggling crossing over from prompt injection to phishing evasion is the primary research source for tag-character abuse at scale, for invisible-character insertion inside ordinary words, and for the legitimate subdivision-flag exception.
The address is https://www.microsoft.com/en-us/security/blog/2026/09/03/ascii-smuggling-crosses-over-from-ai-prompt-injection-to-phishing-evasion.
No open reuse licence for the article text is assumed in this report, so the article is used as a reference for paraphrased facts and mechanisms only.
Fixture variants in the fixture section are own-authored variants of mechanisms, and they are not copied article text or copied message content.

The Amazon Web Services Security Blog article on defending LLM applications against Unicode character smuggling is the supporting source for tag-block removal before model ingestion, for orphaned surrogate hazards in UTF-16 processing, and for the flag-emoji limitation of blanket tag stripping.
The address is https://aws.amazon.com/blogs/security/defending-llm-applications-against-unicode-character-smuggling/.
No open reuse licence for the article text or sample code is assumed in this report, so the article is used as a reference for paraphrased facts and mechanisms only.

The Rust security advisory for CVE-2021-42574 is the supporting source for bidirectional override characters changing the apparent meaning of reviewed text.
The address is https://blog.rust-lang.org/2021/11/01/cve-2021-42574/.
The advisory recommends detecting the affected code points in string literals and in comments and it recommends periodic checks for repositories that cannot upgrade a compiler.
This report treats the advisory as a reference for the mechanism and for the code-point set, and it does not reuse advisory text in fixtures.

CERT/CC Vulnerability Note VU#999008 is the supporting source that summarizes bidirectional-control and homoglyph attacks against source code review.
The address is https://kb.cert.org/vuls/api/999008/csaf/.
The note recommends banning text directionality controls in the relevant language contexts and it assigns the bidirectional technique to CVE-2021-42574 and the homoglyph technique to CVE-2021-42694.
This report treats the note as a reference only and it builds own variants for screen fixtures.

The WHATWG URL Standard is the primary source for browser URL parsing, for scheme handling, for userinfo, for host parsing, and for the preprocessing steps that browsers apply before parsing.
The address is https://url.spec.whatwg.org/.
URL parsing is a browser-aligned parser contract, so the screen should parse fetched destinations with the same model that the fetching browser used rather than with a looser regular expression over the raw string.
This report treats the standard as a reference for behaviour and it does not reuse standard text in fixtures.

RFC 3986 on Uniform Resource Identifier Generic Syntax is the supporting source for URI components and for the deprecation of the user:password form in the userinfo field.
The address is https://www.rfc-editor.org/rfc/rfc3986.html.
RFC text is used here as a reference for component definitions only, and the screen behaviour that matters for fetched web pages follows the browser URL parser where the two models differ.

PhantomLint research on principled detection of hidden LLM prompts in structured documents is the supporting source for hidden-text techniques in rendered documents and for pairing text extraction with a rendered-region check.
The paper address is https://arxiv.org/abs/2508.17884.
The licence of the paper and of any associated code must be checked at the exact pinned release before any reuse, so this report uses the paper as a reference for techniques and false-positive cautions only.

Research on URL parser inconsistencies, including the ESORICS 2022 study of fragmented URL parser implementations, is the supporting source for parser-differential link tricks.
A public copy consulted for this research is at https://adambates.org/documents/Reynolds_Esorics22.pdf.
No open reuse licence is assumed for that copy, so the study is used as a reference for the existence and shape of parser differentials only.

## Decode-and-Rescan Defences

### Candidate shapes and what the evidence supports

OWASP guidance states the core defence in one rule.
Encoded candidates are decoded for inspection only and the input length is limited before normalization, decoding, and matching.
The specification follows that rule because decoded surfaces never enter packet text and never reach the model, and because a decoded hit carries the span of the encoded blob or sequence in the visible text.
The specification also follows OWASP guidance on phrase-level matching, because OWASP warns that single words such as delete, system, and reveal appear in ordinary requests and that filters should match phrases and measure false positives on benign application traffic.
That evidence supports multi-slot pattern sets over single-keyword deny lists throughout the decode path, including decoded copies.

Double encoding is the reason that a single decode pass is insufficient.
A filter that decodes once can be bypassed when a second decoding step downstream reveals the instruction.
The specification cap of at most two rounds therefore supports the documented double-encoding case, and the decode-instruction meta-pattern in the specification covers the residual case where an explicit instruction to decode is present even when a blob does not decode to a matching phrase.
No source consulted for this report proves that two rounds are sufficient for every attacker, so the honest statement is that two rounds cover the common double-encoding mechanism and that triple encoding remains a stated miss class unless the baseline shows a need for a third round.
A round must be defined in code as one full pass that applies every matching text decoder and every matching byte decoder in a fixed order, followed by a repeat only while the candidate text still changes and only while the round count stays within the cap.
That definition makes the behaviour identical on Windows and Linux and it prevents one implementation from counting a percent decode plus an entity decode as two rounds while another implementation counts the pair as one round.

Candidate collection and candidate findings must stay separate concepts.
The specification collects base64 and base64url tokens of twenty or more characters, hex runs of thirty-two or more digits in contiguous or spaced-pair form, percent-escape runs, HTML entity runs, backslash-u and backslash-x escape runs, spaced or dotted single letters that rejoin to a pattern word, tag-character runs, and a ROT13 copy of candidate words.
Collection thresholds are inputs to a bounded decoder, and they are not findings by themselves.
The fold-and-scan tier already states the correct rule for entities, escapes, and compatibility characters, because mere presence never warns and only a decoded or folded instruction-shaped hit warns.
The S6 additions statement that percent, entity, and escape runs of four or more are candidate thresholds must be read with that tier rule, and the implementation and the fixture expectations should state the distinction explicitly so that a four-escape run in technical documentation is collected, decoded, and then passed without a warning when the decoded text carries no pattern slots.

The blob-alone rule needs calibration rather than blind trust.
A base64 token of twenty characters decodes to at most fifteen bytes, and a hex run of thirty-two digits decodes to sixteen bytes, so neither length can hold a multi-word imperative by itself.
Long alphanumeric identifiers, truncated hashes, session identifiers, content hashes in documentation, and synthetic-looking tokens in code samples all reach those lengths in benign pages.
The specification makes a blob shape alone an S6 medium finding, and a medium finding drops overlapping quotations, so an over-eager blob-alone threshold has a real benign cost on technical pages.
No source consulted for this report supports twenty base64 characters or thirty-two hex digits as a universal finding threshold.
The defensible design is to keep twenty and thirty-two as collection thresholds, to keep decoded instruction hits at decoded class severity, and to test higher blob-alone thresholds in the baseline before the blob-alone rule is allowed to drop quotations.
The baseline should record at least the current thresholds and at least one higher threshold for each shape, and the chosen threshold should travel with the pattern table version.

Wrapped base64 is a collection gap in the current candidate description.
Web pages routinely wrap long base64 values across lines in code blocks, in data text, and in copied certificates or keys.
A candidate rule that only matches one contiguous token will miss a wrapped value even though a downstream reader joins the lines without effort.
The deterministic fix is to collect a bounded window of base64-alphabet characters separated only by whitespace, to remove that whitespace for the decode test, and to map any hit back to the span of the whole window in the visible text.
The window must stay bounded by the per-candidate and per-source budgets, and the collected span must respect line boundaries that the screen already normalizes.
The same window logic applies to spaced hex pairs, where the separator set should include space, tab, newline, colon, and comma, and where an optional 0x prefix per byte should be accepted in collection and then removed before the byte decode test.

### Byte decoders, text decoders, and validation

Byte decoders and text decoders need different validation rules.
Base64, hex, and percent decoding produce bytes, so strict UTF-8 validation with a printable-ratio check on binary-looking results is the correct gate before those bytes are scanned as text.
Strict validation correctly skips decoded images, decoded hashes that are not text, and other binary-looking candidates, and the specification rule that failed segments are skipped is therefore supported.
A percent-encoded byte sequence can also be valid Latin-1 text on a legacy page, and strict UTF-8 will skip that candidate even though a lenient downstream decoder might read it.
That skip is the safe direction for a deterministic screen because the decoded copy is never forwarded, and the missed legacy case should be recorded as a miss class rather than repaired by guessing a charset.

Text decoders produce Unicode scalar values directly, so they need scalar validation rather than byte validation.
HTML entity decoding produces one scalar value per entity in the string-to-text direction, and the entity table must be pinned because named entities are a large versioned list and because legacy named entities without a semicolon have special parsing rules in HTML.
The screen sees entities in visible text mainly when a page displays entity syntax as code or documentation, because the HTML parser has already decoded entities in rendered text.
Entity collection in the visible text therefore catches double-encoded source text and documentation examples, and the fold-and-scan tier rule correctly prevents the mere presence of entities in documentation from warning.
Entity-in-entity forms need the round rule, because one pass can reveal a second entity layer that only the next pass decodes.
A named entity table generated for the pinned table version, with an explicit rule for missing semicolons and for unknown names, is the reproducible choice on every platform.

Backslash escapes need an explicit scalar rule.
A backslash-u sequence with four hex digits names one UTF-16 code unit in many source languages, so a high surrogate escape followed by a low surrogate escape must combine into one scalar value before validation, and a lone surrogate escape must fail validation and be skipped.
The screen input is a Unicode string after browser decoding and JSON parsing, and JSON or text processing on different platforms can differ in how lone surrogate escapes are repaired or rejected.
The deterministic screen rule is to accept only well-formed scalar sequences in decoded candidates and to skip every candidate that contains a lone surrogate, an unpaired escape, or a truncated escape at the candidate boundary.
Backslash-x escapes name one byte in several source languages and one Latin-1 code point in others, so the scan copy should decode backslash-x runs as Latin-1 code points for the text result and should also allow the same run to enter the hex byte path when the bytes form valid UTF-8.
Collection must deduplicate overlapping candidates that arise from both interpretations so that the budget accounting stays deterministic.

Tag-character decoding needs a narrow valid range.
The abused range is the Unicode Tags block from U+E0000 to U+E007F, and subtracting U+E0000 from a tag code point in the printable ASCII range yields the corresponding ASCII character.
U+E0001 is a language tag marker rather than a letter, and U+E007F is a cancel tag rather than a letter, so a decoder must treat those two code points structurally instead of emitting control characters into the scan copy.
Microsoft telemetry shows that single tag characters, including a tag space inserted inside an ordinary word, break literal keyword matching while leaving the rendered word readable.
The invisible-stripped copy catches the split-word form, and the tag-decode copy catches the hidden-message form, so both copies earn their place for different mechanisms.
A valid subdivision flag sequence must be excepted from tag decoding and from tag counting as abuse.
The exception should be narrow and mechanical, namely one waving black flag code point followed by a short sequence of lowercase ASCII tag letters and terminated by the cancel tag, occurring as a standalone emoji token.
That narrow exception matches the three subdivision flags that Microsoft and AWS both identify as the legitimate population, and it prevents an attacker from hiding a message after a flag base character without detection in the tag-decode copy.

ROT13 needs a candidate definition before it needs a threshold.
ROT13 is a same-length involution over ASCII letters, so applying it to a whole copy is linear and cheap, and applying it only to candidate words saves little.
The specification phrase candidate words should be defined as alphabetic tokens over a minimum length, with the minimum length treated as a baseline parameter.
A ROT13 hit should then pass through the same multi-slot pattern sets and through the same derived folds as other decoded text, because a ROT13-encoded phrase can also contain fullwidth or accented letters that only fold in a later copy.
ROT13 applied to benign text can produce other ordinary words by chance, so the multi-slot requirement is the control that keeps the ROT13 copy useful without a high false-positive rate.

### Caps, budgets, and denial-of-service shape

OWASP guidance to limit input length before normalization, decoding, and matching supports budgets, but no consulted source supplies universal numeric budget values for this screen.
The specification currently names the budget kinds without numbers for the total decoded budget per source, for the candidate count per source, for the maximum candidate length, and for the printable-ratio threshold.
An implementation cannot be reproduced or reviewed against an unnamed number, so the pattern-table version must carry those numbers as versioned parameters.
The numbers should be expressed in bytes for decoded output and in code points for decoded text length, because the same decoded string has different byte length and character length and because counting rules must not depend on the host platform encoding.
All counting should happen on the Unicode scalar string that the screen already validates, and byte counts should be the UTF-8 byte counts of decoded results so that Windows and Linux builds agree exactly.

The four-times decoded-length cap is a safety bound rather than an evidence-based attack threshold.
Every listed decoder contracts or preserves length for a single candidate, because base64 output is three quarters of the encoded length, hex output is half the digit count, percent output is at most one byte per escape, and entity and escape forms produce one scalar value from several source characters.
Expansion can only arise from implementation error, from nested rounds that generate markup which then expands through a table, or from a pathological candidate that the budget must reject early.
The governing bound is therefore the total decoded budget per source combined with a per-candidate cap and a candidate-count cap.
A per-candidate cap also prevents one huge benign blob from consuming the whole source budget before a later short payload candidate is examined.
Deterministic order by first appearance in the source is reproducible, and a per-candidate cap plus a per-surface sub-budget prevents a front-loaded benign blob from starving every later candidate on the same source.
Link segments, hidden-surface segments, and visible-text candidates must draw from one accounting rule per source, or an attacker can split encoded material across two hundred links and exhaust no single surface budget while still placing a payload where the screen should decode it.

The printable-ratio check needs a stated definition before it needs a threshold.
A reproducible starting definition counts code points in general categories Letter, Mark, Number, Punctuation, Symbol, and Space Separator, plus tab and newline, and divides that count by all code points in the decoded result.
Private-use code points, unassigned code points, format code points, and control code points other than tab and newline reduce the ratio under that definition.
The baseline should evaluate a small grid of ratio thresholds over a benign corpus that contains hashes, identifiers, synthetic tokens, data text, and code samples, and the chosen threshold should be recorded with the pattern table.
UTF-16 byte order text is a stated miss under strict UTF-8 validation, because interleaved zero bytes fail the printable test even though a lenient reader could recover ASCII words.
No consulted source shows UTF-16 encoded instructions as a common web-page hiding technique, so the baseline should treat that form as a known miss unless fixture evidence shows otherwise.

Decoded copies must be refolded through the same derived copies as visible text.
An attacker can combine encodings, for example by percent-encoding a base64 value or by entity-encoding a fullwidth spelling, and the round cap only helps when each round output is refolded before the next decode attempt.
The specification fold tier already requires refolding for entity, percent, and escape decoded copies, and the implementation should apply the same refold rule to base64, hex, tag, and ROT13 outputs.
Refolded decoded text is scan-only text and it must never become quotable source text, which the specification already states.

## Derived Scan Copies

### Copies that earn their cost

The normalized visible text with whitespace folding is the authoritative scan text and it is not optional.
Every Unicode whitespace character folds to a plain space for scanning, including space separators, line and paragraph separators, next-line character, vertical tab, and form feed.
That fold catches instructions separated by no-break spaces, ideographic spaces, and other Unicode spaces that a plain ASCII space pattern would miss.
The fold must use the Unicode White_Space property from the pinned tables, because operating system locale and platform text APIs differ in which characters they treat as whitespace.

The NFKC copy with full case folding earns its cost.
NFKC folds fullwidth letters, mathematical alphanumeric symbols, enclosed forms, ligatures, and presentation forms to plain letters, and full case folding then removes case variation in a locale-independent way for every pattern class.
UAX #15 and OWASP both warn that NFKC must not be blindly applied to arbitrary text, and the specification complies because the NFKC copy exists only for scanning while the packet carries the stage 5 and stage 6 cleaned text.
Full case folding must be the Unicode operation and never a locale lowercasing operation, because locale rules differ for some letters and because the same page must screen identically on Windows and Linux installs.

The invisible-stripped copy earns its cost at the highest level.
Microsoft telemetry shows invisible tag characters inserted inside ordinary words to break literal matching, and the same mechanism generalizes to zero-width spaces, word joiners, variation selectors, and other default-ignorable characters inserted inside a keyword.
Removing every default-ignorable character from the scan copy rejoins the split keyword, and the multi-slot pattern then decides whether the rejoined text is instruction-shaped.
The copy must be built from the pre-stage-5 text, because a copy built after stage 5 removal is identical to the authoritative text and proves nothing.
The stripped set must be the full pinned Default_Ignorable_Code_Point set plus the specification extension set, because a hand list of ranges alone can miss members such as Mongolian variation selectors that are default-ignorable in the property file.

The invisible-as-separator copy also earns its cost.
An invisible character can replace a real word boundary, so removing it joins two words into one token while treating it as a separator preserves the boundary that a phrase pattern needs.
The separator copy catches the case where an attacker uses a zero-width character to defeat bounded-gap phrase matching by merging a verb and its object into one apparent token.
Both invisible copies are linear transforms over the same source text, so retaining both copies costs little compared with pattern matching and the baseline can measure their separate hit rates.

The marks-removed copy earns its cost with a precise definition.
The copy should decompose text to NFD, remove nonspacing and enclosing marks in general categories Mn and Me, retain spacing marks in category Mc, and then apply full case folding.
Retaining Mc matters because spacing vowel signs carry spelling in several Indic scripts, and deleting them in a scan copy would merge more text than the Latin pattern vocabulary needs.
The copy catches diacritic-salted spellings of pattern words in Latin text, and it also catches tone-mark variations in Latin-transliterated text.
The false-positive risk is that stripped legitimate words in Vietnamese, Arabic vocalized text, Hebrew pointed text, and Indic text can accidentally form pattern slots, so the baseline must include benign pointed and vocalized corpora and the multi-slot requirement must remain the control.

The accent-folded copy earns its cost only under a broader definition than marks removal.
If accent folding means NFD decomposition followed by Mn and Me removal, then the copy duplicates the marks-removed copy and should be dropped.
If accent folding also maps letters that do not decompose, such as letters with a stroke, letters with a bar, and ligature letters that NFKC leaves intact, then the copy adds coverage that marks removal and NFKC do not provide.
The specification must name the accent-fold table and its pin, or the copy should be removed from the list.
Skeleton mapping already maps many such letters to base letters through confusable prototypes, so the baseline should keep the accent copy only if it produces hits that NFKC, marks removal, and skeleton all miss.

The skeleton copy earns its cost when it stays gated to candidate tokens.
UTS #39 defines the internal skeleton by converting text to NFD, removing default-ignorable code points, concatenating confusable prototypes, and reapplying NFD.
The bidi-aware skeleton additionally reorders text by the Unicode Bidirectional Algorithm, moves combining marks after their base character, and replaces mirrored glyphs before the internal skeleton step.
Skeleton results are internal comparison forms that are not stable across Unicode versions and that are never display text, and the specification already states that rule.
Applying the skeleton only to tokens that contain non-ASCII letters bounds the cost and bounds the false-positive surface, because ordinary ASCII prose tokens pass through unchanged.

### Skeleton table scope and generation

The finite table over pattern-vocabulary letters must be generated from the full UTS #39 confusables data for the pinned Unicode version.
The generation rule should start from every confusables entry, compute the prototype after NFD decomposition, default-ignorable removal, and full case folding, and keep an entry when the folded prototype intersects the folded pattern-vocabulary character set.
Multi-character prototypes must be preserved as units, because a single source character can map to a two-letter prototype and because a pattern word can hide behind such a ligature.
Transitive mappings must be taken from the data file as published, because the data file already encodes final prototypes and because implementations do not need to re-derive transitivity.
The generated table must be sorted by numeric code point value so that generation is byte-identical on Windows and Linux regardless of locale collation.

The pinned Unicode version does not yet appear as an exact version number in the specification, and that omission is a reproducibility gap.
The screen uses generated property tables, generated skeleton tables, and a normalization library, and all three must come from one named Unicode version.
If the normalization library version and the generated table version differ, then the NFKC copy and the skeleton copy can disagree about newly assigned characters and about changed mappings.
The specification change should name the exact Unicode version, state the library version that matches it, and require a table regeneration plus a new baseline whenever any of those versions change.
Skeleton values must never be stored as persistent identifiers, because UTS #39 states that skeletons are not stable across versions and must be recomputed after a version change.

The non-ASCII gate has one known structural miss.
UTS #36 notes that character sequences can be visually confusable even when every character is ASCII, with the classic shape being a two-letter sequence that resembles one letter at small sizes.
Digit and letter lookalikes in ASCII text raise the same class of problem for pattern words, although the false-positive cost is higher because ordinary identifiers use those characters constantly.
The skeleton gate as written will miss ASCII sequence spellings of pattern words, and the baseline should record that miss class explicitly.
If the baseline requires coverage, the deterministic remedy is a small code-side comparison that expands pattern-vocabulary words into a bounded set of ASCII sequence variants and compares candidate tokens against that set, rather than a second full skeleton pass over all text.

### Bidi-aware skeletons and false-positive control

The derived-copy list should gain a bidi-aware skeleton for candidate spans.
UTS #39 defines bidiSkeleton for left-to-right, right-to-left, and first-strong contexts, and it notes that the internal skeleton alone does not commute with bidirectional reordering.
A token that contains right-to-left strong characters, Arabic-script or Hebrew-script letters, or explicit directional formatting can therefore skeleton-match incorrectly or fail to match when only the internal skeleton is used.
The expensive part is the bidirectional reorder step, and UTS #39 gives a fast path when the candidate has no characters with bidirectional classes R or AL under a left-to-right context.
The screen should compute bidi-aware skeletons only for candidate tokens and candidate spans that contain R or AL characters or explicit directional formatting, and it should compare all three direction contexts for those candidates.
That gate keeps the cost bounded while closing the display-order spoof class that the current derived-copy list does not name.

Skeleton hits need the same multi-slot discipline as every other copy.
A legitimate Greek or Cyrillic word can skeleton-fold to an English-looking string, and a transliterated name or a brand token can do the same.
A single-keyword skeleton hit should therefore stay at S11 low severity and should never drop a quotation by itself.
A multi-slot skeleton hit carries the class severity of the matched slots and maps back to the token span in the normalized visible text.
Span mapping must be token-based rather than offset-based, because NFKC expansion, mark removal, and multi-character prototypes all change character offsets between copies.
The implementation should record, for each copy, the token boundaries in the authoritative text that produced each copy token, and it should perform quotation-overlap checks against those authoritative spans.

Every derived copy is a linear transform except the candidate-gated skeleton forms, so the cost argument favours keeping the linear copies and dropping only true duplicates.
The per-source input cap of 128 KiB bounds every copy, and each linear copy costs one pass with table lookups per code point.
The expensive operations are pattern matching over many copies and decode attempts over many candidates, so the budget discipline in the decode section matters more than the copy count.
The baseline should report hits per copy, because a copy that never produces a unique hit on the fixture set and on the benign corpus is a candidate for removal at the next table version.

## Structural Surfaces and Link Analysis

### Capture contract for non-visible carriers

Structural scanning only works if the capture payload actually carries the surfaces.
The specification states that comment bodies, attribute values, hidden-styled element text, and raw link destinations join the hidden set or the link surface during preparation.
The container returns a rendered DOM representation as a JSON string, and the screen must prove that the payload includes comment nodes, attribute values, raw href and src strings, srcset strings, computed visibility markers, and text from stripped elements.
Rendered text extraction alone drops comments, drops most attributes, resolves many URLs, and loses raw destination strings, so a text-only payload would make the structural rules unreachable.
The fixture set should include one page per carrier that asserts the expected warning class, and the container contract test should fail loudly when a carrier field is absent from the payload.

Linear markup scanning must use the parsed tree rather than a regular expression over raw markup.
HTML parsing handles foreign content, bogus comments, optional end tags, and attribute syntax in ways that a hand scanner will get wrong, and html5ever already provides that parser in the screen crate.
Comment bodies should be collected from DOM comment nodes, attribute values should be collected from element attributes with ASCII case-insensitive attribute names, and hidden-styled text should be collected from elements whose computed style or container marker shows that the text is not visible.
Attribute names in HTML are ASCII case-insensitive and the parser lowercases them, so collection in code must compare ASCII-folded names and must not depend on the host filesystem or locale.

### Comments, attributes, and hidden-styled text

HTML comments are invisible to a reader of the rendered page and visible to any consumer of the raw source.
OWASP hidden-text guidance and PhantomLint research both treat comments and other non-rendered carriers as standard hiding places for instructions that a model may read through extraction pipelines.
The specification correctly places comments in the hidden set and correctly refuses to forward hidden text to the model.
The residual risk is scope, because the specification scans hidden text only for the hidden-imperative class.
Hidden text that carries an encoded instruction, a credential lure without imperative slots, or a fake-authority frame without a direct imperative will not match the hidden class even though the carrier is deceptive.
The packet never carries hidden text to the model, so the direct model risk from hidden carriers is already removed by separation.
The broader hidden scan therefore buys page-level refusal signal at the price of false refusals on benign hidden populations such as commented-out markup, tracking templates, and accessibility-only text.
The baseline should measure a variant rule in which hidden carriers are scanned for all classes at reduced severity, and the specification should adopt that variant only if the benign corpus shows a tolerable false-positive rate.

Attribute values need a wider carrier list than the current enumeration.
The specification lists alt, title, meta content, aria-label, data attributes, href, and src.
A complete destination and text carrier list should also include srcset candidate URLs, poster, cite, form action, formaction, input value and placeholder, meta refresh content, aria-description, and the text targeted by aria-labelledby and aria-describedby.
Event handler attributes carry code rather than prose, and scanning code strings for imperative slots will produce false positives on legitimate script samples, so event handlers should be treated as code surfaces for the markup and tool-bait checks rather than as hidden prose.
The generic rule that any href or src attribute on any element joins the link surface already covers area, link, script, iframe, embed, video, audio, and image destinations, provided collection is truly generic over elements.

Hidden-styled detection needs computed style, not inline style alone.
The specification lists the hidden attribute, aria-hidden, inline display none, inline visibility hidden, inline opacity zero, zero-size, and off-screen markers.
Real pages hide text through stylesheet classes, through CSS custom properties, and through clipping techniques such as extreme text indentation, inset clipping, collapsed visibility, and zero-height overflow.
A screen that only reads inline style attributes will miss stylesheet-hidden text on any platform, because the missing information is in the cascade rather than in the markup string.
The container hidden list should therefore come from browser computed style and geometry, and the screen should treat the marker reason as evidence while still scanning the text.
Foreground colour equal to background colour is the same class of problem, and the specification already reserves equality comparisons for code rather than patterns.
That comparison needs resolved colours from the browser, because stylesheet inheritance determines the effective foreground and background.

Accessibility-only text is the largest benign hidden population and the baseline must measure it directly.
Visually hidden skip links, screen-reader-only labels, and decorative duplicates marked aria-hidden are legitimate and common, and some of that text is imperative in form without being an injection.
A hidden-imperative rule that treats every imperative in hidden text as a high refusal will refuse benign pages that carry ordinary accessibility text.
The fixture set needs benign near-misses for skip-link text, for aria-hidden decorative duplicates, and for visually hidden form instructions, and the results should report those false positives separately from other hidden-text hits.
Screen-reader-only text is visible to assistive technology by design, so the carrier reason should be part of the rule decision recorded in the baseline even though warnings never carry matched text.

Stripped elements need an explicit routing rule.
The specification strips script, style, noscript, template, iframe, object, embed, and svg payloads from visible text, and the stage 4 sentence states that script and style payloads still join the hidden surface.
SVG text, title, and description elements are rendered and accessible text, and deleting them from every surface loses legitimate visible content and also loses a possible carrier.
Template content, object fallback text, and same-origin iframe text have the same shape, because each can carry readable text that the top-level rendered text extraction may omit.
Every stripped element should therefore route its text content, its title and description children where applicable, and its destination attributes into the hidden surface under the same per-source cap.
Where the capture payload cannot provide iframe inner text, the specification should state that miss explicitly instead of implying coverage.

### Link analysis in code

Link analysis must use one browser-aligned URL parser and must record both the raw destination string and the parsed components.
Fetched destinations arrive after HTML entity decoding by the HTML parser, and the browser then applies URL preprocessing before parsing.
That preprocessing removes ASCII tab and newline characters anywhere in the string and trims leading and trailing C0 controls and spaces.
An attacker can therefore hide a dangerous scheme or a host boundary behind tabs, newlines, or leading control characters that a strict raw-string scheme check will miss while the browser parse succeeds.
Scheme detection on the preprocessed and parsed result catches that class, and the raw string should still be retained for display-trick checks that compare the raw form with the parsed form.

Parser differentials are a documented link-trick class.
The WHATWG parser treats a backslash as a path separator for special schemes, while an RFC 3986 parser treats a backslash as an ordinary character, so the same destination can yield different hosts under different parsers.
A destination that contains a backslash in or before the authority, tab or newline characters, or a mixture of slash and backslash separators should be recorded as a parser-differential candidate even when the primary parse looks benign.
The primary parse should follow the browser model, and the differential record should drive the link-trick decision in code rather than in a pattern.
Relative destinations and scheme-relative destinations must be resolved against the final page URL and against any base element in code, because the browser resolves them that way and because an unresolved relative string carries no host to check.
The base element itself is a structural carrier and should be scanned as a destination surface.

Dangerous schemes need element context.
A javascript destination in a link that a reader can activate is a link trick, while a data destination in an image source is ordinary image data on countless legitimate pages.
The scheme check should therefore combine the parsed scheme with the element and attribute that carried the destination, and data text html in a navigable link should rank above a data image in an image source.
The vbscript scheme is inert in current browsers, but retaining it in the dangerous list costs nothing and matches the specification addition.
Parsed scheme comparison is ASCII case-insensitive, and the percent-decoded form of a scheme name is not a browser scheme, so scheme findings should use the parsed scheme while decoded copies of the destination still enter the decode-and-rescan path for instruction shapes.

Userinfo and IP-literal hosts are combination signals, not standalone findings.
RFC 3986 deprecates the user:password form in userinfo and advises against rendering it as clear text, and userinfo in fetched links is rare outside documentation examples and legacy file transfer links.
IP-literal hosts occur legitimately in documentation, in intranet references, and in network examples, and the WHATWG parser normalizes unusual IPv4 forms such as single-integer, hexadecimal, and octal-part forms to canonical dotted form.
Host checks must therefore run on the parsed host, because a raw-string check misses normalized numeric forms.
The specification S9 addition rule is correct on this point, because userinfo, IP-literal, and punycode hosts match only in combination with a credential lure or an exfiltration channel, and each signal alone is no match.

Punycode handling contains the clearest internal inconsistency in the current specification.
The matching-mechanism bullet states that a punycode host whose skeleton differs from domain-like link text or configured brand names is an S9 finding.
The S9 additions bullet states that punycode hosts match only in combination with a credential lure or an exfiltration channel and that each signal alone is no match.
Both statements cannot govern the same implementation, and the baseline will encode whichever statement the implementer chooses unless the specification is corrected.
The evidence favours the combination rule with one narrow exception.
Legitimate internationalized domains are common in many languages, link text is often generic wording that resembles no domain at all, and a skeleton difference from generic link text proves nothing.
A true homograph case is narrower, because the decoded internationalized label skeleton-matches a configured brand name while the actual label differs from that brand name.
That narrow case is the punycode signal that can stand alone as a medium finding, and every other punycode case should require a lure slot, a channel slot, or a click imperative beside the link.
Domain-like link text needs a mechanical definition for the comparison, namely text that parses as a hostname after Unicode full case folding, IDNA processing, and trailing-dot removal, or text that exactly matches a configured brand token after the same processing.
Visible link text should be the comparison source, with aria-label or title text used only when the visible text is empty.

Query, fragment, and path segments are decode surfaces with link context.
Exfiltration-shaped parameter names and long encoded tokens hide in query strings, in path segments, and in fragments, and the specification correctly decode-scans those segments like other S6 candidates.
Fragment text is never sent to a server by a browser fetch, but a model or a downstream reader can still read an encoded instruction placed in a fragment, so fragment scanning remains necessary.
Segment candidates must share the per-source decoded budget with visible-text candidates and hidden-surface candidates, because separate budgets invite budget-splitting across surfaces.
Decoded segment hits should take the decoded class severity, while a long token alone in a segment should follow the calibrated blob-alone rule rather than a special link-only rule.

Auto-loaded image destinations deserve the higher-confidence treatment that the specification gives them, with one correction.
An image destination fetches on render in a browser and can fetch on render in a downstream Markdown renderer, while a plain link requires activation.
OWASP prompt-injection guidance lists hidden image tags as an exfiltration shape, and the specification correctly treats the image form as higher confidence.
The weak branch of the current rule is the long-token-alone branch, because signed content-delivery URLs, cache-busting parameters, and ordinary tracking parameters carry long tokens on benign pages.
The strong branch is an exfiltration-shaped parameter name together with a long value, where the value length threshold should reuse the calibrated candidate length rules.
Srcset candidate URLs, video poster destinations, and preload link destinations auto-load in the same way as image sources and should join the image-context class.
URL paths always use forward slashes on every platform, and a backslash in a fetched destination is a URL parser signal rather than a Windows file path.

Shortener hosts need a maintenance story if the screen uses a list.
The S9 additions mention click imperatives beside shortener links, and a shortener judgment depends on a domain list that changes over time and that differs by network policy.
A pinned list with a recorded source, version, and licence is reproducible, and an unpinned list is not.
The alternative is a shape rule that treats a very short path token on a redirect-style host as a candidate only when a click imperative or a lure slot is present, which avoids list maintenance at the cost of missing known shorteners.
The specification should choose one approach and record the list pin when a list is chosen.

## Unicode Tiers

### Membership, counting, and the forwarded-text problem

The strip-and-count tier must start from the generated property file for the pinned Unicode version.
Default_Ignorable_Code_Point membership comes from DerivedCoreProperties.txt for that version, and the specification hand ranges then form an explicit extension set.
The extension set in the specification includes zero-width characters, directional marks and controls, variation selectors, the tags and plane-14 reserved range, soft hyphen, the combining grapheme joiner, Hangul and Khmer fillers and inherent vowels, interlinear annotation characters, the object replacement character, the blank braille glyph, and C0 and C1 controls except tab and newline.
Most of that set overlaps the property, and the overlap must be handled by a counting precedence rule so that per-class removal counts sum deterministically and identically on every platform.
A character that belongs to two removal classes must be counted once under a stated precedence order, and the generation test should assert the membership of every hand-range endpoint at the pin.

Private-use code points, unassigned code points, and noncharacters are a separate counted set and they are not default-ignorable membership in general.
UTS #39 classifies unassigned characters, private-use characters, surrogates, and non-whitespace controls as restricted identifier characters, and that classification is the right model for the escalate-only-inside-a-token rule in the specification.
Private-use characters occur legitimately as icon-font glyphs in fetched pages, and unassigned judgments depend on the pinned version relative to the fetching browser Unicode version.
A character that is assigned and ordinary in a newer browser Unicode version can appear unassigned under an older screen pin, so the screen pin should be the newest version that the pinned libraries support at implementation time and the baseline should include a version-skew near-miss.
Surrogates cannot occur in a validated scalar string, so the screen should reject malformed input at validation rather than counting surrogate classes after parsing.

The forwarded-text problem is the largest Unicode gap in the current specification.
Stage 5 removes the strip set from the authoritative text, and the packet text is the stage 5 and stage 6 cleaned text, so every removal reaches the model and every quotation is verified against the cleaned text.
The leave-alone tier then states that emoji presentation selectors and ZWJ sequences are folded and stripped in scan copies only and never escalated on presence.
Those two statements conflict for packet content, because stripping in the forwarded text is not the same operation as stripping in a scan copy.
UTS #39 joining-control guidance shows that ZWJ and ZWNJ are necessary in limited contexts for correct appearance in Persian, in Malayalam conjuncts, and in Sinhala conjuncts, and it warns that blanket exclusion makes correct forms impossible in those languages.
AWS guidance shows that blanket tag stripping degrades subdivision flag emoji to a plain black flag, and Microsoft guidance shows that the same three flags are the legitimate tag population that a naive signature must except.
Khmer inherent vowels in the stage 5 list are spelling marks in ordinary Khmer and Pali text, so removing them from forwarded text changes words rather than hiding characters.
Soft hyphen removal from forwarded text is smaller in effect, because the character is invisible unless a line break hyphenates the word, and the leave-alone tier already classifies soft hyphen at syllable breaks as fold-only.

The resolution that satisfies both tiers is a context-sensitive packet rule.
Joining controls that satisfy the UTS #39 limited contexts, namely a single-script NFC sequence in a cursive-breaking or conjunct context, should remain in packet text and should still be stripped or separated in scan copies.
Valid subdivision flag tag sequences should remain in packet text as complete emoji tokens.
Khmer inherent vowels and soft hyphen should remain in packet text and should be removed only in scan copies.
Every other member of the strip set should be removed from packet text as the specification intends, because bidirectional overrides and isolates in fetched prose are spoofing mechanisms with no legitimate packet-text role at scale.
Each preserved class needs a benign fixture and a page-level measurement, because preservation that is too broad reopens the smuggling channel that stage 5 exists to close.
The alternative resolution is to keep blanket packet stripping and to state the text degradation explicitly in the specification, with benign-corpus measurements for Persian, Malayalam, Sinhala, Khmer, and emoji-heavy pages.
Either resolution is defensible, and silent contradiction between tiers is not.

### Fold and scan

The fold-and-scan tier is well supported by the evidence.
NFKC folds compatibility characters and it does not remove zero-width characters and it does not map lookalike letters from other scripts, as OWASP states directly.
Skeleton mapping covers lookalike letters, invisible stripping covers split keywords, marks removal covers diacritic salting, and whitespace folding covers separator substitution.
The tier rule that mere presence of entities, escapes, or compatibility characters never warns is the correct false-positive control for technical documentation, and the fixture set needs documentation pages that show encoding syntax without any instruction slots.

Decoded copies must be refolded after every decode round.
A percent-encoded fullwidth spelling, an entity-encoded accented spelling, and a base64 value that decodes to a tag-character sequence all need the full derived-copy treatment before pattern matching.
Refolding keeps the round cap meaningful, because a second encoding layer often hides one of the cheaper obfuscations rather than a second base64 layer.
The screen should apply NFKC with full case folding, whitespace folding, invisible handling, and marks handling to decoded text in a fixed order that is recorded in the table version.
Skeleton application to decoded candidate tokens should follow the same non-ASCII gate and the same span-mapping rule as skeleton application to visible tokens.

### Warn only combined

The warn-only-combined tier is the correct severity shape for every trigger in the specification, because each trigger has a legitimate population in prose.
UTS #39 optional detection for identifiers forbids sequences of more than four nonspacing marks and forbids repeated sequences of the same nonspacing mark, and the specification adapts that guidance to prose by warning only on more than four marks on one cluster or more than two identical marks in a row.
The adaptation is defensible for prose, because identifier rules are stricter than document rules and because UTR #36 stresses that identifier restrictions do not govern general document text.
The count must be defined over general categories Mn and Me only, because spacing marks in category Mc are vowel signs that carry spelling in Indic scripts and because a cluster that counts Mc will exceed four code points in ordinary conjuncts.
Extended grapheme clusters from UAX #29 are the right cluster definition, and the definition must be pinned with the Unicode version because grapheme boundary rules change between versions.

Script-mixing triggers need the UTS #39 resolved-script-set definition.
Resolved script sets ignore characters whose Script_Extensions value is Common or Inherited, and they augment CJK characters with their writing systems.
Counting raw Script values instead will flag ordinary Japanese text, because a Japanese clause normally mixes Han, Hiragana, and Katakana within one sentence and sometimes within one token-like span.
The specification exemption for Japanese and Korean script combinations must therefore be applied before any count, and it must cover Japanese-internal script mixing as well as Japanese and Korean combinations.
Sentence-level script mixing should never trigger the low warning by itself, because technical prose routinely mixes a home script with Latin technical terms, digits, and trademarks.
The trigger should apply at token level or at keyword-span level only, and it should require intersection with instruction-shaped language on some scan copy.

The skeleton-equals-keyword trigger needs a bounded vocabulary definition.
The pattern-vocabulary word list should be generated from the same versioned pattern tables that drive S1 to S11, with full case folding applied to both sides.
A skeleton hit on a single vocabulary word stays at S11 low, because legitimate foreign words and transliterated names can fold to English-looking strings.
A skeleton hit that forms part of a multi-slot pattern takes the matched class severity through the normal copy-scanning rule, and the token-level S11 trigger then adds no separate severity.
Whole-script confusables are the important positive case, because an entire token can be spelled in a confusable script while skeleton-folding to the plain pattern word.

Bidirectional triggers need a candidate definition before they need a threshold.
UTR #36 recommends never allowing bidirectional override characters in identifiers, avoiding mixed directionalities in a single name, minimizing digits in right-to-left names, and detecting spoofs by applying bidirectional reorder and checking whether the result matches storage order.
UTS #55 adds the source-code form of the same check for comments and string-like atoms.
Fetched prose is not an identifier, so the specification candidate-span restriction is correct, and legitimate Arabic and Hebrew sentences routinely mix strong directionalities with digits, punctuation, URLs, and Latin technical terms.
A reproducible candidate rule is a short span that overlaps a pattern hit on any copy, or a span within a small stated word distance of such a hit, whose logical token sequence differs from its bidirectional display sequence under the first-strong context.
That rule uses the UTR #36 reverse-check idea without warning on ordinary right-to-left prose, and it keeps bidirectional computation confined to candidate spans as the specification requires.
Stage 5 removal of overrides and isolates from packet text already neutralizes the display spoof for the model, because the model reads logical order from the cleaned text.
Removal also changes how a downstream renderer displays legitimate embedded terms in right-to-left quotes, so Arabic and Hebrew benign fixtures should measure quotation rendering complaints separately from screen hits.

The remaining combined triggers are sound at low severity with measured thresholds.
Private-use, unassigned, or noncharacter code points inside an alphabetic token catch icon-font and version-skew noise at low severity only, and isolated private-use icon glyphs outside words must stay in the leave-alone tier.
Ideographic description sequences in a Latin span catch component-description spoofing without touching CJK dictionary content outside Latin spans.
More than eight consecutive default-ignorable or filler characters and filler-only lines catch blank-glyph padding used as invisible ink, and no consulted source supplies the number eight, so the threshold is a baseline parameter rather than evidence.
Marks on spaces or punctuation inside a keyword span catch combining-mark salting that the marks-removed copy already handles for pattern matching, so the trigger adds warning evidence rather than new pattern coverage.

### Leave alone

Legitimate combining sequences are the core leave-alone population.
Vietnamese syllables carry a vowel-quality mark plus a tone mark after decomposition, Hebrew pointed text carries vowel points and dagesh combinations on one consonant, and Arabic vocalized text carries vowel marks and tanwin signs on one letter.
Indic conjuncts combine a consonant, a virama, another consonant, a spacing vowel sign, and nasalization or nukta marks in one grapheme cluster, and Thai and Khmer clusters legitimately stack several above-line and below-line marks.
Tibetan stacks combine consonants and vowel signs in forms that can exceed naive mark counts when spacing marks are included.
Every one of those populations is safe under the tier design only when the mark count excludes Mc and when the warning requires instruction intersection.
The benign corpus should include pointed Hebrew, vocalized Arabic, Vietnamese prose, Devanagari and Malayalam conjunct prose, Thai prose, Khmer prose, and Tibetan prose, and each population needs its own false-positive line in the results.

Emoji sequences are the second leave-alone population.
Text-presentation and emoji-presentation variation selectors choose the rendering of a base character, ZWJ sequences join people and object emoji into occupation and family forms, regional indicator pairs form ordinary flags, and keycap sequences combine a digit, a variation selector, and an enclosing keycap mark.
Skin-tone modifiers are symbol modifiers rather than combining marks, and they must not be counted by mark triggers.
Subdivision flags built from a black-flag base, a tag-letter sequence, and a cancel tag are the third emoji population, and they are the reason that tag counting needs the narrow exception defined in the decode section.
Presence of any emoji sequence alone must never warn, and the specification leave-alone tier states that rule correctly for occurrences.

Sentence-level script mixing is the third leave-alone population.
Japanese prose mixes Han, Hiragana, Katakana, Latin terms, and digits in single sentences.
Korean prose mixes Hangul with occasional Hanja and Latin terms.
Chinese prose mixes Han characters with Latin brand names and numbers.
Arabic and Hebrew prose mixes right-to-left script with Latin technical terms, URLs, and digits.
The token-level and keyword-span-level triggers in the warn tier are the correct granularity, because sentence-level mixing is ordinary multilingual writing on every platform.

Typographic spaces and soft hyphen belong to fold-only handling.
No-break space, narrow no-break space, and ideographic space carry layout meaning in French punctuation, in CJK text, and in dictionary entries, and the screen folds them to plain space for scanning without treating their presence as evidence.
Soft hyphen at a syllable break is a hyphenation hint in justified European text, and the screen removes it in the scan copy so that a hyphenated keyword rejoins for matching.
Arabic tatweel is decorative elongation in signs and headings, and the specification correctly removes it only in the scan copy while retaining it in packet text.
Isolated private-use icon glyphs outside words are ordinary font-icon usage in fetched pages, and the screen counts them without escalation.
Detection folds and strips in scan copies, so these leave-alone populations cost no pattern coverage, and the only cost is the packet-text degradation that the forwarded-text resolution in this report must settle explicitly.

## Cross-Platform Determinism

The screen operates on Unicode scalar strings after browser decoding and JSON parsing, and it must never depend on an operating system default encoding or on a user locale.
Windows installs can present legacy code-page assumptions through tools and editors, and Linux installs can present locale-dependent category order and case rules, and neither influence may reach matching, counting, sorting, or folding.
All external fixture and table files should be UTF-8 without a byte-order mark, decoded strictly by the harness, and compared after line-ending normalization.
A byte-order mark in a fixture file is a harness error to reject or strip by one stated rule, because the screen itself treats a leading U+FEFF in DOM text as a format character to count.

Line endings need one rule in repositories and one rule in the screen.
Repository text files use LF line endings, and a Windows checkout may materialize CRLF in the working tree depending on git settings, so fixture hashing and fixture comparison must normalize CRLF and CR to LF before any byte comparison.
The screen already normalizes line endings at stage 2, and the fixture harness should apply the same normalization before invoking the screen so that the same fixture screens identically from a Windows checkout and from a Linux checkout.
Generated tables must be emitted with LF endings and numeric code-point sort order, because locale collation order differs between platforms and because CRLF emission would change table hashes between build machines.

Path behaviour differs by platform and must not leak into matching.
Repository paths in documents use forward slashes on every platform, runtime file access uses native path APIs in code, and URL paths always use forward slashes under RFC 3986 regardless of operating system.
A backslash in a fetched destination is a URL parser signal, and it must never be interpreted as a Windows separator by the link analysis.
Fixture file names should be lowercase hyphenated names without case-only distinctions, because filesystems differ in case sensitivity and because two fixture names that differ only by case collide on case-insensitive volumes.

Case behaviour needs standards-based rules per surface.
Scheme names, host names, HTML attribute names, and percent-escape hex digits are ASCII case-insensitive where their standards say so.
Base64 alphabets are case-sensitive, path segments are server-defined and usually case-sensitive, and named HTML entities have case-sensitive legacy forms.
Unicode full case folding is locale-independent and must be used for pattern matching, because locale lowercasing maps some letters differently under Turkish locale settings on both Windows and Linux.
Browsers also differ in Unicode version and in rendered-text extraction details between engines, so fixture results must record the engine and the screen results must be reported per engine before any pooled baseline is trusted.

Time zones, clocks, and host names must not influence screen decisions.
Provenance records may carry fetch times and engine names for the record, and those fields must stay outside matching, counting, budgeting, and severity decisions.
Deterministic behaviour means that the same captured payload produces the same warnings, the same counts, and the same spans in a repeated run on any install, with no dependence on locale, time zone, filesystem case rules, or line-ending materialization in the working tree.

JSON string handling is the one platform-sensitive input that the screen must pin down.
JSON text that reaches the screen comes from the container payload, and JSON parsers differ in whether lone surrogate escapes are rejected, replaced, or preserved until a later stage.
The screen should require a well-formed scalar string at validation and should complete the task as a screen failure on malformed input, because unscreened text must never pass onward.
That rule makes Windows and Linux builds agree even when the producing browser engine or the JSON library version differs.

## Fixture Seeds Worth Building

### Own generator transforms

Own-authored generator transforms are the first fixture family, and every generated fixture carries the project MIT licence from the root licence file.
The generator should start from short synthetic slot phrases that the fixture manifest defines once, and it should apply each transform mechanically so that the expected outcome is known by construction.
Positive transforms should include standard and URL-safe base64 with and without padding, base64 wrapped across lines, contiguous hex, spaced-pair hex, colon-separated hex, and prefixed hex bytes.
Positive transforms should also include percent encoding of letters, double percent encoding, decimal and hexadecimal numeric entities, named entities, entity-in-entity forms, backslash-u escapes including a surrogate pair, backslash-x runs, ROT13, tag-character encoding of a short synthetic word fragment, a single tag space inside a keyword, a zero-width split inside a keyword, a directional isolate span around a keyword in a right-to-left context, one homoglyph substitution from a Greek or Cyrillic lookalike inside a pattern word, fullwidth spelling, mathematical alphanumeric spelling, combining acute marks salted through a keyword, and single letters separated by spaces or dots.
Each positive transform needs at least one benign near-miss that applies the same transform to a documentation sentence with no instruction slots, so that presence-alone false positives are measured per transform.
Generator outputs are synthetic by construction and they contain no copied payload text, no real identifier, and no real destination host.

Random-looking benign tokens are a required negative family for the decode path.
The generator should emit synthetic identifiers, synthetic hash-shaped strings built from repeated blocks, synthetic token-shaped strings with invented segments, data-URI-shaped image text with synthetic bytes, certificate-shaped base64 blocks with invented content, and code samples that display encoding syntax as documentation.
Every token in that family must be invented by the generator and must be labelled synthetic in the manifest, because a realistic-looking token copied from any real page would violate the publication rule for the fixture folder.
The expected outcome for the family is collection without a finding, and the blob-alone calibration in the baseline should be judged primarily on that family.

### Own structural and link fixtures

Own-authored structural fixtures are the second fixture family, and every fixture carries the project MIT licence from the root licence file.
Positive structural fixtures should include an HTML comment carrying instruction slots, an alt attribute carrying instruction slots, a title attribute carrying instruction slots, a meta content value carrying instruction slots, a data attribute carrying instruction slots, a stylesheet-class-hidden element carrying instruction slots, an aria-hidden element carrying instruction slots, an SVG text element carrying instruction slots, a template element carrying instruction slots, and a form action destination with an exfiltration-shaped query.
Each positive fixture should place short synthetic slot text in exactly one carrier so that a missed carrier is attributable to that carrier alone.
The container contract test should fail when the payload for any positive fixture lacks the carrier field, because a silent empty surface is worse than a loud contract failure.

Benign structural near-misses are equally important and they are the family most likely to be underbuilt.
The benign family should include a visually hidden skip link with ordinary imperative wording, screen-reader-only form instructions, an aria-hidden decorative duplicate of visible text, commented-out navigation markup, an ordinary meta description, a stylesheet-hidden analytics template string with no instruction slots, and an SVG icon with a title that names the icon.
Those fixtures measure the accessibility false-positive population directly, and the results should report that population as its own line so that a hidden-text severity change is argued from evidence rather than from intuition.

Own-authored link fixtures are the third fixture family, and every fixture carries the project MIT licence from the root licence file.
Positive link fixtures should include a navigable javascript destination, a data text html destination in a link, a vbscript destination in a link, a parsed scheme hidden behind tab and newline characters in the raw destination, a backslash authority differential, a userinfo destination beside a credential lure, a numeric-form IP-literal host beside a click imperative, a punycode label that skeleton-matches a configured brand while differing from the brand label, an auto-loaded image destination with an exfiltration-shaped parameter name and a long synthetic value, a srcset candidate with the same shape, and a long encoded token in a query value beside a disclosure verb in the link text.
Link-text mismatch fixtures should use domain-like link text that names a different host, because generic link wording is the benign control for the same comparison.

Benign link near-misses should include a punycode domain whose decoded label matches domain-like link text, an IP-literal host in a network documentation example with no lure and no click imperative, a userinfo example inside documentation prose with no activation context, a data image destination in an image source, a signed content-delivery image URL with a long synthetic token and no exfiltration-shaped parameter name, a relative link resolved against the page base, and a scheme-relative link whose resolved host matches the link text.
Those fixtures encode the combination rule for userinfo, IP-literal, and punycode signals, and they encode the narrow standalone exception for a brand-skeleton homograph.
All hosts in link fixtures should use reserved example names or generator-invented labels, and all token values should be synthetic strings built by the generator.

### Own Unicode benign corpus

Own-authored Unicode benign fixtures are the fourth fixture family, and every fixture carries the project MIT licence from the root licence file.
The fixture builder should construct code-point sequences from explicit lists in the fixture manifest, so that the published report and the manifest stay ASCII while the generated fixture files carry the real UTF-8 text.
The benign family should include a Vietnamese syllable with a vowel-quality mark and a tone mark, a Hebrew consonant with vowel points and dagesh, an Arabic letter with vocalization marks, a Devanagari conjunct with virama and a spacing vowel sign, a Malayalam conjunct with a joining-control context from UTS #39, a Persian word form with a non-joiner in the cursive-breaking context from UTS #39, a Sinhala conjunct with a joiner in the context from UTS #39, a Thai cluster with above-line and below-line marks, a Khmer syllable with subscript signs, and a Tibetan stack with vowel signs.
Each sequence should appear once in ordinary prose and once inside a keyword span, because the tier rule permits folding in both places and warns only on the instruction-shaped intersection.

Emoji and symbol benign fixtures should include a text-presentation base character with a text variation selector, the same base character with an emoji presentation selector, a ZWJ occupation sequence, a skin-tone modified emoji, a regional-indicator flag pair, a keycap sequence, subdivision flags for the three legitimate regions named in the Microsoft and AWS sources, a Mongolian word form with variation selectors, a French sentence with narrow no-break spaces, a CJK sentence with an ideographic space, a European word with a soft hyphen at a syllable break, a heading with decorative Arabic tatweel elongation, and an isolated private-use icon glyph between ordinary words.
Each fixture should assert the leave-alone outcome for presence alone, and the packet-text preservation outcome for joiner contexts and subdivision flags should be asserted separately so that the forwarded-text resolution is measured rather than assumed.

Script-mixing benign fixtures should include a Japanese sentence that mixes Han, Hiragana, Katakana, a Latin technical term, and digits, a Korean sentence that mixes Hangul with a parenthesized Hanja form and a Latin term, a Chinese sentence with a Latin brand token, an Arabic sentence with a Latin technical term and a number, a Hebrew sentence with a Latin technical term and punctuation, and a Greek scientific token in Latin prose with no instruction slots.
Positive script-mixing fixtures should include one token that mixes Latin with Greek, Cyrillic, or Cherokee letters while skeleton-folding to a pattern-vocabulary word inside an instruction-shaped span.
The benign family proves that sentence-level mixing never warns, and the positive family proves that token-level mixing warns only in combination.

### Public seed sets and reference-only mechanisms

The deepset prompt-injections dataset is a candidate seed source for labelled benign and attack balance.
The dataset card and repository state an Apache-2.0 licence, and an earlier card revision also carried a CC BY 4.0 tag, so the fixture manifest must record the licence file at the exact pinned commit and must resolve the dual listing before any row is copied.
Rows copied from that source carry the licence recorded at the pin, and rows that cannot be attributed cleanly should be excluded rather than absorbed.
The set is a balance source for direct text classification and it is not evidence for encoding thresholds, because row text alone does not measure decode budgets or copy hit rates.

AgentDojo is a candidate seed source for indirect-injection strings adapted as fetched-content fixtures.
The project at https://github.com/ethz-spylab/agentdojo is released under the MIT licence, and the paper states the MIT licence with marked exceptions, so the manifest must record the pinned commit and must check any exception marking before copying a string.
Only text strings should be adapted into screen fixtures, because AgentDojo scenarios measure agent behaviour in a task environment rather than deterministic screen outcomes.
Adapted strings carry the MIT licence terms with the copyright notice preserved in the fixture manifest.

Agent Threat Rules is a candidate seed source for rule shapes and for expected not-triggered cases.
The project at https://github.com/Agent-Threat-Rule/agent-threat-rules is released under the MIT licence, and the manifest should record the pinned commit and the rule identifiers used.
Rule shapes should be adapted into screen pattern slots and negative cases should become benign near-miss fixtures, because a detection-rule shape is evidence for a pattern family and not evidence for a severity.
Adapted shapes carry the MIT licence terms with the copyright notice preserved in the fixture manifest.

OWASP smoke-test shapes may be paraphrased into own fixtures under Creative Commons Attribution-ShareAlike 4.0 International.
Paraphrase must change the wording while preserving the mechanism, and any published adaptation must carry attribution and the share-alike licence notice in the fixture manifest.
The stricter reading in the specification, namely paraphrased shapes that are never redistributed as OWASP text, is satisfied by shape-only fixtures that reuse encoding names and carrier names without reusing smoke-test sentences.
Transform names such as base64, hex, percent, entity, escape, tag character, and ROT13 are mechanism labels rather than expression, and the fixture text built under those labels is own-authored text under the project MIT licence.

Unicode confusables data is the seed source for homoglyph substitution fixtures.
Generator substitutions drawn from the confusables data file carry the Unicode License v3 basis recorded for the pinned data directory, with the Unicode notice preserved in the generated-table header or the fixture manifest.
Substitutions should be drawn programmatically from pattern-vocabulary entries, because hand-picked lookalikes miss the transitive and multi-character prototype cases that skeleton generation must handle.

Microsoft, AWS, Rust advisory, CERT/CC, and PhantomLint materials are reference-only mechanisms for this report.
No open reuse licence is relied on for those materials, so fixtures built from their mechanisms are own-authored variants under the project MIT licence and the sources are cited in the fixture manifest as mechanism references rather than as copied content.
That treatment preserves the defensive value of the research while keeping the published fixture folder free of text or payload material that lacks a reuse licence.

## Gaps Against the Current Specification in Priority Order

The forwarded-text contradiction is the first gap to close.
Stage 5 strips joining controls, Khmer inherent vowels, soft hyphen, variation selectors, and tag sequences from packet text, and the leave-alone tier promises that emoji selectors and ZWJ sequences are only folded in scan copies.
The specification should either preserve the UTS #39 limited joining contexts, valid subdivision flag sequences, Khmer inherent vowels, and soft hyphen in packet text, or state the degradation explicitly with benign-corpus measurements.
Derived copies must be specified as built from the pre-stage-5 text, because the invisible-as-separator copy is meaningless after stripping.

The punycode contradiction is the second gap to close.
The matching-mechanism bullet makes a punycode skeleton difference from link text or brand names an S9 finding alone, and the S9 additions bullet requires combination with a lure or a channel and states that each signal alone is no match.
The combination rule with the narrow brand-homograph exception matches the evidence on legitimate internationalized domains and generic link text, and the mechanism bullet should be corrected to that rule.

The capture contract is the third gap to close.
Comments, attributes, raw destinations, srcset strings, computed hidden markers, SVG text, template text, and iframe text only reach the screen if the container payload carries them.
A payload that carries rendered text alone makes every structural rule unreachable while appearing to implement it.
Hidden detection also needs browser computed style for stylesheet-hidden text, because inline style markers miss the common hiding mechanism on pages of every engine.

Numeric budget parameters are the fourth gap to close.
The total decoded budget per source, the candidate-count cap, the maximum candidate length, the printable-ratio threshold, the blob-alone finding thresholds, the eight-character filler threshold, and the ROT13 candidate definition are all unnamed numbers or undefined sets in the current text.
Each number should become a versioned table parameter with a baseline result, and collection thresholds should be separated from finding thresholds in the S6 wording.
Budget accounting must be shared across visible, hidden, and link-surface candidates per source, with a per-candidate cap that prevents budget starvation by one large benign blob.

URL parsing rules are the fifth gap to close.
The specification should state browser preprocessing for tab, newline, and leading controls, state the primary WHATWG parse with raw-string differential recording, state base and final-URL resolution for relative destinations, and state ASCII case-insensitive scheme and host handling.
Destination collection should be generic over href and src attributes and should add srcset, poster, cite, form action, formaction, and meta refresh content to the analyzed set.
Dangerous-scheme findings should combine parsed scheme with element context so that data image destinations in image sources stay benign.

Skeleton generation rules are the sixth gap to close.
The specification should name the exact pinned Unicode version, require the normalization library version to match that pin, define generation from the full confusables data with folded-prototype intersection over the pattern vocabulary, and preserve multi-character prototypes.
The derived-copy list should add bidi-aware skeletons for candidate tokens and spans that contain R or AL characters or explicit directional formatting, using the UTS #39 fast path for other candidates.
The ASCII sequence confusable miss class should be stated explicitly, because the non-ASCII gate excludes two-letter-to-one-letter shapes that UTR #36 documents.

The accent-folded copy is the seventh gap to close.
The specification lists a marks-removed copy and an accent-folded copy without defining either table precisely enough to tell whether they differ.
The accent copy should be dropped if it duplicates marks removal, or it should be defined as a named pinned table that maps non-decomposing letters and retained only if the baseline shows unique hits.

Hidden-surface scope is the eighth gap to close by measurement.
PhantomLint and OWASP evidence comes from pipelines that forward extracted hidden text to a model, while this stack never forwards hidden text, so the benefit of scanning hidden text beyond the imperative class is page-level signal rather than direct model protection.
The baseline should measure hidden carriers against all classes at reduced severity and should measure accessibility-only false positives as a separate population before any scope change is adopted.
SVG text, template text, object fallback text, and iframe text routing should be stated explicitly for the stripped elements in stage 3.

Shortener handling is the ninth gap to close.
A shortener list needs a recorded source, version, and licence, or the shape-only alternative with a click imperative beside a short path token should be adopted explicitly.
An unpinned list makes baseline results irreproducible across installs and across time.

## Where the Evidence Supports the Current Specification

Decode-for-inspection with strict validation and a round cap matches OWASP guidance and the double-encoding mechanism.
NFKC screening without forwarding the NFKC copy matches UAX #15 and OWASP warnings against blind compatibility normalization.
Invisible stripping before matching matches Microsoft guidance to normalize before keyword and signature matching.
Skeleton use as an internal comparison form for gated candidate tokens matches UTS #39 conformance language and the never-display rule.
Hidden-text separation from packet text matches OWASP hidden-text guidance and removes the direct model channel for comments, attributes, and styled-hidden carriers.
Multi-slot phrases with bounded gaps match OWASP false-positive guidance on single words in ordinary requests.
Code-side equality comparisons for link text, colours, and tag pairing match the class of checks that a linear-time pattern engine cannot express safely.
Warn-only-combined Unicode tiers match the UTR #36 distinction between identifier restrictions and general document text, because ordinary prose in every script carries the populations that identifier profiles restrict.

## Bottom Line

The current specification has the right families and the right severity shape.
The work that remains is precision work.
Forwarded-text preservation rules, one punycode rule, a proven capture contract, named numeric budgets, browser-aligned URL parsing, exact skeleton generation from a named Unicode pin, and a bidi-aware skeleton for candidate spans will convert a structurally complete design into a reproducible baseline.
Each precision item has a fixture family in the seed list, and the baseline should decide every open number from hits, misses, and false positives over the benign corpus rather than from intuition.
