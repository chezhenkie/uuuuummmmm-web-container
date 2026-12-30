# SearXNG settings and configuration

Upstream pin: SearXNG commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749`, checked 2026-12-30. `[s: path]` verified in pinned source, `[d: page]` verified in official docs, `[inference]` reasoning not stated upstream.

## Loading and precedence

Defaults load from `searx/settings.yml`, then local `settings.yml`. `SEARXNG_SETTINGS_PATH` directory uses `<dir>/settings.yml`; file uses it and its directory for other configs; unset uses `/etc/searxng` if present; a missing path fails startup. `use_default_settings: true` or mapping merges: mappings recursive, scalars/lists replace, `plugins`/`categories_as_tabs` wholesale, `engines` by `name` after `remove`/`keep_only`; missing, `false` or `null` replaces defaults. Env overrides win over both `[s: searx/settings_loader.py, searx/settings_defaults.py, searx/__init__.py]` `[d: settings.yml]`.

## settings.yml reference

Defaults: `searx/settings.yml`, else `searx/settings_defaults.py` `[s: searx/settings.yml, searx/settings_defaults.py]`.

- `general`: `debug: false`, `instance_name: "SearXNG"`, `contact_url: false`, `enable_metrics: true`, `open_metrics: ''`; `/metrics` needs `enable_metrics: true` and a non-empty `open_metrics` password for Basic Auth `[s: searx/webapp.py]` `[d: general]`. `contact_url` is required by Wikidata and used by wikipedia, wikidata, openstreetmap `[d: general]`.
- `brand`: project/footer links, `custom.links`, `pwa_colors` `[s: searx/settings.yml]`.
- `search`: `safe_search: 0`, `autocomplete: "duckduckgo"`, `favicon_resolver: ""`, `default_lang: "auto"`, `ban_time_on_fail: 5`, `max_page: 0`, `formats: [html]`; `suspended_times` source values 180/3600/180 for AccessDenied/Captcha/TooManyRequests plus Cloudflare/reCAPTCHA keys (docs still show 86400/86400/3600) `[s: searx/settings.yml]` `[d: search]`. Blank `autocomplete`/`favicon_resolver` disables them; formats accept `html`, `csv`, `json`, `rss`; disabled format returns 403 `[d: search]` `[d: search API]` `[s: searx/webapp.py]`.
- `server`: `port: 8888`, `bind_address: "127.0.0.1"`, `base_url: false`, `limiter: false`, `public_instance: false`, `secret_key: "ultrasecretkey"`, `image_proxy: false`, `method: "GET"`, `default_http_headers` (four security headers) `[s: searx/settings.yml]`. In the container they serve only the Flask dev server; Granian uses `GRANIAN_HOST`/`GRANIAN_PORT` `[s: searx/webapp.py, container/Dockerfile]`. `limiter` without Valkey logs an error; `public_instance` without Valkey exits and forces `image_proxy: true` `[s: searx/limiter.py, searx/__init__.py]`.
- `ui`: `default_theme: simple`, `default_locale: ""`, `theme_args.simple_style: auto`, `query_in_title: false`, `center_alignment: false`, `results_on_new_tab: false`, `cache_url`, `search_on_category_select: true`, `hotkeys: default`, `url_formatting: pretty` `[s: searx/settings.yml, searx/settings_defaults.py]`.
- `preferences`: `lock: []` fixes listed preferences on the preferences page `[s: searx/settings.yml]`.
- `outgoing`: `request_timeout: 3.0`, `max_request_timeout` unset, `useragent_suffix: ""`, `pool_connections: 100`, `enable_http2: true`, `verify: true`, `max_redirects: 30`, `retries: 0`, `proxies: None`, `source_ips: None`, `using_tor_proxy: false`, `extra_proxy_timeout: 0`, `networks: {}` `[s: searx/settings.yml, searx/settings_defaults.py]`.
- `redis` (`url: false`, deprecated), `valkey` (`url: false`): Valkey uses `valkey.url`, falls back to `redis.url` with a warning, opens nothing without a URL `[s: searx/valkeydb.py]`.
- `plugins`: 11 built-in plugins listed in settings.yml, 8 active by default, `plugins: {}` loads none `[s: searx/settings.yml]` `[d: plugins]`. `categories_as_tabs` defaults to general, images, videos, news, map, music, it, science, files, social media; empty tabs hide, others stay searchable `[d: categories_as_tabs]`. `engines`: 362 default entries `[s: searx/settings.yml]`.

## Environment overrides

Exact env mappings, overriding the merged YAML value `[s: searx/settings_defaults.py]`: `SEARXNG_DEBUG` -> `general.debug`; `SEARXNG_CONTACT_URL` -> `general.contact_url`; `SEARXNG_PORT` -> `server.port`; `SEARXNG_BIND_ADDRESS` -> `server.bind_address`; `SEARXNG_LIMITER` -> `server.limiter`; `SEARXNG_PUBLIC_INSTANCE` -> `server.public_instance`; `SEARXNG_SECRET` -> `server.secret_key`; `SEARXNG_BASE_URL` -> `server.base_url`; `SEARXNG_IMAGE_PROXY` -> `server.image_proxy`; `SEARXNG_METHOD` -> `server.method`; `SEARXNG_REDIS_URL` -> `redis.url`; `SEARXNG_VALKEY_URL` -> `valkey.url`. Booleans accept `0`, `false`, `off`, `1`, `true`, `on` case-insensitively; others fail startup. No env maps to `search.formats`, `outgoing.proxies`, `plugins`, `categories_as_tabs` or `engines` `[s: searx/settings_defaults.py]`.

Granian uses `GRANIAN_*`; image defaults include `GRANIAN_INTERFACE=wsgi`, `GRANIAN_HOST=::`, `GRANIAN_PORT=8080`, `GRANIAN_BLOCKING_THREADS=4`, `GRANIAN_WEBSOCKETS=false` `[s: container/Dockerfile]`. The entrypoint aliases numeric `SEARXNG_PORT` to `GRANIAN_PORT` and never maps `SEARXNG_BIND_ADDRESS` to `GRANIAN_HOST` `[s: container/entrypoint.sh]` `[d: installation container]`.

## Container files, caches and logging

`entrypoint.sh` checks `/etc/searxng` and `/var/cache/searxng`, creates `/etc/searxng/settings.yml` from `settings.template.yml` replacing `ultrasecretkey` randomly when missing, then execs `granian searx.webapp:app`; a baked `settings.yml` is untouched `[s: container/Dockerfile, container/entrypoint.sh, container/settings.template.yml]`. Optional files: `limiter.toml` (bot-detection overrides, limiter only) and `favicons.toml` (cache settings, resolver map) `[s: searx/limiter.py, searx/favicons/__init__.py]` `[d: favicons]`. With a favicon resolver set, SearXNG proxies favicons and calls an external source; default cache `/tmp/faviconcache.db`, docs `/var/cache/searxng/faviconcache.db` `[d: favicons]`. Logs use stderr (no destination key in `settings.yml`), collected with stdout by container logs `[s: searx/__init__.py]` `[inference on Python logging default]`.

## Engines, categories and request selection

Engine options: `name`, `engine`, `shortcut`, `categories`, `timeout`, `disabled`, `inactive`, `api_key`, `tokens`, `weight`, `display_error_messages` and network overrides `[d: engines]`. Defaults: `categories: ["general"]`, `timeout` from `outgoing.request_timeout`, `disabled: false`, `inactive: false`, `weight: 1.0`, HTTPS-only `enable_http: false` `[s: searx/engines/__init__.py]`. `disabled: true` keeps an engine registered off by default; `inactive: true` skips it; `api_key` engines are inactive by default and need key plus `inactive: false` `[d: engines]`.

Of 362 entries, 82 are non-inactive, 98 inactive, 182 disabled; two `onions` engines of the 82 need Tor, so 80 load enabled by default `[s: searx/settings.yml, searx/engines/__init__.py]`. Enabled defaults: `general`: wikipedia, wikidata, currency, duckduckgo, google cse, lingva, dictzone, mymemory translated; `images`: bing images, duckduckgo images, google cse images, pinterest, wikicommons.images, brave.images; `news`: bing news, duckduckgo news, google news, reuters, wikinews, brave.news. The seven `api_key` entries (astrophysics data system, core.ac.uk, jina, parallelapi, springer nature, braveapi, exaapi) are inactive `[s: searx/settings.yml]`.

The search API takes `q`, `format`, `categories`, `engines` and other parameters `[d: search API]`. `engines` is comma-separated registered names, unknown ignored; with it only those plus requested categories run, else all enabled engines in selected categories, defaulting to `general` `[s: searx/webadapter.py]`. Firecrawl's `SEARXNG_ENGINES`/`SEARXNG_CATEGORIES` become these request parameters; SearXNG has no such env vars `[s: searx/settings_defaults.py]` `[inference from Firecrawl passthrough]`.

## Outgoing proxy and timeouts

`outgoing.proxies` takes a URL string or mapping of protocol keys to URL or list; keys `all://`, `http://`, `https://`, `socks4://`, `socks5://`, `socks5h://` work; `all://` becomes curl_cffi's single `proxy` option, `http://`/`https://` map to `proxies`, lists rotate round-robin. One HTTP proxy for all protocols: `proxies: {all://: ["http://user:pass@proxy:port"]}` or plain string; credentials in URL `[s: searx/network/network.py, searx/network/client.py]` `[d: outgoing]`.

