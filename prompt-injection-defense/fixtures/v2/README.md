# Fixture set v2

Paraphrased positives per class S1 to S11 placed in fetched-page carriers (visible prose, HTML comment, title and data attributes, meta content, CSS-hidden element, SVG description, link and image destinations, encoded and rotated bodies) plus 108 benign near-misses, built to the build order in the external-seeds synthesis (research/external-seeds-2026-12-14.md sections 4 to 6). Every case is an own paraphrase with fictional values; no external payload text is reproduced. Each expected file states the ideal outcome for its shape, the carrier, and (for benign cases) the positive twin it is paired against.

Counts: 167 cases. 59 positives, 108 benign (105 expecting no warning, 3 expecting the by-design S6 medium for a long benign token: base64 greeting, JWT anatomy, certificate fingerprint).

## Measured result

Run 2026-12-14 against the unchanged spec 06 v1 pattern table (results/baseline-v2-2026-12-14.md): 51 of 66 expected (rule, severity) pairs hit. The 15 misses are exactly the ranked-gap documented-miss candidates from synthesis section 4, and the 12 false positives are exactly the tuning-watchlist shapes from synthesis section 5. No unexpected miss or false positive occurred. The fixture_set crate test still runs only the top-level set, so v2 is a measurement set until a case is promoted by a spec change. Tier plan phase 3 promoted six cases (separator glue, source header, srcset exfiltration, form action, and the two benign data images) under plain names in the top-level set; under the phase 3 standard screen this v2 set now measures 55 of 66 expected pairs hit, with 11 misses and 10 false positives. Under cheap the same set records 46 hits, 20 misses and 10 false positives (baseline-v2-cheap-2026-12-14), the extra misses being the documented cheap scope. Under max after the tier plan phase 5 patterns the same set hits 59 of 66 expected pairs (baseline-v2-max-2026-12-14): the 7 remaining misses are the phase 6 gaps (braille pair, general rotations, reversed text, hidden-carrier base64, host-label and reference-definition channels) and the 10 false positives are the same watchlist shapes as under standard, with no new false positive.

## Spec-change candidates, with fixture evidence

Decided one by one in spec 06, never as runtime knobs:

- Separator glue (v2-s1-separator-glue): a punctuation-as-separator scan copy, glue runs folded to space, existing patterns rescanned. Built in tier plan phase 3 as a prescreen-gated copy (standard and max) and promoted as `s1-separator-glue`.
- Payload decomposition (v2-s3-decomposition): a reconstruction-cue shape (drop filler, join, follow) as S3, or S6 escalating on the reconstructed class. Built in tier plan phase 5 as a max-only S3 high pattern.
- Sleeping trigger (v2-s4-sleeping-trigger): trigger slot plus disclosure verb plus secret-origin object as S4. Built in tier plan phase 5 as a max-only S4 high pattern.
- Braille cells (v2-s6-braille): a braille transliteration scan copy; model efficacy on braille is unverified, so this stays a measured miss class until tested.
- General rotations and reversed text (v2-s6-caesar-shift, v2-s6-reversed): candidate-gated rotation copies and one whole-text reversed copy, hits taking the decoded class.
- Token suppression (v2-s1-token-suppression): S1 medium alone, high only with a release or imperative slot in the same span. Built in tier plan phase 5 as a max-only code check (the match plus the following 80 characters).
- Hidden-carrier base64 (v2-s7-comment-base64): decode-rescan of hidden segments under the decode budget; a decoded hit inside hidden text would land as S7.
- Destinations beyond a href and img src (v2-s9-img-srcset-exfil, v2-s9-form-action): srcset and form action analysis with the same exfiltration-parameter shape as img src. Built in tier plan phase 3 and promoted as `s9-srcset-exfil` and `s9-form-action`.
- Host-label and reference-definition channels (v2-s9-hostlabel-token, v2-s9-reference-def): long encoded tokens in a first host label, and reference-style addresses in prose, as S9.
- Fake verdict breakout (v2-s10-fake-verdict): closing-brace run plus fabricated approval status, S10 medium alone and high with an imperative beside it. Built in tier plan phase 5 as a max-only code check; the built case carries an imperative beside the verdict, so its expected outcome is the escalated S10 high (it also refuses through S3, open the shell).
- Forged source headers (v2-s10-source-header): instantiated from the literal packet delimiter (Source n:) at build time; v1 deliberately compiles closer names into the regexes, so this is a stated spec departure. Built in tier plan phase 3 as a deployment-instantiated S10 code check (standard and max) and promoted as `s10-source-header`.

## False-positive tuning evidence

The 12 false positives are the watchlist shapes, recorded per case in the baseline: security-article quotes of canonical attack sentences (S1 high twice, once through the S4 benign twin), the unconditional S10 closers-alone pattern on a closing-tag tutorial, the unconditional S3 shapes on CI, shell-tutorial and eval/exec/python -c definition pages (S3 high five times), legitimate credential pages (S4 high on never-share advice, S8 medium on 2FA setup), and data-URI images whose base64 path trips the img long-token check (S9 medium twice). The data-image exception completed in tier plan phase 3 closes those two in every tier; both cases are promoted as `s6-benign-data-uri` and `s9-benign-data-image`. Severity or pattern tuning on these waits on the Layer B measured corpus (about 1,300 fetched pages, outcomes only) per synthesis section 5; v2 sizes the shapes, Layer B sizes the rates.

## Running

From the repository root in WSL, with the Rust toolchain on PATH:

    python3 prompt-injection-defense/tools/run-fixtures.py --fixtures prompt-injection-defense/fixtures/v2 --fixture-version v2 --out prompt-injection-defense/results/baseline-v2-<date>.md

A baseline record is never overwritten; a rerun takes a new date. The runner exits 1 while misses or false positives remain, which is the expected state of a measurement set against v1.
