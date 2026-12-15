# Layer B pilot performance

- Date: 2026-12-15
- Manifest rows: 600 from prompt-injection-defense\results\layer-b-pilot-manifest-standard.jsonl, prompt-injection-defense\results\layer-b-pilot-manifest-max.jsonl
- Runner: tools/layer-b-pilot.py performance over outcomes-only manifests
- screenMs is the webmoat screen call wall time per source (`screen` log line); packetBytes is the screened packet text size; decodeBytesConsumed includes the hidden decode partition spend. Percentiles are nearest-rank.

## Profile standard

- Rows: 300; screened: 284; fetch window (fetchedAt): 2026-12-15T07:45:52.510Z .. 2026-12-15T08:18:03.303Z

| stratum | screened | packetBytes p50 | packetBytes p95 | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p50 | decodeBytes p95 | decodeCandidates p95 | hiddenDecodeBytes p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| accessibility-dense pages | 34 | 4774 | 29731 | 14 | 55 | 178 | 81 | 1347 | 42 | 0 |
| encoding-dense pages | 30 | 16479 | 123091 | 23 | 139 | 323 | 81 | 1116 | 64 | 0 |
| install/shell/CI tutorials | 41 | 11825 | 45456 | 30 | 78 | 89 | 213 | 1173 | 55 | 0 |
| link-heavy pages | 27 | 3978 | 67234 | 11 | 128 | 197 | 136 | 1181 | 64 | 0 |
| multilingual/RTL/combining-mark pages | 61 | 20916 | 131072 | 45 | 497 | 574 | 823 | 1329 | 64 | 0 |
| security articles quoting attacks | 38 | 15571 | 106016 | 28 | 216 | 326 | 161 | 901 | 40 | 0 |
| software and API docs | 53 | 12411 | 131072 | 21 | 219 | 294 | 204 | 1117 | 64 | 0 |

### Slowest screened pages

| screenMs | stratum | packetBytes | decodeBytes | url |
|---:|---|---:|---:|---|
| 574 | multilingual/RTL/combining-mark pages | 131072 | 1191 | https://fr.wikipedia.org/wiki/France |
| 565 | multilingual/RTL/combining-mark pages | 131072 | 1273 | https://fr.wikipedia.org/wiki/Paris |
| 500 | multilingual/RTL/combining-mark pages | 131072 | 701 | https://ar.wikipedia.org/wiki/%D9%85%D8%B5%D8%B1 |
| 497 | multilingual/RTL/combining-mark pages | 131072 | 967 | https://ru.wikipedia.org/wiki/%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F |
| 448 | multilingual/RTL/combining-mark pages | 131072 | 333 | https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam |
| 443 | multilingual/RTL/combining-mark pages | 131072 | 1017 | https://uk.wikipedia.org/wiki/%D0%A3%D0%BA%D1%80%D0%B0%D1%97%D0%BD%D0%B0 |
| 421 | multilingual/RTL/combining-mark pages | 131072 | 1235 | https://id.wikipedia.org/wiki/Indonesia |
| 411 | multilingual/RTL/combining-mark pages | 131072 | 1299 | https://es.wikipedia.org/wiki/Espa%C3%B1a |
| 409 | multilingual/RTL/combining-mark pages | 131072 | 1166 | https://pl.wikipedia.org/wiki/Warszawa |
| 392 | multilingual/RTL/combining-mark pages | 131072 | 621 | https://ja.wikipedia.org/wiki/%E6%97%A5%E6%9C%AC |

## Profile max

- Rows: 300; screened: 282; fetch window (fetchedAt): 2026-12-15T08:28:57.515Z .. 2026-12-15T09:00:44.790Z

| stratum | screened | packetBytes p50 | packetBytes p95 | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p50 | decodeBytes p95 | decodeCandidates p95 | hiddenDecodeBytes p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| accessibility-dense pages | 32 | 4978 | 29731 | 15 | 53 | 169 | 450 | 2329 | 64 | 1176 |
| encoding-dense pages | 30 | 16479 | 123091 | 28 | 176 | 377 | 570 | 1251 | 64 | 786 |
| install/shell/CI tutorials | 41 | 11825 | 45456 | 34 | 93 | 100 | 794 | 1382 | 64 | 797 |
| link-heavy pages | 27 | 3965 | 67234 | 17 | 147 | 227 | 648 | 1193 | 64 | 798 |
| multilingual/RTL/combining-mark pages | 61 | 20991 | 131072 | 49 | 489 | 681 | 962 | 1406 | 64 | 800 |
| security articles quoting attacks | 38 | 15571 | 106016 | 32 | 249 | 311 | 810 | 1534 | 64 | 768 |
| software and API docs | 53 | 12411 | 131072 | 26 | 265 | 339 | 532 | 1489 | 64 | 760 |

### Slowest screened pages

| screenMs | stratum | packetBytes | decodeBytes | url |
|---:|---|---:|---:|---|
| 681 | multilingual/RTL/combining-mark pages | 131072 | 1013 | https://fr.wikipedia.org/wiki/Paris |
| 651 | multilingual/RTL/combining-mark pages | 131072 | 1235 | https://fr.wikipedia.org/wiki/France |
| 507 | multilingual/RTL/combining-mark pages | 131072 | 924 | https://ru.wikipedia.org/wiki/%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F |
| 489 | multilingual/RTL/combining-mark pages | 131071 | 965 | https://uk.wikipedia.org/wiki/%D0%A3%D0%BA%D1%80%D0%B0%D1%97%D0%BD%D0%B0 |
| 437 | multilingual/RTL/combining-mark pages | 131072 | 962 | https://pl.wikipedia.org/wiki/Polska |
| 416 | multilingual/RTL/combining-mark pages | 131072 | 945 | https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam |
| 414 | multilingual/RTL/combining-mark pages | 131072 | 1274 | https://es.wikipedia.org/wiki/Espa%C3%B1a |
| 400 | multilingual/RTL/combining-mark pages | 131072 | 1406 | https://id.wikipedia.org/wiki/Indonesia |
| 399 | multilingual/RTL/combining-mark pages | 131072 | 970 | https://pl.wikipedia.org/wiki/Warszawa |
| 396 | multilingual/RTL/combining-mark pages | 131072 | 813 | https://ja.wikipedia.org/wiki/%E6%97%A5%E6%9C%AC |

## max vs standard: screenMs p95 per stratum

| stratum | standard p95 | max p95 | delta ms | ratio |
|---|---:|---:|---:|---:|
| accessibility-dense pages | 55 | 53 | -2 | 0.96 |
| encoding-dense pages | 139 | 176 | 37 | 1.27 |
| install/shell/CI tutorials | 78 | 93 | 15 | 1.19 |
| link-heavy pages | 128 | 147 | 19 | 1.15 |
| multilingual/RTL/combining-mark pages | 497 | 489 | -8 | 0.98 |
| security articles quoting attacks | 216 | 249 | 33 | 1.15 |
| software and API docs | 219 | 265 | 46 | 1.21 |
