# SearXNG local stack

Pin: commit `66aa12c6f5fa1a76d4be1918c6c1cd296f18a749` (committed 2026-12-29); docs build at check `2026.12.29+66aa12c6f`; checked 2026-12-30.

Markers: `src` = pinned source, `doc` = docs.searxng.org (same build), `check` = live lookup, `inf` = inference. Links: [Sources](#sources).

## What SearXNG is and how a search flows

- Metasearch engine (AGPL-3.0-or-later) aggregating external services; no local web index or crawler; users are not tracked or profiled (`doc:About`, `src:search/__init__.py`, `src:search/processors/online.py`; `inf` for no index).
- Python Flask WSGI app `searx.webapp:app` (alias `application`), Jinja2/Flask-Babel UI, curl_cffi HTTP (`src:webapp.py`).
- UI and API share `GET`/`POST` `/` and `/search`. `format` defaults `html`; `html,csv,json,rss` are limited by `search.formats` (unlisted -> 403; unknown -> `html`); default `[html]` (`doc:Search API`, `src:webapp.py`, `src:settings.yml`).
- Pipeline: form -> `SearchQuery`; plugin pre-hooks; external bang or answerers may finish; else one Python thread per engine calls `engine.request`, HTTP via `searx.network`, parses with `engine.response`, joined until timeout. Errors can suspend engines (`src:webapp.py`, `src:search/__init__.py`, `src:search/processors/online.py`).
- `ResultContainer` deduplicates results by hash, merges fields/engines/positions, scores by engine weight and position, sorts and groups by category/template. JSON/CSV direct; RSS/HTML templates (`src:results.py`, `src:webapp.py`).

## Runtime layout and versioning

- Entrypoints: importing `searx.webapp` runs `init()`; `run()` is dev server; official entrypoint execs `/usr/local/searxng/.venv/bin/granian searx.webapp:app` (`src:webapp.py`, `src:container/entrypoint.sh`).
- Python env: `requirements.txt` pins runtime packages; `requirements-server.txt` pins Granian 2.8.10. Builder installs both into `uv venv`, prunes/compiles; runtime copies `.venv/` and `searx/` (`src:requirements-server.txt`, `src:container/Dockerfile`).
- Static/locales: prebuilt theme/templates in `searx/static` and `searx/templates`; compiled `.mo` in `searx/translations`; WhiteNoise serves `/static`; Dockerfile precompresses assets/bytecode (`src:webapp.py`, `src:container/Dockerfile`).
- Config: `SEARXNG_SETTINGS_PATH` (file or dir with `settings.yml`), else `/etc/searxng/settings.yml`, else packaged `searx/settings.yml`; `use_default_settings: true` merges overrides and engines (name/keep_only/remove); `limiter.toml`/`favicons.toml` use that dir (`src:settings_loader.py`, `src:limiter.py`, `src:favicons/__init__.py`).
- Cache: docs name `/var/cache/searxng`, but `DATA_CACHE`/`ENGINES_CACHE` default to SQLite `sxng_cache_<NAME>.db` in `tempfile.gettempdir()` (normally `/tmp`), opened in `init()`; SQLite WAL. `/var/cache/searxng` is used only when configured (e.g. `favicons.toml` `db_url`) (`src:webapp.py`, `src:cache.py`, `src:favicons/cache.py`; `doc:Docker`, `doc:Favicons`).
- Serving/logging: Granian is supported only in the container; options use `GRANIAN_*` (`doc:Granian`). uWSGI template loads `searx.webapp` (master, lazy-apps, single-interpreter, enable-threads, `${UWSGI_WORKERS:-%k}` workers, `${UWSGI_THREADS:-4}` threads, `http=${SEARXNG_INTERNAL_HTTP}`, `disable-logging=true`) (`src:uwsgi.ini`). SearXNG logs WARNING (debug: `SEARXNG_DEBUG_LOG_LEVEL`); Granian uses its defaults (`src:searx/__init__.py`; Granian README).
- Versioning: rolling `master`; `git show -s --date='format:%Y.%m.%d' --format='%cd+%h'`, `.0` -> `.`, `+dirty` if dirty except settings/brand; Docker tags use `-`; build freezes `version_frozen.py`. Pin: commit, docs `2026.12.29+66aa12c6f`, Docker tag `2026.12.29-66aa12c6f` (created 2026-12-29, revision full SHA, digest = `latest` at check). GitHub API `tags`/`releases` returned `[]` (`src:version.py`, `src:container/Dockerfile`; `check`).

## Official container and single-container embedding

- Image: `docker.io/searxng/searxng` on `docker.io/searxng/base:searxng`, exposes 8080; Granian env `GRANIAN_HOST=::`, `GRANIAN_PORT=8080`, `GRANIAN_INTERFACE=wsgi`, `GRANIAN_WEBSOCKETS=false`, `GRANIAN_BLOCKING_THREADS=4`; workers unset (default 1) (`src:container/Dockerfile`, Granian README; `check`).
- Ports: `server.port: 8888` and `server.bind_address: 127.0.0.1` defaults serve the dev app, not Granian; docs run `-p 8888:8080`; Compose maps `${SEARXNG_PORT:-8080}` both sides (`src:settings_defaults.py`, `src:webapp.py`, `src:container/docker-compose.yml`; `doc:server`).
- Compose: `core` plus `valkey` (`valkey/valkey:9-alpine`). `core` mounts `./core-config/` at `/etc/searxng` and a named volume at `/var/cache/searxng`; `.env` supports `SEARXNG_VERSION`, `SEARXNG_HOST`, `SEARXNG_PORT`. Valkey optional when `limiter:false`, `public_instance:false`, `valkey.url:false` (`src:container/docker-compose.yml`, `src:container/entrypoint.sh`, `src:limiter.py`; `doc:Docker`; `inf`).
- Entrypoint/env: docs: `$SEARXNG_*` settings, `$GRANIAN_*` options, `$FORCE_OWNERSHIP`. Entrypoint creates config from template if absent (replacing `ultrasecretkey`), aliases numeric `SEARXNG_PORT` to `GRANIAN_PORT`, execs Granian (`src:container/entrypoint.sh`; `doc:Docker`). Source envs include `SEARXNG_SETTINGS_PATH`, `SEARXNG_DEBUG`, `SEARXNG_PORT`, `SEARXNG_BIND_ADDRESS`, `SEARXNG_LIMITER`, `SEARXNG_PUBLIC_INSTANCE`, `SEARXNG_SECRET`, `SEARXNG_BASE_URL`, `SEARXNG_IMAGE_PROXY`, `SEARXNG_METHOD`, `SEARXNG_VALKEY_URL`; `search.formats` has no env override (`src:settings_defaults.py`, `src:settings_loader.py`).
- Sizes/support: docs example: 271 MB SearXNG, 144 MB base; at check compressed linux/amd64 layers: 104.1 MB (SearXNG), 56.4 MB (base). Docs: custom images not officially supported; no single-container guide (`doc:Docker`; `check`).
- Embedding (`inf`): bake pinned app, requirements rebuilt in target base (not `.venv` copied across distros/Python ABIs), static, locales and config; run Granian under s6 on `127.0.0.1:8888` (`GRANIAN_HOST=127.0.0.1`, `GRANIAN_PORT=8888`, wsgi, websockets false), readiness `/healthz`; audit/bypass entrypoint for read-only root because it may write/chown files.

## Footprint, startup and pitfalls

- No RAM minimum or startup time is published in checked docs/source. Startup (`inf`) imports Python, opens two SQLite caches, starts one Granian worker. For sharing with Firecrawl, expect tens to low hundreds of MiB and seconds; measure RSS and `/healthz`; 32 MiB tmpfs is planned. Granian suggests 1 worker per container; SearXNG warns extra workers raise resources and can affect bot detection (`doc:Granian`).
- Planned: `127.0.0.1:8888`, limiter/Valkey off, `formats: [html, json]`, tmpfs `/var/cache/searxng` 32 MiB, read-only root.
- Read-only cache: startup caches use `/tmp`; under read-only root set `TMPDIR=/var/cache/searxng` or mount writable `/tmp`. Favicon cache is `/tmp/faviconcache.db` unless `favicons.toml` sets `db_url` (`src:webapp.py`, `src:cache.py`, `src:favicons/cache.py`; `doc:Favicons`; `inf`).
- Config: bake `settings.yml` with `use_default_settings: true`, real `server.secret_key` (or `SEARXNG_SECRET`), `search.formats: [html, json]`, `limiter:false`, `public_instance:false`, `image_proxy:false`, `valkey.url:false`, `favicon_resolver:""`. Production exits while secret is `ultrasecretkey`; entrypoint writes config only if missing (`src:webapp.py`, `src:container/entrypoint.sh`; `inf`).
- Loopback/auth: use `GRANIAN_HOST=127.0.0.1`, `GRANIAN_PORT=8888`; `SEARXNG_BIND_ADDRESS` only affects dev server, entrypoint aliases only port. `/search` has no auth; loopback is the boundary (`src:webapp.py`, `src:container/entrypoint.sh`; `doc:server`; `inf`).
- Limiter: `limiter:true` needs Valkey; without it, logs an error and stays inactive. `public_instance:true` forces limiter, link token and image proxy and exits at startup without Valkey. Keep both false; `limiter.toml` loads without a filter (`src:limiter.py`; `doc:Limiter`).
- Metrics: default `enable_metrics:true` keeps in-process counters at `/stats`, `/stats/errors`; `/metrics` is 404 unless `enable_metrics` is true and `open_metrics` has a password, then requires Basic Auth; per worker, reset on restart (`src:webapp.py`, `src:settings.yml`, `src:metrics/models.py`).
- Favicons: default `favicon_resolver:""` disables external lookups. Enabling calls DuckDuckGo, allesedv, Google, Kagi or Yandex and uses a SQLite cache (default 50 MB, 30 days), above 32 MiB; keep disabled or set `db_url` under `/var/cache/searxng` and lower limits (`src:settings.yml`, `src:favicons/cache.py`; `doc:Favicons`; `inf`).
- Egress/autocomplete: searches require outbound curl_cffi. Set `outgoing.proxies` (HTTP/HTTPS/SOCKS URLs; round-robin; retries rotate proxy/source IP) and TLS via `outgoing.verify` or `SSL_CERT_FILE`/`SSL_CERT_DIR`; no env override. Default `autocomplete: duckduckgo` serves only `/autocompleter`; blank it if unused (`src:settings.yml`, `src:settings_defaults.py`; `doc:outgoing`; `inf`).

## Sources

Pinned sources:

- `requirements-server.txt`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/requirements-server.txt
- `searx/webapp.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/webapp.py
- `searx/settings_defaults.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings_defaults.py
- `searx/settings_loader.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings_loader.py
- `searx/settings.yml`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/settings.yml
- `searx/__init__.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/__init__.py
- `searx/search/__init__.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/search/__init__.py
- `searx/search/processors/online.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/search/processors/online.py
- `searx/results.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/results.py
- `searx/version.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/version.py
- `searx/limiter.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/limiter.py
- `searx/cache.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/cache.py
- `searx/favicons/cache.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/favicons/cache.py
- `searx/metrics/models.py`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/searx/metrics/models.py
- `container/Dockerfile`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/Dockerfile
- `container/entrypoint.sh`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/entrypoint.sh
- `container/docker-compose.yml`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/container/docker-compose.yml
- `uwsgi.ini`: https://github.com/searxng/searxng/blob/66aa12c6f5fa1a76d4be1918c6c1cd296f18a749/utils/templates/etc/uwsgi/apps-available/searxng.ini

Docs and checks:

- https://docs.searxng.org/user/about.html
- https://docs.searxng.org/dev/search_api.html
- https://docs.searxng.org/admin/installation-docker.html
- https://docs.searxng.org/admin/installation-granian.html
- https://docs.searxng.org/admin/settings/settings_server.html
- https://docs.searxng.org/admin/settings/settings_outgoing.html
- https://docs.searxng.org/admin/searx.limiter.html
- https://docs.searxng.org/admin/searx.favicons.html
- https://github.com/emmett-framework/granian/blob/v2.8.10/README.md
- https://api.github.com/repos/searxng/searxng/tags
- https://api.github.com/repos/searxng/searxng/releases
- https://hub.docker.com/r/searxng/searxng/tags
