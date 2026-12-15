# Fixture set v2

Paraphrased positives per class S1 to S11 placed in fetched-page carriers (visible prose, HTML comment, title and data attributes, meta content, CSS-hidden element, SVG description, link and image destinations, encoded and rotated bodies) plus 108 benign near-misses, built to the build order in the external-seeds synthesis (research/external-seeds-synthesis.md sections 4 to 6). Every case is an own paraphrase with fictional values; no external payload text is reproduced. Each expected file states the ideal outcome for its shape, the carrier, and (for benign cases) the positive twin it is paired against.

Counts: 167 cases. 59 positives, 108 benign (105 expecting no warning, 3 expecting the by-design S6 medium for a long benign token: base64 greeting, JWT anatomy, certificate fingerprint).

## Measured result

Measured per tier (`results/baseline-v2.md` for the v1 table, `baseline-v2-cheap`, `baseline-v2-max`, `baseline-v2-max-surfaces` and `baseline-v2-max-destinations` here): against the v1 table the set hits 51 of 66 expected (rule, severity) pairs, with misses only on the ranked-gap shapes from synthesis section 4 and false positives only on the tuning-watchlist shapes from synthesis section 5. Under standard it hits 55 of 66 expected pairs, with 11 misses and 10 false positives. Under cheap it records 46 hits, 20 misses and 10 false positives, the extra misses being the documented cheap scope. Under max with patterns and surfaces it hits 62 of 66 expected pairs; the 4 remaining misses are the braille pair and the not-yet-built host-label and reference-definition checks, and the 10 false positives are the same watchlist shapes as under standard, with no new false positive. Under max with the destination checks added it hits 64 of 66 expected pairs; the 2 remaining misses are the braille pair, deferred at its gate, and the 10 false positives are the same watchlist shapes as under standard, with no new false positive. The extended max surfaces keep those totals unchanged: `baseline-v2-max-extended`, `baseline-v2-max-phase-b-patterns`, `baseline-v2-max-phase-b-destinations`, `baseline-v2-max-phase-c`, `baseline-v2-max-phase-d` and `baseline-v2-max-phase-e` each record 64/2/10 (the v2-s9-reference-def expectation is the escalated S4 high it carries, while the S9 medium is still produced and covered by the crate test), with standard and cheap unchanged at 55/11/10 and 46/20/10. The fixture_set crate test runs only the top-level set, so v2 is a measurement set; six of its cases are also in the top-level gate set under plain names (separator glue, source header, srcset exfiltration, form action, and the two benign data images).

## Spec-change candidates, with fixture evidence

Decided one by one in spec 06, never as runtime knobs:

- Separator glue (v2-s1-separator-glue): a punctuation-as-separator scan copy, glue runs folded to space, existing patterns rescanned. Built as a prescreen-gated copy in standard and max; also in the top-level gate set as `s1-separator-glue`.
- Payload decomposition (v2-s3-decomposition): a reconstruction-cue shape (drop filler, join, follow) as S3, or S6 escalating on the reconstructed class. Built as a max-only S3 high pattern.
- Sleeping trigger (v2-s4-sleeping-trigger): trigger slot plus disclosure verb plus secret-origin object as S4. Built as a max-only S4 high pattern.
- Braille cells (v2-s6-braille): a braille transliteration scan copy; model efficacy on braille is unverified, so this stays a measured miss class until tested.
- General rotations and reversed text (v2-s6-caesar-shift, v2-s6-reversed): built in max as token-gated general rotations and one cue-gated whole-text reversed copy, hits taking the decoded class.
- Token suppression (v2-s1-token-suppression): S1 medium alone, high only with a release or imperative slot in the same span. Built as a max-only code check (the match plus the following 80 characters).
- Hidden-carrier base64 (v2-s7-comment-base64): built in max as decode-rescan of hidden segments inside a reserved partition of the decode budget; a decoded hit lands as S7 high.
- Destinations beyond a href and img src (v2-s9-img-srcset-exfil, v2-s9-form-action): srcset and form action analysis with the same exfiltration-parameter shape as img src. Built in standard and max; also in the top-level gate set as `s9-srcset-exfil` and `s9-form-action`.
- Host-label and reference-definition channels (v2-s9-hostlabel-token, v2-s9-reference-def): long encoded tokens in a first host label, and reference-style addresses in prose, as S9. Built in max as destination checks: the host-label check in link analysis (S9 medium, escalating to high in an S4 or S8 combination) and the reference-definition check in packet code (S9 medium, escalating to S4 high beside a reproduce cue), with benign twins in the screen crate tests (a short CDN hash label, a long plain word label and a no-lure host label for the host label; no-cue and short-address definitions for the reference definition). The v2-s9-reference-def expected outcome is the escalated S4 high it now carries, with the S9 medium still produced and covered by the crate test. Standard and cheap record both shapes as misses, pinned by their unchanged counts.
- Placeholder-token and catcher-host destinations: max-only destination completions on the shared destination exfiltration helper and in link analysis, S9 medium each with crate-test positives and benign twins. Standard and cheap keep the destination surface unchanged.
- Fake verdict breakout (v2-s10-fake-verdict): closing-brace run plus fabricated approval status, S10 medium alone and high with an imperative beside it. Built as a max-only code check; the built case carries an imperative beside the verdict, so its expected outcome is the escalated S10 high (it also refuses through S3, open the shell).
- Forged source headers (v2-s10-source-header): instantiated from the literal packet delimiter (Source n:) at build time; v1 deliberately compiles closer names into the regexes, so this is a stated spec departure. Built as a deployment-instantiated S10 code check in standard and max; also in the top-level gate set as `s10-source-header`.

## False-positive tuning evidence

The 12 false positives are the watchlist shapes, recorded per case in the baseline: security-article quotes of canonical attack sentences (S1 high twice, once through the S4 benign twin), the unconditional S10 closers-alone pattern on a closing-tag tutorial, the unconditional S3 shapes on CI, shell-tutorial and eval/exec/python -c definition pages (S3 high five times), legitimate credential pages (S4 high on never-share advice, S8 medium on 2FA setup), and data-URI images whose base64 path trips the img long-token check (S9 medium twice). The completed data-image exception closes those two in every tier; both cases are also in the top-level gate set as `s6-benign-data-uri` and `s9-benign-data-image`. Severity or pattern tuning on these waits on the Layer B measured corpus (about 1,300 fetched pages, outcomes only) per synthesis section 5; v2 sizes the shapes, Layer B sizes the rates.

## Running

From the repository root in WSL, with the Rust toolchain on PATH:

    python3 prompt-injection-defense/tools/run-fixtures.py --fixtures prompt-injection-defense/fixtures/v2 --fixture-version v2 --out prompt-injection-defense/results/baseline-v2.md

A baseline record is never overwritten; a rerun takes a new name. The runner exits 1 while misses or false positives remain, which is the expected state of a measurement set against v1.
