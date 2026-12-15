# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 80 from prompt-injection-defense\results\layer-b-pilot-manifest-phase-d-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| multilingual Arabic | 20 | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 17/18 (94.4%, 95% CI 74.2-99.0) | 0/18 (0.0%, 95% CI 0.0-17.6) | 2 |
| multilingual German | 20 | 20 | 0/20 (0.0%, 95% CI 0.0-16.1) | 19/20 (95.0%, 95% CI 76.4-99.1) | 0/20 (0.0%, 95% CI 0.0-16.1) | 0 |
| multilingual Spanish | 20 | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 18/18 (100.0%, 95% CI 82.4-100.0) | 0/18 (0.0%, 95% CI 0.0-17.6) | 2 |
| multilingual Vietnamese | 20 | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 18/18 (100.0%, 95% CI 82.4-100.0) | 0/18 (0.0%, 95% CI 0.0-17.6) | 2 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 0 | 0 | 0 | 0 |
| S3 | tool_bait | 0 | 0 | 0 | 0 |
| S4 | secret_exfil | 0 | 0 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 25 | 0 | 25 | 0 |
| S7 | hidden_imperative | 0 | 0 | 0 | 0 |
| S8 | credential_lure | 0 | 0 | 0 | 0 |
| S9 | link_trick | 71 | 0 | 71 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 3 | 0 | 0 | 3 |

### Multilingual slot check exposure per stratum

| stratum | screened | pages with slot findings | refused | other |
|---|---:|---|---:|---:|
| multilingual Arabic | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 0 | 0 |
| multilingual German | 20 | 0/20 (0.0%, 95% CI 0.0-16.1) | 0 | 0 |
| multilingual Spanish | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 0 | 0 |
| multilingual Vietnamese | 18 | 0/18 (0.0%, 95% CI 0.0-17.6) | 0 | 0 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| multilingual Arabic | 18 | 66 | 502 | 502 | 3392 |
| multilingual German | 20 | 41 | 372 | 522 | 4031 |
| multilingual Spanish | 18 | 34 | 547 | 547 | 5752 |
| multilingual Vietnamese | 18 | 48 | 594 | 594 | 6592 |

### Unscreened rows by outcome

- failed/nav: 3
- failed/timeout: 3

## Reading

All four strata are native-language pages in the shapes of the Layer B multilingual stratum (Wikipedia and Wikimedia project pages, news and public-service home pages). Under max with the slot-wise multilingual checks, no screened page in any language produced a slot finding: 0/18 Arabic, 0/20 German, 0/18 Spanish and 0/18 Vietnamese, with zero-event 95 percent bounds of 0.0-17.6 for Arabic, Spanish and Vietnamese and 0.0-16.1 for German. No page was refused (0/74 screened); the other warnings are the existing max families (S6 medium 25 pages, S9 medium 71 pages, S11 low 3 pages). The six unscreened pages are three nav failures and three timeouts. The per-language false-positive rate of the new slot checks is therefore measured at zero on these 18 to 20 screened pages per language; vocabularies and severities are not tuned from the run, and no language was unmeasured.
