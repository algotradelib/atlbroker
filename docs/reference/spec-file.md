# The file

A spec is a standalone TOML file, by convention `api.toml`, or the `[api]` table of cmdatl's `broker.toml`.
Inside `[api]` every section gains `api.` (`[api.market]`, `[api.place]`), and the keys of `broker.toml` outside `[api]` are cmdatl's.
A file holds one broker: `[[api]]` is refused.
atlbroker reads the file itself, so every error names the user's file, line and column.

Every table refuses a key it does not know, and names the nearest known one.

## `name` and `doc`

`name` is required: a lowercase letter, then lowercase letters, digits and `_`.
It names the broker, its C++ namespace and its account in a run, so it is not a C++ keyword such as `class` or `and`, and is none of the names C++ reserves: no `__`, not `std`, `std` and digits, or `posix`.
`doc` is free text.

## `[market]`

Where the account trades, in the names pyatl's `Market` takes.

| Key | Value |
| --- | --- |
| `country` | `KR` or `US`; required |
| `venue` | `KRX`, `NXT`, `COMBINED` or `unspecified`, the venue of its symbols; required |
| `currency` | the account's currency, a code in capitals such as `USD` or `USDT`; required |
| `open`, `close` | the regular session, `HH:MM` local time; `00:00` and `24:00` by default |
| `utc_offset` | the fixed offset that dates the market's day, `+HH:MM` or `-HH:MM`; `+00:00` by default |
| `time_zone` | in place of `utc_offset`: `America/New_York`, with its daylight time, `Asia/Seoul` or `UTC` |
| `intervals` | the bars the broker gives, from `1m`, `3m`, `5m`, `10m`, `15m`, `30m`, `1h`, `4h` and `1d`; required, with `1d` |
| `symbol` | the symbols it takes: `prefix`, `suffix`, and between them `length = [least, most]` of `characters`, as `{ prefix = "KRW-", characters = "A-Z0-9", length = [1, 15] }` |
| `lot` | the lot an instrument has where its reply states none, as `"1"` |
| `countries` | a listed row's country by its currency, where the row reads a currency and no country: `{ KRW = "KR", USD = "US" }` |
| `price_rule` | the price grid an instrument has where its reply states no tick: `"krx"` (the KRX table for the instrument's type), `"us equity"` (Rule 612), or bands of a lowest price and its tick, `[["0", "1"], ["2000", "5"]]` |

`1d` is required because a run proves the market day by its daily bar.
The market closes after it opens.

Every call refuses, before sending, an instrument of another country or of another symbol shape.
An order refuses one of another venue too, and so does every call where the market's venue is `unspecified`.

## `[login]`

The values a user gives to log in, in the order they are asked, each a table that may be empty:

```toml
[login]
app_key = {}
app_secret = { secret = true }
product = { optional = true, default = "01", prompt = "Product code: " }
```

| Key | Value |
| --- | --- |
| `secret` | kept out of logs and echo; `false` by default |
| `optional` | the user may leave it out; `false` by default |
| `default` | the text used when the user gives none |
| `prompt` | the question a tool asks |
| `digits` | the value is this many decimal digits, or a call sending it is refused before sending |

A call sends one as `{login.NAME}`.

## `[options]`

Settings of a broker folder that are not credentials, such as an account number a run is told:

```toml
[options]
account = { type = "string", required = true }
```

`type` is required: `string`, `integer`, `number` or `boolean`.
`required` is `false` by default, `default` is a value of the type, a finite one for a number, and a string option may list its `choices`.
A call sends one as `{option.NAME}`.

## `[hosts]`

Each host is a name and an `https://` URL, or `http://` to `localhost` or `127.0.0.1`:

```toml
[hosts]
rest = { real = "https://api.example.com", demo = "https://paper.example.com" }
data = "https://data.example.com"
```

A host that differs by environment gives a URL for `real`, `demo` or both.
The environments of a spec are those its hosts name, `real` when none does, and every host serves each of them.
A call goes to `rest` unless its `host` names another.
A host in table form may take a request budget, `budget = { per_second = 1, burst = 10, reserve = 2 }`: requests wait until it admits them, orders and the token using the `reserve` part of the burst that reads cannot.
Without a budget nothing is paced.

## `[headers]`

Headers sent on every operation's call, each a [template](calls.md#templates) that may use `{login.NAME}`, `{option.NAME}` and `{token}`:

```toml
[headers]
authorization = "Bearer {token}"
appkey = "{login.app_key}"
```

A header may differ by environment, as a table by `real` and `demo`.
`[headers]` is not sent with `[token]`.

## `[token]`

The call that gets a token, a section as the operations' are ([Calls](calls.md)), with no side and no refusals.
Its templates may use `{login.NAME}` and `{option.NAME}`; its reply reads `token`, and may read `expires_in` (seconds) and `expires_at` with a format.
Other calls send the token as `{token}`.
A token reply is a success with a 2xx status, its own `ok` if it has one, and a token; `[response]` is not read for it.
A token is asked for again five minutes before it expires, and after a reply to any call matches `unauthorized`; an order is still sent once.
When it cannot be had, the call that needed it is not sent.

```toml
[token]
method = "POST"
path = "/oauth2/token"
request = { grant_type = "client_credentials", appkey = "{login.app_key}", appsecret = "{login.app_secret}" }
response = { access_token = "token", expires_in = "expires_in" }
```

## `[signing]`

How each call is signed, but one with `signed = false`:

```toml
[signing]
scheme = "jwt-hs512"
key = "{login.secret_key}"
access = "{login.access_key}"
```

| Key | Value |
| --- | --- |
| `scheme` | `ed25519`: the query or form body sent, signed with an unencrypted PEM private key, or its base64 body alone, and added as `signature`; `jwt-hs512`: `Authorization: Bearer` with a JWT signed with HMAC SHA-512 |
| `key` | the private key or the secret, a template |
| `access` | `jwt-hs512`: the access key the token claims |

A JWT claims a fresh nonce, and the SHA-512 hash of the fields sent as `name=value` joined by `&`, unencoded, where there are fields.
An `ed25519` call sends no JSON body; a timestamp, where the broker needs one, is a request field such as `"{now epoch ms}"`.
A call that cannot be signed is not sent, and is refused as authentication; the message never holds the key.
