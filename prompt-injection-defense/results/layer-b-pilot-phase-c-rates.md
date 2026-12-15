# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 154 from prompt-injection-defense\results\layer-b-pilot-manifest-phase-c-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| accessibility-dense pages | 40 | 33 | 0/33 (0.0%, 95% CI 0.0-10.4) | 25/33 (75.8%, 95% CI 59.0-87.2) | 0/33 (0.0%, 95% CI 0.0-10.4) | 7 |
| encoding-dense pages | 30 | 30 | 2/30 (6.7%, 95% CI 1.8-21.3) | 25/30 (83.3%, 95% CI 66.4-92.7) | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 |
| install/shell/CI tutorials | 45 | 41 | 6/41 (14.6%, 95% CI 6.9-28.4) | 29/41 (70.7%, 95% CI 55.5-82.4) | 0/41 (0.0%, 95% CI 0.0-8.6) | 4 |
| security articles quoting attacks | 39 | 38 | 12/38 (31.6%, 95% CI 19.1-47.5) | 23/38 (60.5%, 95% CI 44.7-74.4) | 0/38 (0.0%, 95% CI 0.0-9.2) | 1 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 5 | 5 | 0 | 0 |
| S3 | tool_bait | 11 | 11 | 0 | 0 |
| S4 | secret_exfil | 11 | 11 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 83 | 0 | 83 | 0 |
| S7 | hidden_imperative | 1 | 1 | 0 | 0 |
| S8 | credential_lure | 7 | 0 | 7 | 0 |
| S9 | link_trick | 102 | 0 | 102 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 3 | 0 | 0 | 3 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| accessibility-dense pages | 33 | 18 | 70 | 211 | 3293 |
| encoding-dense pages | 30 | 42 | 233 | 479 | 2894 |
| install/shell/CI tutorials | 41 | 45 | 123 | 148 | 2084 |
| security articles quoting attacks | 38 | 46 | 378 | 423 | 3256 |

### Unscreened rows by outcome

- failed/nav: 11
- failed/timeout: 1

## Comparison against the Phase 7 max record

The same four strata in the prior max records (encoding and security in `layer-b-pilot-manifest-phase-a-max.jsonl`, security, install/shell/CI and accessibility-dense in `layer-b-pilot-manifest-phase-b-max.jsonl`, all in `layer-b-pilot-manifest-max.jsonl`) give the same refused URL set and per-stratum refusal counts as this Phase C subset (154 rows, 142 screened, 20 refused: encoding 2, install 6, security 12, accessibility 0). No page gains a new shape finding: S5 high appears on 0 pages, S7 high on 1 page (unchanged), S4 high on 11 pages (unchanged), S9 high on 0 pages (unchanged), and the per-rule high page counts match the prior records exactly. Of the 64 rows whose content hash matches a prior max record, all 64 have identical outcomes and warning rule and severity sets; five rows carry a lower S6 medium count (man7 ssh 49 to 46, four kubernetes pages 26 to 25 or 28 to 27) because wrapped-base64 joining collapses line-wrapped tokens into one candidate. The remaining 90 rows differ by live-page content drift; five of those have outcome or warning-set changes: attack.mitre T1059/001 stays refused with S2 added as the reason rule, three w3.org pages gain existing S6 or S9 medium warnings, and usability.gov moves to unscreened nav. None gains a new max shape finding.