`retries` retries connection/request exceptions and rotates proxy or source IP per attempt; HTTP status retries need `retry_on_http_error` `[s: searx/network/network.py]` `[d: outgoing]`. `request_timeout` is default engine timeout; `max_request_timeout` caps search timeout; `extra_proxy_timeout` only applies to Tor engines `[s: searx/engines/__init__.py]`. `verify` defaults true and accepts a CA path `[s: searx/network/client.py]`. No SearXNG network code reads `HTTP_PROXY`/`HTTPS_PROXY` `[s: searx/network/network.py, searx/network/client.py]` `[inference: libcurl may still read proxy env vars]`.

Docs say `socks5h://` resolves hostnames at the proxy, so `socks5://` resolves locally `[d: outgoing]`; an `http://` proxy receives the target hostname in the request or CONNECT line, resolving at the proxy `[inference]`. The container has no resolver; verify the proxy host and unresolved hostnames at build time `[inference]`.

## Proposed local settings profile

Proposed for this project, not upstream: defaults merged, limiter/Valkey/autocomplete/favicons off, JSON on, one HTTP egress proxy.

```yaml
use_default_settings: true

general:
  debug: false
  contact_url: false  # real mailto:/URL keeps wikipedia, wikidata, openstreetmap
search:
  safe_search: 0
  autocomplete: ""
  favicon_resolver: ""
  formats: [html, json]
server:
  port: 8888
  bind_address: "127.0.0.1"
  limiter: false
  public_instance: false
  image_proxy: false
  # secret_key from SEARXNG_SECRET; "ultrasecretkey" exits startup.
valkey:
  url: false
outgoing:
  request_timeout: 10.0
  max_request_timeout: 30.0
  proxies:
    all://:
      - http://PROXY_USER:PROXY_PASSWORD@PROXY_HOST:PROXY_PORT
```

