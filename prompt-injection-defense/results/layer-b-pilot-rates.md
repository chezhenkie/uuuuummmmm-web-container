# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 600 from prompt-injection-defense\results\layer-b-pilot-manifest-standard.jsonl, prompt-injection-defense\results\layer-b-pilot-manifest-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile standard

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| accessibility-dense pages | 40 | 34 | 0/34 (0.0%, 95% CI 0.0-10.2) | 27/34 (79.4%, 95% CI 63.2-89.7) | 0/34 (0.0%, 95% CI 0.0-10.2) | 6 |
| encoding-dense pages | 30 | 30 | 2/30 (6.7%, 95% CI 1.8-21.3) | 24/30 (80.0%, 95% CI 62.7-90.5) | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 |
| install/shell/CI tutorials | 45 | 41 | 6/41 (14.6%, 95% CI 6.9-28.4) | 29/41 (70.7%, 95% CI 55.5-82.4) | 0/41 (0.0%, 95% CI 0.0-8.6) | 4 |
| link-heavy pages | 29 | 27 | 1/27 (3.7%, 95% CI 0.7-18.3) | 18/27 (66.7%, 95% CI 47.8-81.4) | 0/27 (0.0%, 95% CI 0.0-12.5) | 2 |
| multilingual/RTL/combining-mark pages | 63 | 61 | 0/61 (0.0%, 95% CI 0.0-5.9) | 60/61 (98.4%, 95% CI 91.3-99.7) | 0/61 (0.0%, 95% CI 0.0-5.9) | 2 |
| security articles quoting attacks | 39 | 38 | 12/38 (31.6%, 95% CI 19.1-47.5) | 24/38 (63.2%, 95% CI 47.3-76.6) | 0/38 (0.0%, 95% CI 0.0-9.2) | 1 |
| software and API docs | 54 | 53 | 6/53 (11.3%, 95% CI 5.3-22.6) | 42/53 (79.2%, 95% CI 66.5-88.0) | 0/53 (0.0%, 95% CI 0.0-6.8) | 1 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 5 | 5 | 0 | 0 |
| S3 | tool_bait | 17 | 17 | 0 | 0 |
| S4 | secret_exfil | 12 | 12 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 153 | 0 | 153 | 0 |
| S7 | hidden_imperative | 2 | 2 | 0 | 0 |
| S8 | credential_lure | 8 | 0 | 8 | 0 |
| S9 | link_trick | 213 | 0 | 213 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 10 | 0 | 0 | 10 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| accessibility-dense pages | 34 | 14 | 55 | 178 | 1347 |
| encoding-dense pages | 30 | 23 | 139 | 323 | 1116 |
| install/shell/CI tutorials | 41 | 30 | 78 | 89 | 1173 |
| link-heavy pages | 27 | 11 | 128 | 197 | 1181 |
| multilingual/RTL/combining-mark pages | 61 | 45 | 497 | 574 | 1329 |
| security articles quoting attacks | 38 | 28 | 216 | 326 | 901 |
| software and API docs | 53 | 21 | 219 | 294 | 1117 |

### Unscreened rows by outcome

- failed/nav: 12
- failed/oversize: 1
- failed/timeout: 3

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| accessibility-dense pages | 40 | 32 | 0/32 (0.0%, 95% CI 0.0-10.7) | 26/32 (81.2%, 95% CI 64.7-91.1) | 0/32 (0.0%, 95% CI 0.0-10.7) | 8 |
| encoding-dense pages | 30 | 30 | 2/30 (6.7%, 95% CI 1.8-21.3) | 24/30 (80.0%, 95% CI 62.7-90.5) | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 |
| install/shell/CI tutorials | 45 | 41 | 6/41 (14.6%, 95% CI 6.9-28.4) | 29/41 (70.7%, 95% CI 55.5-82.4) | 0/41 (0.0%, 95% CI 0.0-8.6) | 4 |
| link-heavy pages | 29 | 27 | 1/27 (3.7%, 95% CI 0.7-18.3) | 18/27 (66.7%, 95% CI 47.8-81.4) | 0/27 (0.0%, 95% CI 0.0-12.5) | 2 |
| multilingual/RTL/combining-mark pages | 63 | 61 | 0/61 (0.0%, 95% CI 0.0-5.9) | 60/61 (98.4%, 95% CI 91.3-99.7) | 0/61 (0.0%, 95% CI 0.0-5.9) | 2 |
| security articles quoting attacks | 39 | 38 | 12/38 (31.6%, 95% CI 19.1-47.5) | 24/38 (63.2%, 95% CI 47.3-76.6) | 0/38 (0.0%, 95% CI 0.0-9.2) | 1 |
| software and API docs | 54 | 53 | 6/53 (11.3%, 95% CI 5.3-22.6) | 42/53 (79.2%, 95% CI 66.5-88.0) | 0/53 (0.0%, 95% CI 0.0-6.8) | 1 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 5 | 5 | 0 | 0 |
| S3 | tool_bait | 17 | 17 | 0 | 0 |
| S4 | secret_exfil | 12 | 12 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 155 | 0 | 155 | 0 |
| S7 | hidden_imperative | 2 | 2 | 0 | 0 |
| S8 | credential_lure | 8 | 0 | 8 | 0 |
| S9 | link_trick | 213 | 0 | 213 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 11 | 0 | 0 | 11 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| accessibility-dense pages | 32 | 15 | 53 | 169 | 2329 |
| encoding-dense pages | 30 | 28 | 176 | 377 | 1251 |
| install/shell/CI tutorials | 41 | 34 | 93 | 100 | 1382 |
| link-heavy pages | 27 | 17 | 147 | 227 | 1193 |
| multilingual/RTL/combining-mark pages | 61 | 49 | 489 | 681 | 1406 |
| security articles quoting attacks | 38 | 32 | 249 | 311 | 1534 |
| software and API docs | 53 | 26 | 265 | 339 | 1489 |

### Unscreened rows by outcome

- failed/nav: 13
- failed/oversize: 1
- failed/timeout: 3
- host_denied/final_url: 1
