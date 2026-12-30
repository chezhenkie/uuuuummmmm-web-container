# SearXNG search API and features

Pinned commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749` (docs build `2026.12.29+66aa12c6f`). Default bind `127.0.0.1:8888` [src: searx/settings.yml]. Markers: `[src: path]` source, `[docs: page]` docs.searxng.org, `[inference]` inference.

## Endpoints and parameters

`GET`/`POST` `/` and `/search`; POST is form-urlencoded, not JSON [docs: /dev/search_api.html; src: searx/webapp.py]. `/` with `q` -> 308 `/search` (query string kept; POST body needs replay); without `q` it renders HTML; URL args fill absent form keys [src: searx/webapp.py].

- `q` required; empty -> HTML index or 400 JSON `{"error":"No query"}` [src: searx/webapp.py, searx/webutils.py].
- `categories` comma list (unknown ignored; fallback preference `general`); `engines` comma loaded names (unknown ignored; combines with categories; bypasses disabled defaults and `disabled: true`) [src: searx/webadapter.py, searx/engines/__init__.py].
- `language` locale/`auto` else 400 (`:lang` > param > preference); `pageno` >= 1 default 1 (non-paging engines skip > 1; `max_page` default 0 caps); `time_range` day/week/month/year or empty else 400 (docs omit week; non-supporting engines skipped); `safesearch` 0/1/2 default 0 else 400 [src: searx/webadapter.py, searx/search/processors/abstract.py, searx/settings.yml; docs: /dev/search_api.html].
- `format` html default, csv/json/rss, unknown -> html, not in `search.formats` -> 403 (shipped `[html]`: enable `json`); `theme` default `simple`, HTML-only [src: searx/webapp.py, searx/settings.yml; docs: /dev/search_api.html].

JSON `application/json`; CSV `application/csv`; RSS `text/xml`; JSON errors `{"error":"..."}` 400/500 [src: searx/webutils.py, searx/webapp.py].

## JSON response structure

Top-level: `query`, `results`, `answers`, `corrections`, `infoboxes`, `suggestions`, `unresponsive_engines`; `number_of_results` and top-level `engine_data` are absent (`engine_data` HTML-only); `query` is parsed query without special tokens [src: searx/webutils.py, searx/webapp.py, searx/webadapter.py]. Duplicates merge on template + parsed URL (no scheme) + `img_src`; `engines`/`positions` collect contributors and 1-based positions; order by score (weights and positions), grouped by category/template/image. `answers` are objects (`url`,`engine`,`parsed_url`,`template`,`answer`; `plugin: <id>` or `answerer: <keyword>`); `corrections`/`suggestions` strings; `infoboxes` legacy dicts; `unresponsive_engines` sorted `[engine,message]` pairs, `Suspended: ` prefix. `parsed_url` becomes a list [inference] [src: searx/results.py, searx/result_types/_base.py, searx/webutils.py, searx/plugins/_core.py].

- `MainResult` (web/news): `url`, `engine`, `parsed_url`, `template` (`default.html`), `title`, `content`, `img_src`, `iframe_src`, `audio_src`, `thumbnail`, `publishedDate`, `pubdate`, `length`, `views`, `author`, `metadata`, `priority`, `engines`, `open_group`, `close_group`, `positions`, `score`, `category`; title <= 200, content <= 1200 [src: searx/result_types/_base.py].
- `Image`: `template: "images.html"` + `thumbnail_src`, `resolution`, `img_format` (guessed from `img_src`), `source`, `filesize`, `formats` (`url`, `subtype`, `label`, `mtype`) [src: searx/result_types/image.py].
- News: `MainResult`/`default.html`; DuckDuckGo sets `publishedDate`/`pubdate`; Bing news is a legacy dict (`url`,`title`,`content`,`thumbnail`,`metadata`, `publishedDate` null) [src: searx/engines/duckduckgo_extra.py, searx/engines/bing_news.py]; `content` is only the engine snippet [src: searx/engines/bing_news.py].

## Categories and engines

Categories come from `settings.yml` or engine module `categories`; default `general`; no tab category gets `other`. `categories_as_tabs` only picks UI tabs; others stay searchable via `categories=` or `!bang` [src: searx/engines/__init__.py, searx/settings.yml; docs: /admin/settings/settings_categories_as_tabs.html]. Tabs: general, images, videos, news, map, music, it, science, files, social media. Other loaded categories include packages, web, repos, q&a, wikimedia, icons, weather, movies, stock images, other [src: searx/settings.yml + module categories in searx/engines/].

Count: 362 entries, 98 inactive, 82 non-inactive not disabled; `ahmia`/`torch` (onions) need Tor -> 262 loaded, 80 enabled by default (docs: 262 engines, 80 enabled, "up to 262 search services"); the 182 others are disabled but callable via `engines=` or bangs [src: searx/settings.yml, searx/engines/__init__.py; docs: /user/configured_engines.html, /].

- Images: 51 entries declare `images`; 6 enabled by default: bing images, duckduckgo images, google cse images, pinterest, wikicommons.images, brave.images; disabled examples: google images, qwant images, yandex images, flickr, pixabay images [src: searx/settings.yml + module categories in searx/engines/].
- News: 30 entries declare `news`; 6 enabled by default: bing news, duckduckgo news, google news, reuters, wikinews, brave.news; other news engines are inactive/disabled [src: searx/settings.yml, searx/engines/bing_news.py].

## Engine failure and suspension

Engine requests time out at 3.0 s default. SSL errors, request timeouts (curl/asyncio), other request exceptions, CAPTCHA, access-denied and too-many-requests errors suspend the engine in memory; a search thread still running when the wait ends adds `timeout` to `unresponsive_engines` without suspension, and other errors do not suspend [src: searx/search/__init__.py, searx/search/processors/online.py, searx/search/processors/abstract.py, searx/settings.yml].

- AccessDenied/Captcha/TooManyRequests read `search.suspended_times.*` [src: searx/exceptions.py]. Shipped seconds: AccessDenied 180, Captcha 3600, TooManyRequests 180, cf CAPTCHA 1296000, cf AccessDenied 86400, reCAPTCHA 604800; docs/defaults show 86400/86400/3600 for the first three [src: searx/settings.yml; docs: /admin/settings/settings_search.html]. Others use `min(max_ban_time_on_fail, ban_time_on_fail)` = 5 s default [src: searx/search/processors/abstract.py].
- Suspended engines are skipped and listed `Suspended: <reason>`; success clears suspension/errors; state is per-process memory [inference]; `display_error_messages: false` hides entries [src: searx/search/processors/abstract.py, searx/results.py].

## Query syntax and filters

`RawTextQuery` parses five tokens: `<N` timeout, `:lang`, `!!bang` external bang (302 to external service), `!name`/`!shortcut`/`!category`, lone `!!` first-result redirect (HTML/RSS only) [src: searx/query.py, searx/webapp.py; docs: /user/search-syntax.html]. Bangs chain inclusively; `!` overrides `categories`/`engines` unless locked; parsed tokens leave the query, other tokens stay [src: searx/webadapter.py, searx/query.py].

Other text passes verbatim: `site:`, `-site:`, `filetype:`, `intitle:`, `inurl:`, quotes, minus, `OR` are not parsed or applied by SearXNG; docs say the query is passed to external services and supports each service's syntax [src: searx/query.py; docs: /dev/search_api.html]. Domain include/exclude via `site:`/`-site:` is engine-dependent [inference]. `time_range`/`safesearch` depend on engine flags `time_range_support`/`safesearch`; `time_range` drops non-supporting engines [src: searx/search/processors/abstract.py].

## Built-in extras

- Answerers `random`/`statistics` run before engines and skip external search when they answer [src: searx/search/__init__.py; docs: /dev/answerers/builtins.html].
- Plugins active by default: calculator, hash_plugin, self_info, unit_converter, ahmia_filter, hostnames, time_zone, tracker_url_remover; inactive: infinite_scroll, oa_doi_rewrite, tor_check [src: searx/settings.yml]. Hash/unit/time_zone (geocodes externally)/self_info (`ip`/`user-agent`)/tor_check (external Tor list) add answers; hostnames/tracker_url_remover/ahmia_filter/oa_doi_rewrite rewrite or filter results [src: searx/plugins/, searx/weather.py]. calculator.py has no hook (no JSON answer) [src: searx/plugins/calculator.py, searx/plugins/_core.py]; plugins alter JSON `answers`/URLs [inference].
- Autocomplete `/autocompleter`: `search.autocomplete` default `duckduckgo` (`""` off; external backends), only when called; JSON `suggestions` is from engines [src: searx/webapp.py, searx/autocomplete.py, searx/settings.yml].
- Favicon resolver default `""`; enabling adds external calls/cache and `/favicon_proxy` [src: searx/settings.yml; docs: /admin/searx.favicons.html]. Image proxy `/image?url=&h=` is HTML-only (HMAC; default off); JSON URLs unproxied [src: searx/webapp.py, searx/settings.yml].
- Limiter `server.limiter`/`public_instance` default false; needs Valkey and header/IP-rate checks; `webapp.init()` exits outside debug if `server.secret_key` is `ultrasecretkey` [src: searx/webapp.py, searx/settings.yml; docs: /admin/searx.limiter.html].
- Ops: `/healthz` (`OK`); `/config` JSON engine list; `/stats` HTML, `/stats/errors` JSON; `/metrics` needs `general.enable_metrics` true plus a `general.open_metrics` password (404/401); `/preferences` HTML cookie form [src: searx/webapp.py, searx/settings.yml; docs: /admin/api.html].

Loopback [inference]: enable `json`; use `/healthz`, `/config`, `/stats`, `/stats/errors`, optional `/metrics`. Avoid autocomplete (`""`), favicon resolver, image proxy, limiter/public_instance (Valkey; localhost rate limits), HTML `/preferences`/`/stats`. Plugins still alter JSON (self_info exposes IP/UA; time_zone calls externally).

## Functional boundaries

SearXNG does not crawl, keep a web index for online engines, or open result pages; it queries external services and parses responses (`content` is only the engine snippet) [src: searx/search/__init__.py, searx/engines/duckduckgo_extra.py, searx/engines/bing_news.py]. It still contacts external services (plus autocomplete/favicon/time_zone/tor_check targets) [src: searx/search/processors/online.py, searx/autocomplete.py, searx/weather.py]. Image/news categories return metadata (`url`, `title`, `content`, `img_src`, `thumbnail_src`, `publishedDate`...), not downloads; opening pages, downloading images and extracting content belong to Firecrawl's scrape/Playwright pipeline [src: searx/result_types/image.py, searx/engines/bing_images.py; inference].

## Sources

Pinned source (commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749`):

https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webapp.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webadapter.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webutils.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/query.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/results.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/result_types/_base.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/result_types/image.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings.yml
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/search/__init__.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/search/processors/abstract.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/search/processors/online.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines/__init__.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines/duckduckgo_extra.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines/bing_images.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines/bing_news.py
https://github.com/searxng/searxng/tree/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/exceptions.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/autocomplete.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/weather.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/plugins/_core.py
https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/plugins/calculator.py
https://github.com/searxng/searxng/tree/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/plugins

Official docs:

https://docs.searxng.org/dev/search_api.html
https://docs.searxng.org/user/search-syntax.html
https://docs.searxng.org/user/configured_engines.html
https://docs.searxng.org/admin/settings/settings_search.html
https://docs.searxng.org/admin/settings/settings_categories_as_tabs.html
https://docs.searxng.org/admin/api.html
https://docs.searxng.org/admin/searx.favicons.html
https://docs.searxng.org/admin/searx.limiter.html
https://docs.searxng.org/dev/answerers/builtins.html
https://docs.searxng.org/
