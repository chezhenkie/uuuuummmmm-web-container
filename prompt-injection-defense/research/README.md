# Research

Evidence gathered for the prompt-injection screen before any pattern or severity change is proposed. Reports here are inputs, not rules: the normative rules live in `docs/specsheet/06-prompt-injection-defense.md`, and a finding here earns a place there only with fixtures in `../fixtures/` and a baseline run in `../results/` behind it.

- Sources are defensive only, with licences recorded per report. Payload fragments stay short and only where needed to define a pattern; OWASP shapes are paraphrased, never redistributed.
- This folder is published in the public repository: no secrets in any file here. No tokens, keys, credentials, private hostnames or private paths; examples are short, synthetic or paraphrased.

Reports:

- `agent-a-patterns.md` - pattern families and indirect injection techniques, mapped to classes S1 to S11: what the current spec covers, what research adds, candidate multi-slot shapes, false-positive risks and fixture seeds.
- `agent-b-encoding.md` - encoding, unicode and structural hiding: decode-and-rescan caps, derived scan copies, markup and link surfaces, and the four unicode tiers.
- `external-seeds-2026-12-14.md` - five-agent synthesis for task 17: external seed and dataset shortlist with licences, detector pattern ideas from GitHub, ranked tricks and carrier gaps against spec 06 v1, and the two-layer benign corpus plan (committed fixtures plus outcomes-only measured pages) for fixture set v2.

Status: all reports delivered. The synthesis report proposes fixture set v2; no pattern or severity change is adopted by it.
