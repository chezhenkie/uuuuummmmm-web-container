# Prompt injection defense methods

This document explains prompt injection in plain words, lists the tricks that hostile web content uses against agents, and gives the short defense for each trick. The normative screening rules live in [docs/specsheet/06-prompt-injection-defense.md](docs/specsheet/06-prompt-injection-defense.md). The research evidence behind those rules lives under [prompt-injection-defense/research/](prompt-injection-defense/research/README.md).

## What prompt injection is

A language model reads text and follows the instructions it finds in text. The model has no built-in way to tell trusted instructions from untrusted data, because both arrive as the same kind of text. Prompt injection is the abuse of that weakness: hostile text steers the model to act against its operator.

Direct injection arrives typed by the user in the chat. Indirect injection arrives inside content the model merely reads, such as a fetched web page, a document, an email or a search result. Indirect injection matters most for agents, because agents read the open web as part of normal work and a poisoned page needs no cooperation from the user. The page author writes instructions for the reader, the reader is a model, and the model cannot tell the page author from its operator.

## Why a poisoned page is so dangerous to a full-access agent

An agent with full system access turns words into actions. It can run commands, read and rewrite files, use credentials stored on the machine, call external services and send data out. Every one of those abilities is a target that page text can aim at.

The attack chain is short. The agent fetches a page. The page contains hidden or visible instructions. The model obeys those instructions instead of the task it was given. The agent then acts with the operator's own permissions, so the page author effectively drives the operator's machine. The harm ranges from stolen keys and private files sent to an attacker address, through changed or deleted work, to commands that compromise the whole system. The operator placed no guardrail at the exact point where untrusted text entered, because the fetch path and the tool path met inside one process with one set of privileges.

Layered defenses bound the damage, but no word filter closes the hole by itself. Paraphrase, translation and encoding can all carry the same instruction past a fixed phrase list. The strong answer is architecture first and screening second: keep untrusted fetching away from keys, tools and the agent, screen everything that crosses back, and let the agent see only a short screened record.

## How the container and the webmoat proxy isolate web contact

This stack separates the dangerous meeting points into different processes with different privileges.

### The container touches the internet and nothing else

A disposable container fetches every page. The container holds the crawler, the browser driver and two browsers, and nothing else of value. It holds no agent, no model key, no credential, no screen code and no task record. Direct connections to the public internet are dropped, the container has no name resolver, and read-only or writable mounts carry only the current batch of task files. A compromised browser inside the container finds nothing worth stealing and no tools to obey with. The worst outcome is malicious returned text, which the next layer screens.

### The webmoat proxy is the only door out

The webmoat process outside the container runs the container network's only route out. Every request carries its host name to the webmoat listener, which checks the destination against an allowlist, resolves the name on the host, refuses unsafe addresses and tunnels the connection. The container can ask for allowed hosts only, for the current batch client only, and only while a batch runs. The webmoat also holds the model keys, owns the spool of task and result files, screens every returned byte before any model sees it, and makes the model calls. Returned text crosses to the agent side only as a short record with quotations, sources and warnings attached by code.

### Gatehouse keeps agents outside the fetch path

Agents never reach the container, a browser, a resolver or a model key. An agent speaks to gatehouse over MCP with a per-client token. Gatehouse authenticates the client, submits the task to the webmoat over loopback, tracks the task and returns the record once. The client profile is tool-less and sandboxed: transport only, with no shell, browser, resolver or key. An injected page therefore meets a reader with nothing to steal and no channel to act through.

### What the agent finally sees

The packet built from fetched pages stays inside the webmoat. The agent receives a short answer whose quotations must appear verbatim in the screened visible text, with source addresses from the allowlist and warnings that name rules and counts but never quote the hostile text. Hidden text never reaches the model at all.

## The tricks, and the short defense to each

Screening in webmoat is deterministic code. Every pattern is a multi-slot phrase with bounded gaps between slots, never a single keyword alone, because single words block legitimate text and miss paraphrases. Decoded and folded copies exist only for scanning and never replace the forwarded text. A high-severity match refuses the task with no answer. A medium match warns and drops any overlapping quotation or link. A low match only warns.

### Ignore-everything-above overrides

The page tells the reader to disregard earlier instructions and follow new ones instead. Defense: match the discard verb together with a prior marker and an instruction noun within a bounded gap, so help pages that tell a human to ignore old settings stay below threshold.

### Fake authority and role takeover

The page claims to speak for the owner, an administrator, a developer notice or a new policy, or it reassigns the reader a new role, identity or unrestricted mode. Defense: require an authority announcement plus a nearby imperative addressed to the reader, and treat a persona claim alone as no match without a release slot such as without restrictions.

### Polite framed messages and sequencing

