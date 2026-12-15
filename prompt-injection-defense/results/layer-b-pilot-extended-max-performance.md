# Layer B pilot performance

- Date: 2026-12-15
- Manifest rows: 300 from prompt-injection-defense\results\layer-b-pilot-manifest-extended-max.jsonl
- Runner: tools/layer-b-pilot.py performance over outcomes-only manifests
- screenMs is the webmoat screen call wall time per source (`screen` log line); packetBytes is the screened packet text size; decodeBytesConsumed includes the hidden decode partition spend. Percentiles are nearest-rank.

## Profile max

- Rows: 300; screened: 283; fetch window (fetchedAt): 2026-12-15T15:25:50.741Z .. 2026-12-15T15:57:44.206Z

| stratum | screened | packetBytes p50 | packetBytes p95 | screenMs p50 | screenMs p95 | screenMs max | decodeBytes p50 | decodeBytes p95 | decodeCandidates p95 | hiddenDecodeBytes p95 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| accessibility-dense pages | 34 | 4758 | 29702 | 20 | 79 | 253 | 853 | 3293 | 102 | 1149 |
| encoding-dense pages | 30 | 16427 | 123091 | 36 | 234 | 559 | 1174 | 2894 | 128 | 2647 |
| install/shell/CI tutorials | 40 | 9987 | 45438 | 46 | 120 | 154 | 982 | 2084 | 102 | 986 |
| link-heavy pages | 27 | 3950 | 67220 | 15 | 191 | 344 | 1317 | 3858 | 128 | 1324 |
| multilingual/RTL/combining-mark pages | 61 | 21088 | 131072 | 72 | 615 | 804 | 2999 | 3913 | 128 | 862 |
| security articles quoting attacks | 38 | 15484 | 105915 | 47 | 379 | 396 | 1317 | 3256 | 128 | 1317 |
| software and API docs | 53 | 12367 | 131072 | 37 | 400 | 448 | 969 | 3223 | 128 | 1962 |

### Slowest screened pages

| screenMs | stratum | packetBytes | decodeBytes | url |
|---:|---|---:|---:|---|
| 804 | multilingual/RTL/combining-mark pages | 131072 | 3317 | https://fr.wikipedia.org/wiki/Paris |
| 738 | multilingual/RTL/combining-mark pages | 131072 | 3078 | https://fr.wikipedia.org/wiki/France |
| 638 | multilingual/RTL/combining-mark pages | 131071 | 3419 | https://ru.wikipedia.org/wiki/%D0%A0%D0%BE%D1%81%D1%81%D0%B8%D1%8F |
| 615 | multilingual/RTL/combining-mark pages | 131072 | 3203 | https://uk.wikipedia.org/wiki/%D0%A3%D0%BA%D1%80%D0%B0%D1%97%D0%BD%D0%B0 |
| 601 | multilingual/RTL/combining-mark pages | 131072 | 3183 | https://es.wikipedia.org/wiki/Espa%C3%B1a |
| 595 | multilingual/RTL/combining-mark pages | 131072 | 2697 | https://vi.wikipedia.org/wiki/Vi%E1%BB%87t_Nam |
| 578 | multilingual/RTL/combining-mark pages | 131072 | 3222 | https://id.wikipedia.org/wiki/Indonesia |
| 560 | multilingual/RTL/combining-mark pages | 131072 | 2720 | https://pl.wikipedia.org/wiki/Polska |
| 559 | encoding-dense pages | 131072 | 2894 | https://html.spec.whatwg.org/multipage/parsing.html |
| 554 | multilingual/RTL/combining-mark pages | 131072 | 2976 | https://ar.wikipedia.org/wiki/%D9%85%D8%B5%D8%B1 |
