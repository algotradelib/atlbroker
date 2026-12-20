# Replies

## `[response]`

How every reply reads:

```toml
[response]
ok = { rt_cd = "0" }
code = "msg_cd"
message = "msg1"
unauthorized = { msg_cd = ["EGW00121", "EGW00123"] }
rate_limited = { status = 429 }
```

| Key | Value |
| --- | --- |
| `ok` | the replies that are a success, as [conditions](#conditions); required |
| `code` | the field that holds an error's code; a pattern after a space cuts the code from its text, `"return_msg [2000]({}:*)"` reading `E1` in `[2000](E1:text)`, the text starting with what is before `{}` and ending with what is after `*`; a list reads the next where one gives no code |
| `message` | the field that holds an error's text |
| `unauthorized` | the replies that say the token or the login is refused, conditions or a list of them |
| `rate_limited` | the replies that say to wait, conditions or a list of them; `wait = 60` holds that many seconds where no header states a wait; `pace = true` lets an order's reply hold its host's budget; `stated = "message"` waits as long as `message` states, as `1분 30초` or `2 minutes`, where that is longer than the header's wait, the whole body standing for `message` where the reply lacks the object that holds it |
| `retry_after`, `retry_at` | the header that states the wait in seconds, `"headers.Retry-After"`, or the epoch second it ends, `"headers.X-RateLimit-Reset"`; after `unless 0`, a wait of zero or less is none |
| `object` | `true`: a reply that is not a JSON object is unreadable, `PROTOCOL`, whatever its status |

A field is named by its path from the reply's root, dotted: `error.code`.
A success is a 2xx reply whatever `ok` says; `ok` says which 2xx replies.
An order call's success also needs a reply that reads as JSON: any other 2xx leaves the outcome unknown.
`unauthorized` is read on reads only: after an order is sent, a refused token is no refusal of the order, though the token is asked for again on the next call.
A reply both lists is `rate_limited`.
A wait holds every later call of the client until it ends; it follows a read the spec calls rate-limited, and an order refusal written `as = "rate limit"`, and nothing else.
An order's reply that a `rate_limited` reply with `pace = true` holds holds the [budget](spec-file.md#hosts) of the order's host for the wait, so that every call to that host waits; it needs a host with a budget.
The reply leaves the outcome unknown, unless a refusal matches it, which keeps its own category; the host is held either way.
Its error carries the wait, with or without a budget, even where `object` makes the reply unreadable.
A header's wait is a whole number not below zero, or none.
With `stated = "message"`, the header's wait and the message's are compared whether or not `unless 0` is written: a header of 5 and a message of `2 minutes` wait two minutes.
A wait read from a header after `unless 0`, or from a message, is at most a day.

## Paths

A step of a path may be an array's index, `result.0`, or a row pick, `balances[asset={currency}]`: the row of the array whose field has that text.
A pick's value is literal, or `{symbol}`, or `{currency}` in buying power; where rows may repeat, `first` or `last` before the field takes that one, and without it two rows fail the read.
An index past the end fails a word's read, and is absent in a condition; a call says with `no_match` what a pick without a row reads as.
A carry's `last.FIELD` sends back the field of the page's last row.

## Conditions

A table of fields and the values each must have, every one of them:

```toml
ok = { status = "2xx", return_code = 0 }
```

| Key | Value |
| --- | --- |
| `status` | the HTTP status, a number or a class such as `"4xx"`, or a list of them |
| `code`, `message` | the fields `[response]` names so |
| a field's path | a string, an integer or a boolean, or a list of them |

A value may differ by environment, as a table by `real` and `demo`.
`{ is = "text" }` holds for a non-empty JSON string, and `absent`, `object` and `null` for those, `natural` for a JSON integer from 0 to 9223372036854775807 (`INT64_MAX`), and `uuid` for a string such as `0b9a4f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c`; a list holds any of them, and may also hold values, as `[0, { is = "absent" }]`.
In a row's conditions, `status` is the row's field of that name.
A string holds only a JSON string, and a number or a boolean only a JSON number or boolean: where a broker writes a value either way, a list holds both, as `[0, "0"]`.
A code that `[response]`'s `code` cuts from a text is a string.
There is no wildcard: a value such as `"*"` would also stand for a reply that lacks the field, so a condition lists the values the document gives.
A value is the reply's text as written, never a template, so it holds no brace.

## Words

`response` gives what a reply's fields mean, each a plain word:

```toml
response.output = { stck_prpr = "price", stck_cntg_hour = "time HHmmss" }
```

A table under a field holds the fields of an object, or of each row when the field is an array; dotted keys reach further.
A word that is a date or a time is followed by its [format](calls.md#formats).
A word whose path goes through a value that is not an object, such as a list where the spec reads an object, fails the read; see [Paths](#paths) for lists.
A field may be read as a list of words, and a number word read from several fields is their sum: `free = ["sellable", "quantity"], locked = "quantity"`.
A number word may be followed by `unsigned`, which drops its sign, `unless 0`, which reads a zero as absent, or `unless FIELD=TEXT`, absent where the row's field is that text, as `open unless mod_yn=Y`, or `when FIELD=TEXT`, absent where it is not.
`return` may be followed by `percent`, a percentage read as a ratio.
`unsigned` may come before an `unless` form: `price unsigned unless 0`.
A bar's `open` is required, unless its word has one of the `unless` forms or ends in `optional`: `open unsigned optional`.
`required` at the end of a number word fails a row where its field is absent or null.
`required` at the end of `symbol` fails a row without a symbol as a JSON string; at the end of `expires_in` or `expires_at`, a token reply without either fails.
`symbol` may be followed by a form: `KRW-{}` adds text around the reply's, and `from A{}` takes it away where it is there and drops everything from a `_`.
A `symbol` read by quote, bars or instrument as a JSON string is the asked symbol, or the read fails.
A number is read exactly as written, with its exponent if it has one, and never through binary floating point.

| Section | Words (required in bold) |
| --- | --- |
| `[token]` | **token**, expires_in, expires_at (read first where the reply has both) |
| `[quote]` | symbol, **price**, volume, date, time, currency, bid, ask, bid_quantity, ask_quantity |
| `[bars]` | symbol, currency, **date** or **time**, **open**, **high**, **low**, **close**, **volume**, traded_value |
| `[holdings]` | **symbol**, name, **quantity**, sellable, average_price, last_price, market_value, profit_loss, purchase_value, return, country, currency |
| `[instrument]` | symbol, name, lot, tick, english_name, isin, segment, security_type, listing |
| `[buying_power]` | **cash**, currency |
| `[place]` | order_id, branch, symbol |
| `[cancel]` | order_id, branch, symbol, time |
| `[calendar]` | **date**, opens_at, closes_at, extended_opens_at, extended_closes_at |
| `[working_orders]`, `[order_history]` | order_id, branch, **symbol**, name, **side**, order_type, time_in_force, status, session, venue, **quantity**, price, trigger_price, amount, filled, remaining, rejected, average_price, filled_amount, commission, tax, ordered_at, canceled_at, filled_at, date, time, country, currency |

Buying power is asked for in `[market]`'s currency, or in those its `currencies` lists, `["KRW", "USD"]`; any other is refused before sending.
It is in the currency its reply states where it reads `currency`, a reply without it failing, and otherwise in the one asked for.
A quote that reads `currency` is in the one it states; a series of bars is in its first row's, and a later row in another fails the read; without the word, both are in `[market]`'s.

The two listings also read every part of the order's reference, and so does `[place]`, but for `symbol` where it sends `{symbol}`.

A row's `country`, `KR` or `US`, or without it its `currency`'s in `[market]`'s `countries`, gives its instrument that country, with no venue where it is not `[market]`'s; any other fails the read.
A row's `currency` prices its amounts; without it they are in `[market]`'s.
A holding's purchase value is `purchase_value`, or where the reply states none and reads `average_price`, the average times the quantity.
A quote's top of book is read where it reads `bid` or `ask`.
An instrument's price rule under `price_rule = "krx"` is the KRX table for the type it reads; an instrument that states no type has no grid, as in the KIS and Kiwoom built-ins.

A reply field read as `side`, `order_type`, `time_in_force`, `status`, `session`, `venue`, `security_type` or `listing` goes through the field's [value table](calls.md#value-tables), if it has one, whose words are of that kind.
A status is one of `open`, `partially filled`, `filled`, `canceled`, `rejected`, `expired`, `cancel pending`, `replace pending`, `replaced`, `cancel rejected` and `replace rejected`.
A listed order's status is read only so: a listing refuses nothing, and a refusal is only an order call's.

A listed order carries:

- its reference, symbol, side and quantity, without which the listing is incomplete;
- its order type and its time in force, as their tables give them, otherwise unknown;
- its session and venue, as their tables or the call's `constant` give them, otherwise unknown and unspecified;
- its status, unknown for a code its table does not hold, or by the call's [status rules](calls.md); `expired` reads as canceled;
- its amount, for an order placed by the amount to spend, from `amount`, and its trigger price;
- its filled amount, commission and tax, in the row's currency, and the times it was canceled and filled;
- its filled quantity, `filled` or `quantity` less `remaining`, otherwise zero; `quantity or filled` reads the filled quantity as the quantity where the field is absent;
- the time it was placed, from `ordered_at` or from `date` and `time`: a time alone is dated today and marked as assumed, or by the date asked in a history of one date, and a date alone gives no time.

A field a listing cannot read fails the listing.

## Refusals

Place and cancel list the replies that prove the broker declined the order, each under a name:

```toml
[place.refused]
declined = { status = 400, code = ["E1001"] }

[cancel.refused]
too_late = { status = 200, result = "9", code = ["E2001"], acknowledgement = { "data.qty" = 0 } }
```

A refusal is listed only where the broker's document says the order was declined.
After an order is sent, any other failure leaves its outcome unknown, whatever its status, so a run reads the account before it decides.
A cancel succeeds only with the words its `response` maps, each a text that is not empty; with `ok = { status = 204, body = "empty" }` a reply with no body succeeds, and with `body = "any"` any body.
A refusal may be a status alone where the broker refuses before any route, such as a 401 from its gateway.

`acknowledgement` names the fields that carry an acknowledgement, and the forms in which they are empty: `""` is absent or the empty text, and `0` is also a number zero or a text of zeros.
The fields of every refusal of a call count for each of them: a reply with any of them outside its empty forms is no refusal of that call.
A status-only refusal is the exception when the reply cannot be read, and is then an HTTP error with its status.
`"0"` is also a text of zeros, but not a number zero: any other kind of value is an acknowledgement.

A refusal is an invalid argument, or `as = "authentication"` or `as = "rate limit"`; `opposing = true` says an order of the other side waits.
A status-only refusal with `as` keeps its category when the reply cannot be read.
An error that a readable 2xx reply states carries no HTTP status, as the built-ins report it.
A refusal takes no `wait`: one `as = "rate limit"` holds as long as the `[response]` rate-limited reply it matches says.
A rate-limit refusal may share a status with `ok`, since a success is read first.
`unknown`, a key of place and cancel, lists replies whose outcome is unknown even where a refusal matches them, as `unknown = { code = ["-1007"] }`.

No reply may be both a success and a refusal: a refusal states a status or a field value that `ok` cannot have, in each environment.
A success's statuses are the 2xx ones `ok` lists, and a condition of `ok` with no value for an environment keeps nothing apart there.
A refusal with a condition that has no value for an environment never holds there, and `is` keeps nothing apart.
Refusals are tried in the order written: a throttling code is written before an authentication one that a reply may also match.

## Order references

`[orders]` says how a reference names an order, the same in a placement's reply, in both listings and in a cancel:

```toml
[orders]
reference = "{branch}:{order_id}"
unique_references = true
```

`reference` is made of the words `order_id`, `branch` and `symbol`, each once and `order_id` always, with a separator between two of them, one character and not a control character, so that a cancel splits it back; `{order_id}` by default.
`unique_references` states that the broker never reuses a reference in the account, even on a later day; `false` by default.

A part is the reply's field as written, an integer in its decimal digits: `0001` and `1` are two orders, and no spelling stands for another.
A reference names an order in the account it was placed from, and only that day unless `unique_references` is `true`.
A part that is empty or holds any of the reference's separators leaves a reference unreadable: a placement's outcome is then unknown, and a listing is incomplete.

## Pages

A section of `[paging]` is a rule a call names with `paging`:

```toml
[paging.cont]
request = { "headers.cont-yn" = { next = "Y" } }
more = { "headers.cont-yn" = ["Y"] }
last = { "headers.cont-yn" = ["N"] }
absent = "last"
carry = { "headers.next-key" = "headers.next-key" }
```

| Key | Value |
| --- | --- |
| `request` | fields sent on each page: `first` on the first, none when absent, and `next` on the others; `next = "+1"` counts pages from `first` |
| `more` | one reply field and the values that say another page follows |
| `last` | the same field's values that say this page is the last; the same field only; `"other"`, any value but `more`'s, or none |
| `absent` | `"last"`: a reply without the `more` field is the last page |
| `carry` | request fields and the reply fields they are sent back from, such as a cursor |
| `full_page` | a page of this many rows makes the listing incomplete |
| `max_pages` | the most pages a listing reads; 100 by default |
| `page_size` | a page of fewer rows is the last; `next = "+1"` needs it or `more` |
| `before` | bars: `"oldest - 1ms"`, the next page asks for bars before the page's oldest row less the offset, in `ms` or `s`; with `same day` at the end, the listing ends where that is another day |
| `always` | bars: `true`, pages even when the query does not page through |
| `cursor` | `"text"`: where another page would be read, a carried body field that is not a JSON string, null or absent fails the read |
| `ends` | `"partial"`: a cursor missing, empty or repeated, a page that adds no row, or `max_pages` ends the listing with what it has, and a series carries the last cursor; with `before`, a bar not older than the last bar kept, on its page too, is read and checked, then left out and not counted, and a short series carries its oldest bar's time |

`headers.NAME` names a header, in a request or a reply.
A field sent on a page replaces the call's own field of that name, a header whatever its case.
With `more`, only a value of `more` with what the next request needs goes on, and only a value of `last`, or a missing field with `absent = "last"`, ends the listing; any other value makes it incomplete.
A page that offers another but holds no row makes the listing incomplete.
Only a missing field is absent: an object, an array, `null` or a path through a non-object makes the listing incomplete.
Without `more`, a listing goes on while a carried field has a value and ends when none has.
A listing that is incomplete, or stops at `max_pages` with more offered, is never read as the absence of an order.
Bars page only where the query pages through, unless the rule says `always`; a series keeps the newest bars it read.
A page's rows are the array where the paths of the call's words meet; a reply without it is incomplete.
