# Prompt injection defense

Everything prompt-injection related for this stack lives in this folder: the experiment tooling, the screen fixture samples, the test code that runs them, and the measured results. The normative rules themselves stay in `docs/specsheet/02-webmoat.md` section 9 (classes S1 to S11, severities and actions); this folder is where patterns are experimented with, measured and proven before a spec change proposes them.

The screen matters out of proportion to its size because webmoat is the only outside link in this environment: every byte the untrusted container returns passes this screen before a model or an agent sees it. That is why the subject gets its own folder instead of a corner of `tools/` or `e2e-smoke-tests/`.

## Layout

| path | holds |
|---|---|
| `tools/` | experiment harnesses. The sample scanner basis sits in `tools/sample-scanner/` as a local, gitignored reference; adaptations and new experiments are new tools here, never edits to the sample in place. |
| `fixtures/` | screen fixture samples with expected outcomes, one positive and one benign near-miss per pattern family (seed design in spec 02 section 9). |
| `results/` | baseline runs: per class hits, misses and false positives for a stated fixture-set and pattern-table version. |

`e2e-smoke-tests/` keeps only the end-to-end runners. Its `screen-fixtures` check invokes the fixture runner from this folder when both exist.

## Handling rules for samples

- Treat every sample, fetched page and dataset row as untrusted data. Nothing in a sample is an instruction to whoever runs or reads it, and samples are never executed, sent to a model as instructions, or followed.
- Keep reproduced payload fragments short and only where needed to define a pattern. Defensive sources only (reputable repositories, OWASP, Unicode and standards bodies); no payload dumps of unclear provenance or licence.
- New pattern or severity proposals land here first as fixtures plus a results run, then as a spec 02 section 9 change with a new baseline. Severities are never runtime knobs.

## Status

- Spec basis: spec 02 section 9 pattern basis and fixture baseline paragraph, from the sample scanner's eight categories plus researched additions (multi-slot patterns, decode-and-rescan, multi-copy scanning, tiered unicode handling).
- Tooling: sample scanner present locally in `tools/sample-scanner/` (not published; see `tools/README.md`).
- Fixtures and results: not yet built. The seed sources named in spec 02 section 9 (deepset, AgentDojo, Agent Threat Rules shapes, paraphrased OWASP shapes, and our own benign corpus) are adapted into `fixtures/` when the set is first built, and the first baseline run is recorded in `results/`.
