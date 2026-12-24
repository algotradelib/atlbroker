# Calls

## The operations

A spec has one section for each operation of `adapter::BasicBroker`'s profile, named after it:

| Section | What it does |
| --- | --- |
| `[quote]` | the last price of a symbol |
| `[bars]` | the latest bars of a symbol |
| `[holdings]` | the account's positions |
| `[instrument]` | a symbol's reference data |
| `[buying_power]` | the cash an order may use; the only optional section |
| `[place]` | places an order and returns its reference |
| `[cancel]` | cancels the whole remainder of an order this client placed |
| `[working_orders]` | every open order of the account |
| `[order_history]` | every order of the account between two dates |

Leaving out `[buying_power]` states that the broker gives no buying power; a `[buying_power]` section without its call is refused.
A spec may also have one `[calendar]`, the market's trading days ([The calendar](#the-calendar)); without it the header has none.
Place and cancel send an order; they alone have a side, and they alone list refusals ([Replies](replies.md#refusals)).

## Keys

| Key | Value |
| --- | --- |
| `doc` | the operation's name in the broker's document |
| `host` | a name from `[hosts]`; `rest` by default |
| `method` | `GET`, `POST`, `PUT`, `PATCH` or `DELETE`; required unless the section is `incomplete` |
| `path` | from `/`, with `{field}` for a request field sent in the path; required unless the section is `incomplete` |
| `headers` | headers for this call, beside `[headers]`, each a template |
| `request` | the request's fields, each a template |
| `body` | where `request` goes: `query`, `json` or `form`; `query` for GET and DELETE and `json` otherwise by default |
| `response` | what the reply's fields mean ([Replies](replies.md)) |
| `ok` | the replies that are a success, in place of `[response]`'s; for cancel, `body = "empty"` takes a reply with no body and `body = "any"` any reply |
| `refused` | place and cancel: the replies that prove a refusal |
| `currencies` | buying power: the currencies it is priced in, `[market]`'s alone without it |
| `unknown` | place and cancel: replies whose outcome is unknown, before any refusal ([Refusals](replies.md#refusals)) |
| `echo` | place and cancel: reply paths and the request fields they repeat, `{ origQty = "quantity" }`; a field not sent is not compared, and with `"FIELD or absent"` the reply must then lack it; a reply that differs, as text or as a number, leaves the outcome unknown |
| `paging` | bars, holdings, the two listings and the calendar: a rule of `[paging]` |
| `incomplete` | the two listings: why the broker cannot list every order; alone in its section |
| `no_match` | quote, instrument and buying power: what a [row pick](replies.md#paths) with no row reads as: `fail`, `not_listed` (instrument, reached and refused as `instrument_not_listed`) or `zero` (buying power, zero in the asked currency); required with a pick |
| `signed` | `false` for a public call that [`[signing]`](spec-file.md#signing) leaves unsigned |
| `stamp` | bars: `open` or `close`, the time a bar is stamped at; `open` by default |
| `in_progress` | bars: `dropped` leaves out a bar whose period has not ended |
| `later` | bars: `dropped` leaves out a bar stamped after the asked `before`, or after the call's time without one; `fails` fails a page with a bar at or after the `before` its request sends, as sent, its clock fallback included, the latest where it sends several; `fails after`, with a bar after it |
| `cursor` | bars: `"oldest"`, the oldest bar's time is the series' cursor where the last page read flags more, even with the count met or no key to carry |
| `adjusted` | bars: `false` where the broker never adjusts them, whatever is asked |
| `order` | bars: `newest first`, or the read fails, each row checked before any is dropped |
| `skip` | bars, holdings and the two listings: rows left out, by their fields, as `{ date = "" }`, and by a `compare` as in `status`; skipped rows still count toward a full page |
| `keep` | the same calls: the only rows read, by their fields, as `{ asset_class = "us_equity" }`; in `skip` and `keep`, `symbol = "valid"` holds where the row's symbol word has `[market]`'s `symbol` shape |
| `unique` | the same calls: a word no two rows may share, as `"symbol"`, or `"reference"`, the order's reference; a repeat fails the read, checked on every row before `skip` and `keep` |
| `require` | the same calls: conditions, or a list of them, one of which every row must hold, before `skip` and `keep`; a row holding none fails the read |
| `fail` | the same calls: conditions, or a list of them, that fail the read where a kept row holds one, as `{ side = "short" }` |
| `rows` | the same calls: `"optional"`, a reply without its rows is an empty page; `"optional or null"`, rows that are null too |
| `status` | the two listings: rules for a listed order's status, the first that holds giving it, as `[{ cncl_yn = "Y", is = "canceled" }, { compare = "filled > 0", is = "partially filled" }, { read = "acpt_tp" }]`; a rule's row conditions and its `compare`, of number words or 0 with `=`, `<` or `>`, must all hold; `is` is the status, and `read` the word a field's table gives it, a code the table lacks going on to the next rule; no rule holding is unknown |
| `max_count` | bars: the most a query asks for without paging through; more is refused before sending |
| `max_days` | order history: the most dates one request covers; a longer range is refused before sending, and with one date a time alone is dated by it |
| `constant` | instrument and the two listings: a word's value where the reply reads none, as `{ session = "regular" }` or `{ security_type = "crypto" }` |
| `totals` | holdings: by currency, the paths from the first page's root of `purchase_value`, `market_value` and `profit_loss`, as `{ KRW = { purchase_value = "output2.0.pchs_amt_smtl_amt", ... } }`, with `page = "last"` from the last page that states them; a currency whose fields are all absent or null has no total, and one with some of them fails the read |
| `average` | the two listings: where no `average_price` is read, the average is `filled_amount` over `filled` to this many decimals, as `8`; the filled amount then counts only where something is filled and it is not below zero |
| `sellable` | holdings: `"whole holding"` states that the `sellable` word covers every share held; otherwise the basis is unestablished; resting sells are deducted where the call reads `sellable` |
| `decimals` | place: the most decimals of `quantity` and `price`, as `{ quantity = 8 }` |
| `exact_decimals` | place: `true`, `decimals` counts the decimals as written, so `70000.0` has one |
| `on_tick` | place: `true`, a price off `[market]`'s `price_rule` is refused |
| `total` | place: the least and most price times quantity, `["5000", "1000000000"]` |
| `refuse` | place: orders refused, each a list of words they hold (side, order type, time in force, venue), as `["market buy", "market day NXT"]`; it may differ by environment |
| `before` | place: reads made before placing ([Reads before placing](#reads-before-placing)) |

A `json` body is an object of strings, in the order of `request`; a `query` or `form` body is percent-encoded.
A placement with a trigger price, a client order id, a notional amount or a session other than the regular one is refused before sending, as `invalid_trigger_price`, `client_order_id_unsupported`, `unsupported_notional` or `session_unsupported`: no word sends them.

## Reads before placing

A placement may read first, as `[place.before.NAME]`, each a read call with these keys besides its own:

```toml
[place.before.position]
method = "GET"
side = "sell"
path = "/v2/positions/{symbol}"
request = { symbol = "{symbol}" }
missing = "no_position"
require = { symbol = "{symbol}", side = "long", qty_available = ">= {quantity}" }
```

| Key | Value |
| --- | --- |
| `side` | made for this side only |
| `missing` | a 404 is this refusal |
| `require` | reply paths and the values they may hold, each a JSON string, number or boolean as written, `"{symbol}"`, or `">= {quantity}"`, a number not below the quantity |
| `as` | `"cancelled"`: a failed require is `CANCELLED`, an order a runner may offer again |

The reads go in order, after the order's own checks and before it is sent.
A read that fails, or a reply that does not hold, refuses the order unsent; a failed require is named `NAME_refused`.

`[instrument]` takes `require` too, with no quantity.
A field that is missing, empty or of another kind is `PROTOCOL` as `instrument_unreadable`, and another symbol as `instrument_mismatch`; any other value it does not hold refuses the instrument as `instrument_not_listed`.

A listing the broker cannot answer completely holds `incomplete` and no other key: it makes no call, and is always reported incomplete.

```toml
[order_history]
incomplete = "the history needs a symbol"
```

A table named by an interval, an environment or `today` is a case of its call, the call with the keys it gives in their place:

```toml
[bars."1m"]
path = "/minutes"

[bars."1m today"]
path = "/minutes/today"

[working_orders.demo]
path = "/orders/today"
```

A case names an environment, and for bars an interval and `today`, where the bound asked for is in the market's day or none is asked.
The case naming the most of them is used, and a case takes keys from its call only, not from another case.

Place and cancel are never `GET`: a client may send a `GET` again when its reply is lost, and an order must go out once.
A path's `{field}` names a field of `request`; its value is sent in the path, as one segment, and not in the query or the body.

## The calendar

`[calendar]` is a read call with these keys besides those above:

```toml
[calendar]
method = "GET"
path = "/v3/calendar/XNYS"
request = { start = "{from YYYY-MM-DD}", end = "{to YYYY-MM-DD}" }
covers = 41
earlier = 10
unlisted = "closed"
response.calendar = { date = "date YYYY-MM-DD", core_start = "opens_at RFC 3339", core_end = "closes_at RFC 3339" }
```

| Key | Value |
| --- | --- |
| `covers` | the days one request answers for, from `{from}`; `{to}` is the last of them |
| `earlier` | with no date asked, `{from}` is today in the market less this many days; 0 by default |
| `unlisted` | `"closed"`: a covered date no row lists is closed, and every listed row is open |
| `open`, `closed` | [conditions](replies.md#conditions) on a row that make its day open or closed |
| `days` | the reply's objects that are days, by path, each `"open"`, an open day, or `"read"`, read by `open` and `closed`: `{ "result.today" = "read" }` |
| `reuse` | `true`: the last calendar answers with no request while it has a row for the first day asked |
| `demo` | `"unsupported"`: the demo server does not serve it, so a demo login reads it through a real one |
| `open = "always"` | no request: `covers` days from `{from}`, each open all day; it takes only `covers` and `earlier` |

A row reads `date`, and may read `opens_at` and `closes_at`, the regular session, and `extended_opens_at` and `extended_closes_at`, the whole day's trading; each pair is read together, the extended one only with the regular one.
A time without an offset is on the row's date in `[market]`'s zone.
A calendar of another country, or of a date that is no date, is refused before sending.
Rows are an array, as in a listing, and `paging` pages through them; or, with `days`, the objects under one parent, which must be an object.
A named day that is absent or not an object is skipped.
A row that is not an object, or whose `date` does not read, is counted as unreadable; with one counted, the dates `unlisted` would close stay uncovered.
A row whose date reads but which holds neither `open` nor `closed` fails the read, and so does a date outside `covers` or one listed twice.
A regular session stands where both its times read and it opens before it closes, and an extended one only where it holds the regular one; otherwise the day is open without them.
Its pager has `ends = "partial"`: pages stop as a listing's do, and at a page with no row, keeping the days read; a failed page fails the read.
With `reuse`, a failed read keeps the last calendar.
`paging` is refused beside `unlisted` or `days`, and `open` and `closed` beside `unlisted`; without `unlisted`, both are needed, and no row may hold both.
It has no cases: a demo server that does not serve it is `demo = "unsupported"`.

## Environments and sides

A path, a header or a request field may differ by environment and, for place and cancel, by side or by order type, as a table: by `real` and `demo`, by `buy` and `sell`, by `limit` and `market`, or by environment and then one of the others.

```toml
headers = { tr_id = { real = { buy = "TB01", sell = "TS01" }, demo = { buy = "VB01", sell = "VS01" } } }
```

A field that has no value for an environment, a side or an order type is not sent there.
A path has a value for every environment and side, and so does each field it sends: a path leaves no field out.
Other calls have no side, so a value by side is refused there.

## Templates

A template is text with placeholders in braces: `"Bearer {token}"`, `"{symbol}"`.
`{{` and `}}` stand for a brace.

A placeholder is a value's name, a format for a date or a time, and what to send when the value is absent:

| Form | Sends |
| --- | --- |
| `{price}` | the value; refused where it may be absent |
| `{price?}` | the value, or leaves the field or header out |
| `{price or 0}` | the value, or the text after `or` |
| `{price or ''}` | the value, or the empty text |
| `{before YYYYMMDDHHmmss?}` | a time, in its format, or nothing |
| `{before RFC 3339 or now}` | a time, or the time of the call; `or today` sends the start of the market's day |
| `{before - 1s epoch ms}` | a time moved by `ms`, `s`, `h` or `d` |
| `{from start RFC 3339}` | the instant a day begins in the market's time; `end` is 24 hours later |
| `{count left + 1 max 200}` | the bars a page still wants, moved by a number, and at most the number after `max`; `{count + 1}` moves the asked count |

A call has these values:

| Value | Calls | Absent |
| --- | --- | --- |
| `{login.NAME}` | every call | when optional without a default |
| `{option.NAME}` | every call | when not required, without a default |
| `{token}` | every call but `[token]`, with a `[token]` | never |
| `{now FORMAT}` | every call: the time of the call | never |
| `{symbol}` | quote, bars, instrument, place, cancel | never |
| `{interval}`, `{count}`, `{adjusted}` | bars | never |
| `{before FORMAT}` | bars: the newest bar asked for | when the latest bars are asked for |
| `{currency}` | buying_power | never |
| `{side}`, `{order_type}`, `{time_in_force}`, `{venue}` | place, cancel | never, but `{venue?}` leaves an unspecified venue out |
| `{quantity}` | place; cancel: the placed quantity | never |
| `{confirm_high_value}` | place: `true` where the order confirms a high value; a JSON body sends it as a boolean | when not confirmed |
| `{price}` | place, cancel | for a market order |
| `{order_id}`, `{branch}` | cancel: the parts of the order's reference | never |
| `{from FORMAT}`, `{to FORMAT}` | order_history: the first and the last day | never |

A placeholder a call does not have is refused, and so is one that may be absent and says nothing for it.
A request field written as a list is sent once for each template, `"states[]" = ["wait", "watch"]`; a query key keeps its brackets.
A cancel is for the whole remainder; where the document asks for a quantity with it, `{quantity}` sends the placed one.

Place sends `{quantity}` in every order it can send, and `{price}` in every limit order: in each environment and side, for each order type its tables have there, with every optional value absent.
Cancel sends every part of the order's reference ([Replies](replies.md#order-references)) in the same way.
A value counts only in a field that is sent in that order: `qty = "{quantity}{price?}"` leaves the quantity out of a market order.

## Formats

A date or a time is written as a pattern of `YYYY`, `MM`, `DD`, `HH`, `mm`, `ss` and `SSS` with the separators `-`, `:`, `.`, `/`, `T` and space, such as `YYYYMMDD` or `YYYY-MM-DD HH:mm:ss`; or as `RFC 3339`, `epoch s` or `epoch ms`.
`{from}` and `{to}` are days: their pattern has `YYYY`, `MM` and `DD` and nothing finer.

## Value tables

`[values]` turns a broker's codes into plain words, a table per field, named after the field as the request or the reply writes it:

```toml
[values]
side = { BUY = "buy", SELL = "sell" }
ord_type = { "00" = "limit", "01" = "market" }
```

Each table belongs to a field that sends or reads through it, and holds words of each value the field sends or reads, in every call.
A request field or header whose template sends `{side}`, `{order_type}`, `{time_in_force}`, `{interval}`, `{adjusted}` or `{venue}` sends the code its table gives for the word; with no table it sends the word itself.
A placement accepts only the order types, times in force and sides its tables map, so each of them goes through one table in a call, or through tables of the same words.
A placement that sends no `{order_type}` takes limit orders only, and one that sends no `{time_in_force}` takes day orders only.
A side, order type or time in force whose field the request leaves out, as `"{time_in_force}{option.memo?}"` does without a memo, is refused.
A side is stated by `{side}` or by a path or field that differs by side, and counts only where the request sends it.
A quantity not above zero, a limit price not above zero, a market order with a price, an order venue where the placement never sends `{venue}`, and a bar count below one are refused too.
Each of these is refused before anything is sent, a token request included.
Two fields may send the same value in codes of their own, such as a path segment and a body field: their tables hold the same words, and each field sends its own code for the word.

| Value | Words |
| --- | --- |
| `{side}` | `buy`, `sell` |
| `{order_type}` | `limit`, `market`, `conditional limit`, `best limit`, `primary limit`, `mid price`, `stop limit`, `closing price` |
| `{time_in_force}` | `day`, `ioc`, `fok`, `gtc` |
| `{interval}` | a number and one of `s`, `m`, `h`, `d`, `w`, `mo` and `y`, such as `45m` |
| `{adjusted}` | `adjusted`, `unadjusted` |
| `{venue}` | `KRX`, `NXT`, `COMBINED`, `unspecified` |

The profile places limit and market orders in the regular session; a table may hold more words for reading replies.

```toml
[values]
timeInForce = { GTC = ["day", "gtc"], IOC = "ioc", FOK = { read = "fok" } }
time_in_force = { ioc = "ioc", fok = "fok", omit = ["day", "gtc"] }
ORD_DVSN = { "00" = "limit day", "11" = "limit ioc", "01" = "market day" }
io_tp_nm = { contains = { "매수" = "buy", "매도" = "sell" } }
```

A code with a list of words is sent for each of them, and read as none, since the reply does not say which.
`{ read = "word" }` is a code read and never sent.
`omit` lists words that leave the field out.
A pair word such as `limit ioc` holds an order type and a time in force: the field sends `{order_type}`, and a placement takes only the pairs the table holds; a reply reads the pair as either word.
`contains` reads a reply's text as the code it holds, such as `+매수정정` as `매수`.
A pair read from a reply may end in a session after a comma, `"07" = { read = "limit day, after hours auction" }`; a field read as `session` reads a pair without one as `regular`, and a code its table lacks as unknown.

| Reply word | Words |
| --- | --- |
| `session` | `regular`, `opening auction`, `closing auction`, `pre market`, `after hours`, `after hours auction`, `after market`, `gtp` |
| `security_type` | `stock`, `foreign stock`, `depositary receipt`, `infrastructure fund`, `reit`, `etf`, `foreign etf`, `etn`, `stock warrant`, `crypto` |
| `listing` | `scheduled`, `active`, `delisted` |
| `venue` | as `{venue}` |

A table named `CALL.FIELD`, as `"instrument.status"`, is that call's alone, where another call reads a field of the same name through another table.
A `segment` table gives any text, and a code it lacks is read as written, as `KONEX`.
