# web-container

Screened web access for agents. An agent sends `web-agent` a question and up to five URLs. `web-agent` forwards the task to webmoat, which sends it to a disposable container running Playwright with ungoogled Chromium or Firefox. The container fetches the pages; webmoat screens the returned text, makes the model call and builds the record; `web-agent` returns a short, quotation-led record. Firecrawl is deferred.

[![Map of the web-container processes, crates and protocols](docs/assets/web-container-part-shot.png)](https://chezhenkie.github.io/uuuuummmmm-web-container/)

[Open the full map](https://chezhenkie.github.io/uuuuummmmm-web-container/)

## Documents

- [webmoat specification](docs/webmoat-spec.md)
- [web-agent specification](docs/web-agent-spec.md)
- [decision record](AGENT-NOTES-WEBCONTAINER.md)
- [system plan](docs/unified-internet-container.md)
- [browser runtime note](docs/playwright-ungoogled-chromium.md)
