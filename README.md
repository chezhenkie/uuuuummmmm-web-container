# web-container

Screened web access for agents. An agent sends `gatehouse` a question and up to five URLs. `gatehouse` forwards the task to webmoat, which sends it to a disposable Docker or Podman container running Firecrawl, which includes Playwright, with ungoogled Chromium and Firefox. Firecrawl fetches and converts the pages; webmoat screens the returned text, makes the model call and builds the record; `gatehouse` returns a short, quotation-led record.

[![Map of the web-container processes, crates and protocols](docs/assets/web-container-part-shot.png)](https://chezhenkie.github.io/uuuuummmmm-web-container/)

[Open the full map](https://chezhenkie.github.io/uuuuummmmm-web-container/)

## Documents

- [specsheet overview](docs/specsheet/00-overview.md)
- [webmoat specification](docs/specsheet/02-webmoat.md)
- [gatehouse specification](docs/specsheet/03-gatehouse.md)
- [Firecrawl container specification](docs/specsheet/04-firecrawl-container.md)
- [decision record](AGENT-NOTES-WEBCONTAINER.md)
- [system plan](docs/specsheet/01-system-plan.md)
- [browser runtime note](docs/specsheet/05-browser-runtime.md)
- [prompt injection defense specification](docs/specsheet/06-prompt-injection-defense.md)
- [prompt injection defense methods](injection-defense-methods.md)
- [architecture audit](audit/architecture-audit.md)
- [prompt injection defense](prompt-injection-defense/README.md)

## Checks

`python tools/check-docs.py` (on Linux, `python3 tools/check-docs.py`) checks that text files are ASCII, that relative links resolve, and that plain names are used. The same check runs in CI.

## License

MIT. See [LICENSE](LICENSE).
