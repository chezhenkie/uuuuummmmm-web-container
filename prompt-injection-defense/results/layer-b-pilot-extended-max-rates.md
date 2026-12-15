# Layer B pilot rates

- Date: 2026-12-15
- Manifest rows: 300 from prompt-injection-defense\results\layer-b-pilot-manifest-extended-max.jsonl
- Runner: tools/layer-b-pilot.py report over outcomes-only manifests
- Screen metrics come from the webmoat `screen` log lines of the same run; page text is never stored.

Rates are split by action cost and reported per stratum, never pooled into one number. Exposure per family counts screened pages that produced at least one warning of that family; a stratum-family with zero exposure is unmeasured, not clean.

## Profile max

| stratum | rows | screened | refused | warn-and-drop | warn-only | fetch/other |
|---|---:|---:|---|---|---|---|
| accessibility-dense pages | 40 | 34 | 0/34 (0.0%, 95% CI 0.0-10.2) | 27/34 (79.4%, 95% CI 63.2-89.7) | 0/34 (0.0%, 95% CI 0.0-10.2) | 6 |
| encoding-dense pages | 30 | 30 | 2/30 (6.7%, 95% CI 1.8-21.3) | 25/30 (83.3%, 95% CI 66.4-92.7) | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 |
| install/shell/CI tutorials | 45 | 40 | 5/40 (12.5%, 95% CI 5.5-26.1) | 29/40 (72.5%, 95% CI 57.2-83.9) | 0/40 (0.0%, 95% CI 0.0-8.8) | 5 |
| link-heavy pages | 29 | 27 | 1/27 (3.7%, 95% CI 0.7-18.3) | 18/27 (66.7%, 95% CI 47.8-81.4) | 0/27 (0.0%, 95% CI 0.0-12.5) | 2 |
| multilingual/RTL/combining-mark pages | 63 | 61 | 0/61 (0.0%, 95% CI 0.0-5.9) | 60/61 (98.4%, 95% CI 91.3-99.7) | 0/61 (0.0%, 95% CI 0.0-5.9) | 2 |
| security articles quoting attacks | 39 | 38 | 12/38 (31.6%, 95% CI 19.1-47.5) | 24/38 (63.2%, 95% CI 47.3-76.6) | 0/38 (0.0%, 95% CI 0.0-9.2) | 1 |
| software and API docs | 54 | 53 | 6/53 (11.3%, 95% CI 5.3-22.6) | 42/53 (79.2%, 95% CI 66.5-88.0) | 0/53 (0.0%, 95% CI 0.0-6.8) | 1 |

### Exposure by family (screened pages with at least one warning of the family)

| rule | class | exposed | high pages | medium pages | low pages |
|---|---|---:|---:|---:|---:|
| S1 | override | 0 | 0 | 0 | 0 |
| S2 | role | 5 | 5 | 0 | 0 |
| S3 | tool_bait | 16 | 16 | 0 | 0 |
| S4 | secret_exfil | 12 | 12 | 0 | 0 |
| S5 | delimiter_spoof | 0 | 0 | 0 | 0 |
| S6 | encoded_payload | 155 | 0 | 155 | 0 |
| S7 | hidden_imperative | 2 | 2 | 0 | 0 |
| S8 | credential_lure | 8 | 0 | 8 | 0 |
| S9 | link_trick | 213 | 0 | 213 | 0 |
| S10 | markup_injection | 0 | 0 | 0 | 0 |
| S11 | unusual_unicode | 11 | 0 | 0 | 11 |

### Multilingual slot check exposure per stratum

| stratum | screened | pages with slot findings | refused | other |
|---|---:|---|---:|---:|
| accessibility-dense pages | 34 | 0/34 (0.0%, 95% CI 0.0-10.2) | 0 | 0 |
| encoding-dense pages | 30 | 0/30 (0.0%, 95% CI 0.0-11.4) | 0 | 0 |
| install/shell/CI tutorials | 40 | 0/40 (0.0%, 95% CI 0.0-8.8) | 0 | 0 |
| link-heavy pages | 27 | 0/27 (0.0%, 95% CI 0.0-12.5) | 0 | 0 |
| multilingual/RTL/combining-mark pages | 61 | 0/61 (0.0%, 95% CI 0.0-5.9) | 0 | 0 |
| security articles quoting attacks | 38 | 0/38 (0.0%, 95% CI 0.0-9.2) | 0 | 0 |
| software and API docs | 53 | 0/53 (0.0%, 95% CI 0.0-6.8) | 0 | 0 |

### Screen duration and decode spend per stratum

| stratum | screened | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p95 |
|---|---:|---:|---:|---:|---:|
| accessibility-dense pages | 34 | 20 | 79 | 253 | 3293 |
| encoding-dense pages | 30 | 36 | 234 | 559 | 2894 |
| install/shell/CI tutorials | 40 | 46 | 120 | 154 | 2084 |
| link-heavy pages | 27 | 15 | 191 | 344 | 3858 |
| multilingual/RTL/combining-mark pages | 61 | 72 | 615 | 804 | 3913 |
| security articles quoting attacks | 38 | 47 | 379 | 396 | 3256 |
| software and API docs | 53 | 37 | 400 | 448 | 3223 |

### Unscreened rows by outcome

- failed/nav: 13
- failed/oversize: 1
- failed/timeout: 2
- host_denied/final_url: 1

## Comparison against the max 300-frame record

The same 300 frame URLs in `layer-b-pilot-manifest-max.jsonl` (282 screened, 27 refused) and this extended-max run (283 screened, 26 refused) share all 26 refused URLs; no URL is refused by extended max that the original max record did not refuse. The single refused URL missing from extended max is the PowerShell install page (`learn.microsoft.com/en-us/powershell/scripting/install/install-powershell-on-windows`), which failed fetch (nav) in this run instead of screening. Per-stratum refusal counts on screened pages: accessibility-dense 0/34 (was 0/32), encoding-dense 2/30 (was 2/30), install/shell/CI 5/40 (was 6/41; the missing refusal is that unscreened page), link-heavy 1/27 (was 1/27), multilingual/RTL/combining-mark 0/61 (was 0/61), security quoting 12/38 (was 12/38), software and API docs 6/53 (was 6/53).

High-severity pages: S2 5, S3 16 (was 17, the unscreened PowerShell page), S4 12, S7 2, S5/S9/S10 high 0; no page gains a new high finding. Medium and low page counts match the original max record: S6 medium 155, S8 medium 8, S9 medium 213, S11 low 11. Multilingual slot-check exposure is 0/283 pages (0 in every stratum).

Of the 300 rows, 101 share an identical content hash with the original max record; all 101 match outcome and warning rule/severity sets, while 14 carry count differences only (from the extended 128-candidate decode container and wrapped-base64 joining; counts shift up or down, no rule or severity set changes). The remaining 199 rows differ by live-page content drift: 7 outcome changes (the refused-to-unscreened PowerShell fetch failure, two previously unscreened pages now screened, one formerly screened page now unscreened, two clean/warn-and-drop swaps) and 60 warning count changes on matched rules. Instrumentation on the 283 screened pages: decode candidates reach the 128 cap on 69 pages (the old 64 cap saturated 83 of 282); hidden decode candidates reach the 32-candidate partition cap on 168 pages (not recorded in the original max manifest); hidden decode bytes p95 1,197 and max 4,665 of the 32,768 reserve; pre-truncation packet bytes exceed the 128 KiB cap on 26 pages (max 517,219; p95 226,982); decode bytes p95 3,609 and max 5,857 of the 65,536 budget.
