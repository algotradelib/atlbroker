# Diagnostics

`atlbroker check SPEC` prints every error it finds with its file, line and column, and exits 1; with `--json`, one JSON object per line on standard output.
It reads every section first, and checks across sections only once they all read.
Each error has a stable code:

## The file

### `toml-syntax`

The file is not valid TOML.

### `api-array`

`[[api]]`: a file holds one broker, as `[api]`.

### `wrong-type`

A value of the wrong TOML type, such as a number where a string goes.

### `unknown-key`

A key the table does not have; the nearest known key is named.
Also a key beside `incomplete`, and in `[calendar]` a key beside `open = "always"`, `paging` beside `unlisted` or `days`, `open` or `closed` beside `unlisted`, and a case such as `[calendar.demo]`.

### `missing-key`

A required key or section is missing; in `[calendar]`, `covers` with `unlisted` or `open = "always"`, `open` and `closed` without `unlisted`, and `ends = "partial"` on its pager.

### `unknown-value`

A value outside its choices, such as a method or a country.

### `bad-value`

A value of the right type in the wrong form, such as a time, a URL, a name, a body on a GET, a brace in a condition, a reference's separator of more than one character, or `last` on another field than `more`.

### `unknown-name`

A name that is not declared: a host, a paging rule, a login field, an option, a request field in a path, an environment no host serves, or `{token}` without `[token]`.
Also a value table that no field sends or reads through.

### `no-daily-bars`

`[market]`'s intervals lack `1d`, by which a run proves the market day.

## Templates

### `bad-placeholder`

A placeholder that does not read: an unclosed brace, or nothing in it.

### `unknown-placeholder`

A placeholder that names no value atlbroker knows.

### `unbound-placeholder`

A placeholder the call has no value for, such as `{quantity}` in a quote or in a cancel.

### `absent-value`

A placeholder whose value may be absent, written without `?` or `or`.

### `unknown-format`

A format that does not read, or a format on a value or a word that takes none.

## Calls

### `missing-operation`

A section of the profile is missing; only `[buying_power]` may be left out.

### `unsafe-method`

Place or cancel is `GET`, which a client may send twice.

### `missing-binding`

Place does not send `{quantity}`, or `{price}` in a limit order, or cancel does not send every part of the order's reference, in some order it can send.
Also a call with no path, or no value for a field of its path, in some environment or side.

### `no-side`

A value by side on a call that has none.

### `two-tables`

A call sends a side, an order type or a time in force through two value tables of different words.

## Replies

### `unknown-word`

A reply field or a table entry read as a word its call or its kind does not have.

### `missing-word`

A call does not read a word it needs, or a part of the order's reference, or half of a calendar's pair of times.

### `missing-format`

A date or a time without its format.

### `wildcard`

A condition with a wildcard, which also stands for a reply that lacks the field.

### `overlapping-outcomes`

A reply could be both a success and a refusal, or a page value both says another page follows and that it is the last, or a calendar row both open and closed.

### `misplaced-refusal`

A call other than place and cancel lists refusals; a listed order's status is read through `[values]`.

### `no-next-page`

A paging rule says when another page follows but sends nothing to ask for it.
