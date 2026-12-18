# The atlbroker spec format

A spec describes one broker's API in TOML, written from the broker's own document.
It names the broker's hosts and login, and gives one section for each operation of algotradelib's `adapter::BasicBroker` profile: quote, bars, holdings, instrument, buying power, place, cancel, working orders and order history.
The spec gives paths, fields, codes and tables in the document's own names; what an outcome means is atlbroker's fixed logic, never the spec's.

This reference is normative, and atlbroker's reader is its implementation.
The format is in development and may change before the first release.

- [The file](spec-file.md): a spec as a file or as `[api]`, then `name`, `[market]`, `[login]`, `[options]`, `[hosts]`, `[headers]` and `[token]`.
- [Calls](calls.md): the operations' sections, what each sends, and templates.
- [Replies](replies.md): how a reply reads, its words, outcomes and refusals, order references and pages.
- [Diagnostics](diagnostics.md): every error `atlbroker check` reports.
- [The header](header.md): what `atlbroker build` writes.

`atlbroker reference CHAPTER` prints one chapter: `spec-file`, `calls`, `replies`, `diagnostics` or `header`.

A section, for a feel of the format:

```toml
[quote]
method = "GET"
path = "/v1/quote/{code}"
request = { code = "{symbol}" }
response.data = { last = "price", at = "time RFC 3339" }
```

`code` is the broker's field, sent in the path; `{symbol}` is the instrument asked for; the reply's `data.last` is read as the price.