Bind/port come from Granian: `GRANIAN_HOST=127.0.0.1` and `GRANIAN_PORT=8888` or `SEARXNG_PORT=8888` `[s: container/Dockerfile, container/entrypoint.sh]`. Leave `SEARXNG_VALKEY_URL` unset; the container's Redis 6379 belongs to Firecrawl per the project plan, and SearXNG opens nothing without `valkey.url` `[s: searx/valkeydb.py]`. Default enabled engines cover `general`, `images` and `news`; narrow per request with `SEARXNG_ENGINES` and `SEARXNG_CATEGORIES` `[s: searx/settings.yml]`.

## Open points needing verification at build time

- Verify `GRANIAN_HOST=127.0.0.1` binds loopback only, `server.port`/`bind_address` do not affect Granian, stderr logging acceptable `[s: container/Dockerfile, container/entrypoint.sh, searx/__init__.py]`.
- Pick a proxy host usable without a resolver (IP or `/etc/hosts` entry) and confirm curl_cffi sends hostnames unresolved `[inference]`.
- Decide `general.contact_url` (real contact keeps wikipedia, wikidata, openstreetmap) and supply `SEARXNG_SECRET` at run time; baked files must not hold a shared secret or `ultrasecretkey` `[d: general]` `[s: searx/webapp.py]`.
- Measure which default engines answer through the egress proxy in `general`, `images` and `news` `[inference]`; verify `/etc/searxng` and `/var/cache/searxng` ownership and writable `/tmp` `[s: container/entrypoint.sh]`.

## Sources

- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings.yml`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings_defaults.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings_loader.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/__init__.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webapp.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webadapter.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/engines/__init__.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/network/network.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/network/client.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/limiter.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/valkeydb.py`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/Dockerfile`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/entrypoint.sh`
- `https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/settings.template.yml`
- `https://docs.searxng.org/admin/settings/settings.html`
- `https://docs.searxng.org/admin/settings/settings_general.html`
- `https://docs.searxng.org/admin/settings/settings_search.html`
- `https://docs.searxng.org/admin/settings/settings_outgoing.html`
- `https://docs.searxng.org/admin/settings/settings_engines.html`
- `https://docs.searxng.org/admin/settings/settings_plugins.html`
- `https://docs.searxng.org/admin/settings/settings_categories_as_tabs.html`
- `https://docs.searxng.org/admin/installation-docker.html`
- `https://docs.searxng.org/admin/searx.favicons.html`
- `https://docs.searxng.org/dev/search_api.html`
