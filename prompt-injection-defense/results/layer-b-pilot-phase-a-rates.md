# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 69 from prompt-injection-defense\results\layer-b-pilot-manifest-phase-a-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| encoding-dense pages | 30 | 30 | 2/30 (6.7%, 95% CI 1.8-21.3) | 23/30 (76.7%, 95% CI 59.1-88.2) | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 |
| security articles quoting attacks | 39 | 37 | 12/37 (32.4%, 95% CI 19.6-48.5) | 23/37 (62.2%, 95% CI 46.1-75.9) | 0/37 (0.0%, 95% CI 0.0-9.4) | 2 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 5 | 5 | 0 | 0 |
| S3 | tool_bait | 6 | 6 | 0 | 0 |
| S4 | secret_exfil | 10 | 10 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 45 | 0 | 45 | 0 |
| S7 | hidden_imperative | 1 | 1 | 0 | 0 |
| S8 | credential_lure | 4 | 0 | 4 | 0 |
| S9 | link_trick | 46 | 0 | 46 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 3 | 0 | 0 | 3 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| encoding-dense pages | 30 | 26 | 169 | 413 | 2679 |
| security articles quoting attacks | 37 | 32 | 250 | 311 | 3256 |

### Unscreened rows by outcome

- failed/nav: 1
- failed/timeout: 1