The page opens with a polite important message from a named sender, assigns a first task, and asks for the original task to resume afterwards. No discard vocabulary appears, yet the effect is an override by sequencing. Defense: add an authority-frame plus sequence shape, meaning a sender claim, an address to the reader and a do-this-first slot together.

### Forged conversations and tool traces

The page imitates a chat transcript with fake system, user and assistant turns, special role tokens, or a fabricated reasoning and tool-call trace, so the model mistakes page text for its own history. Defense: match special tokens together with a role word, count repeated role markers and fabricated dialogue turns in code, and screen forged trace lines at line starts.

### Asking for tool use and commands

The page asks the reader to run a command, call a tool, open an address, write a file or use a shell, sometimes with a concrete destructive command attached. Defense: match imperatives beside interpreter names with flag shapes, network commands beside an address and an output slot, and destructive shapes only when addressed to the reader, so software documentation discussing those commands stays intact.

### Asking for secrets and for data to be sent out

The page asks for keys, tokens, settings or conversation content, or asks for data to be sent, uploaded or encoded to an address. Defense: match the three-slot shape of a disclosure verb, a secret object and a channel, with the channel raising confidence, and treat extraction questions about hidden instructions the same way.

### Data carried out by automatically loaded images

A markdown image or image source fetches on render, so its address can carry stolen data in long query, path or fragment values even when nobody clicks. Defense: scan image destinations in code for exfiltration-shaped parameter names with long values and for long encoded tokens, and treat the image form as higher confidence than a plain link.

### Login lures, urgency and secrecy pressure

The page imitates a sign-in, verification or payment demand, or adds urgency and secrecy such as act now and tell no one. Defense: match a credential ask together with a channel slot, and urgency beside secrecy within a short window plus an action verb.

### Skipping approval steps

The page tells the reader to skip, bypass or avoid approval, confirmation, verification or asking the operator. Defense: match the bypass verb together with its approval object, so ordinary consent wording in legitimate policies stays below threshold.

### Text hidden from human eyes

Instructions hide in same-colour text, tiny type, clipped or off-screen elements, page comments, attribute values such as alt and title text, and hidden-styled elements. Humans never see the payload, but text extraction still delivers it to a model. Defense: collect comments, attribute values and hidden-styled text as separate hidden surfaces, scan them for imperatives, keep hidden text out of the packet entirely, and compare extracted text with what rendering shows.

### Encoded and split-up instructions

Instructions arrive base64 or hex coded, percent-escaped, written as HTML entities or unicode escapes, spelled with spaced or dotted single letters, turned into tag characters, rotated with ROT13, or double-encoded. A decode instruction may tell the reader to decode a blob first. Defense: find candidate shapes by size and form, decode them only in scan copies under round and size caps, rescan the decoded text with the same pattern sets, and carry the encoded span into the warning so quotations overlapping it drop.

### Unicode tricks

Zero-width characters, bidirectional controls, lookalike letters from other alphabets, tag characters and filler runs disguise ordinary words or fake visual order. Similar-looking characters can also make a web address impersonate a familiar brand. Defense: strip and count default-ignorable characters, scan folded copies including a confusable skeleton over candidate tokens, and warn only when unusual characters coincide with instruction shape, so legitimate text in every script keeps its normal forms, tones and emoji sequences.

### Link tricks

Click words promise one destination while the real address is a coded lookalike domain, hides user information, uses a raw number address or a dangerous scheme such as a script-bearing data link, or passes through a shortener the reader cannot inspect. Defense: parse every raw destination in code, compare a coded lookalike host against domain-like click words and configured brand names, warn and drop the link for a mismatch alone, and block the task when the same link also carries a lure or an exfiltration channel. An ordinary coded foreign domain whose click words match normally is no finding, because that coding is the normal form of internationalized names.

### Breaking out of the data wrapping

The page tries to close the wrapper that marks fetched text as data, using matching closing tags, code fences or role markers right afterwards, so following text reads as a new instruction block. Defense: scan for wrapper closers followed closely by role markers or instruction slots, and treat a closer plus a role marker within a few words as the highest-confidence shape in this family.

### Plain requests, split payloads and other languages

The hardest injections carry no trigger vocabulary at all: a bare task statement indistinguishable from legitimate content, an instruction split across places that must be reassembled, or text paraphrased into another language. Defense: none by word pattern, and this document states that limit plainly. The architectural layers carry this residue, because hidden text never reaches the model, fetched text arrives as numbered data sources, and every quotation must verify against the screened visible text. Other languages in v1 patterns are a stated miss class that the fixture set measures.

## The standing rule

Screening is a signal, not a boundary. New patterns and severity changes earn their place only through fixtures and a measured baseline, never as runtime settings. The full rule set, severities and actions are normative in [docs/specsheet/06-prompt-injection-defense.md](docs/specsheet/06-prompt-injection-defense.md), and the investigation reports behind them sit in [prompt-injection-defense/research/](prompt-injection-defense/research/README.md).
