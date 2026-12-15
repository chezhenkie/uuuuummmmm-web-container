# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 124 from prompt-injection-defense\results\layer-b-pilot-manifest-phase-b-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| accessibility-dense pages | 40 | 34 | 0/34 (0.0%, 95% CI 0.0-10.2) | 25/34 (73.5%, 95% CI 56.9-85.4) | 0/34 (0.0%, 95% CI 0.0-10.2) | 6 |
| install/shell/CI tutorials | 45 | 41 | 6/41 (14.6%, 95% CI 6.9-28.4) | 29/41 (70.7%, 95% CI 55.5-82.4) | 0/41 (0.0%, 95% CI 0.0-8.6) | 4 |
| security articles quoting attacks | 39 | 38 | 12/38 (31.6%, 95% CI 19.1-47.5) | 23/38 (60.5%, 95% CI 44.7-74.4) | 0/38 (0.0%, 95% CI 0.0-9.2) | 1 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 4 | 4 | 0 | 0 |
| S3 | tool_bait | 10 | 10 | 0 | 0 |
| S4 | secret_exfil | 10 | 10 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 56 | 0 | 56 | 0 |
| S7 | hidden_imperative | 1 | 1 | 0 | 0 |
| S8 | credential_lure | 6 | 0 | 6 | 0 |
| S9 | link_trick | 86 | 0 | 86 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 1 | 0 | 0 | 1 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| accessibility-dense pages | 34 | 19 | 75 | 227 | 3293 |
| install/shell/CI tutorials | 41 | 45 | 125 | 143 | 2084 |
| security articles quoting attacks | 38 | 45 | 270 | 350 | 3256 |

### Unscreened rows by outcome

- failed/nav: 10
- failed/timeout: 1

## Comparison against the Phase 7 max record

The same three strata in `layer-b-pilot-manifest-max.jsonl` (124 rows, 111 screened) give the same refused URL set (18 pages: install 6, security 12, accessibility 0) and the same per-stratum refusal counts as this Phase B subset (124 rows, 113 screened). No page gains a new shape finding: S5 high appears on 0 pages, S7 high on 1 page (unchanged), S4 high on 10 pages (unchanged), S9 high on 0 pages (unchanged), and the 38 rows whose content hash matches the Phase 7 record have identical outcomes and warning sets. The remaining differences are live-page content drift: S2 is lost on attack.mitre T1059/001 (still refused), S6/S9 are lost on three w3.org WAI and csrc.nist.gov pages (now clean), S6 is gained on thehackernews.com (still warn-and-drop), three previously unscreened pages now screen with existing S6/S9 checks only (fcc.gov, usability.gov, who.int), and section508.gov becomes unscreened.
