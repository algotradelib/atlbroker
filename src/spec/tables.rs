//! What a reply's fields mean (`response`), and `[values]`: a broker's codes as plain words.

use super::template::{FORMATS, Format};
use super::{Op, Reader, nearest};
use crate::diag::{Code, Span};
use crate::toml::{Kind, Node};

/// A reply field read as a word, such as `stck_prpr = "price"`.
#[derive(Clone, Debug)]
pub struct Mapped {
    /// The field's path from the reply's root, dotted.
    pub path: String,
    /// The key as written, which names the field's value table.
    pub key: String,
    pub word: Word,
    pub format: Option<Format>,
    pub form: Option<Form>,
    /// `unsigned`, before any other form: the sign is dropped.
    pub unsigned: bool,
    /// `required` (true) or `optional` (false), last.
    pub presence: Option<bool>,
    pub span: Span,
}

/// How a word's text is changed as it is read: `unsigned`, `unless 0`, `unless FIELD=VALUE` (absent where the row's
/// field is that text), `KRW-{}` (added) or `from A{}` (stripped).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    /// A listed order's `quantity or filled`: the filled quantity where the field is absent.
    OrFilled,
    UnlessZero,
    /// `return percent`: a percentage read as a ratio.
    Percent,
    UnlessField(String),
    /// `when FIELD=VALUE`: absent unless the row's field is that text.
    WhenField(String),
    Add(String),
    Strip(String),
}

/// The words read as numbers.
pub const NUMBERS: &[Word] = &[
    "price",
    "amount",
    "volume",
    "open",
    "high",
    "low",
    "close",
    "traded_value",
    "quantity",
    "sellable",
    "average_price",
    "last_price",
    "market_value",
    "profit_loss",
    "lot",
    "tick",
    "cash",
    "filled",
    "remaining",
    "rejected",
    "expires_in",
    "trigger_price",
    "commission",
    "tax",
    "filled_amount",
    "purchase_value",
    "return",
    "bid",
    "ask",
    "bid_quantity",
    "ask_quantity",
];

pub type Word = &'static str;

/// A broker's codes for one field: `code = "word"`.
#[derive(Clone, Debug)]
pub struct Table {
    pub field: String,
    pub span: Span,
    /// Codes sent and read; several words to one code are several entries.
    pub entries: Vec<(String, String, Span)>,
    /// `CODE = { read = "word" }`: read, never sent.
    pub read_only: Vec<(String, String, Span)>,
    /// `omit = [words]`: words that leave the field out.
    pub omit: Vec<(String, Span)>,
    /// `contains = { ... }`: a reply's text is read by a code it holds.
    pub contains: bool,
}

impl Table {
    /// Every word the table holds, with its code (empty for `omit`).
    pub fn words(&self) -> impl Iterator<Item = (&str, &str, Span)> {
        self.entries
            .iter()
            .chain(&self.read_only)
            .map(|(c, w, s)| (c.as_str(), w.as_str(), *s))
            .chain(self.omit.iter().map(|(w, s)| ("", w.as_str(), *s)))
    }

    /// The words it sends, `omit`'s included.
    pub fn sent(&self) -> Vec<&str> {
        let sent = self.entries.iter().map(|(_, w, _)| w.as_str());
        sent.chain(self.omit.iter().map(|(w, _)| w.as_str())).collect()
    }
}

/// A word of a kind, or for order type and time in force a pair of both such as `limit ioc`, and for those and
/// session a pair followed by a session, `limit day, after hours`; a pair without one is the regular session.
pub fn of_kind(word: &str, kind: &str) -> bool {
    let pair = |w: &str| {
        w.rsplit_once(' ')
            .is_some_and(|(t, l)| kind_words("order_type").contains(&t) && kind_words("time_in_force").contains(&l))
    };
    let shape = |w: &str| {
        ["order_type", "time_in_force"]
            .iter()
            .any(|k| kind_words(k).contains(&w))
            || pair(w)
    };
    let sessions = kind_words("session");
    match (kind, word.split_once(", ")) {
        ("order_type" | "time_in_force" | "session", Some((head, session))) => {
            sessions.contains(&session) && (kind == "session" || of_kind(head, kind))
        }
        ("session", None) => sessions.contains(&word) || shape(word),
        ("interval", _) => super::hosts::interval(word).is_some(),
        _ => kind_words(kind).contains(&word) || matches!(kind, "order_type" | "time_in_force") && pair(word),
    }
}

/// The words a reply may be read as, by call; `[token]` is `None`.
pub fn words(op: Option<Op>) -> &'static [Word] {
    const ROWS: &[Word] = &[
        "order_id",
        "branch",
        "symbol",
        "name",
        "side",
        "order_type",
        "time_in_force",
        "status",
        "quantity",
        "price",
        "amount",
        "filled",
        "remaining",
        "rejected",
        "average_price",
        "ordered_at",
        "date",
        "time",
        "session",
        "venue",
        "trigger_price",
        "canceled_at",
        "filled_at",
        "commission",
        "tax",
        "filled_amount",
        "country",
        "currency",
    ];
    match op {
        None => &["token", "expires_in", "expires_at"],
        Some(Op::Quote) => &[
            "symbol",
            "price",
            "volume",
            "date",
            "time",
            "currency",
            "bid",
            "ask",
            "bid_quantity",
            "ask_quantity",
        ],
        Some(Op::Bars) => &[
            "symbol",
            "currency",
            "date",
            "time",
            "open",
            "high",
            "low",
            "close",
            "volume",
            "traded_value",
        ],
        Some(Op::Holdings) => &[
            "symbol",
            "name",
            "quantity",
            "sellable",
            "average_price",
            "last_price",
            "market_value",
            "profit_loss",
            "purchase_value",
            "return",
            "country",
            "currency",
        ],
        Some(Op::Instrument) => &[
            "symbol",
            "name",
            "lot",
            "tick",
            "english_name",
            "isin",
            "segment",
            "security_type",
            "listing",
        ],
        Some(Op::BuyingPower) => &["cash", "currency"],
        Some(Op::Place) => &["order_id", "branch", "symbol"],
        Some(Op::Cancel) => &["order_id", "branch", "symbol", "time"],
        Some(Op::WorkingOrders | Op::OrderHistory) => ROWS,
        Some(Op::Calendar) => &[
            "date",
            "opens_at",
            "closes_at",
            "extended_opens_at",
            "extended_closes_at",
        ],
    }
}

/// The words each call must read; an inner list is satisfied by any one of its words.
pub fn required(op: Option<Op>) -> &'static [&'static [Word]] {
    match op {
        None => &[&["token"]],
        Some(Op::Quote) => &[&["price"]],
        Some(Op::Bars) => &[
            &["date", "time"],
            &["open"],
            &["high"],
            &["low"],
            &["close"],
            &["volume"],
        ],
        Some(Op::Holdings) => &[&["symbol"], &["quantity"]],
        Some(Op::BuyingPower) => &[&["cash"]],
        Some(Op::WorkingOrders | Op::OrderHistory) => &[&["symbol"], &["side"], &["quantity"]],
        Some(Op::Calendar) => &[&["date"]],
        Some(Op::Instrument | Op::Place | Op::Cancel) => &[],
    }
}

/// Words written with a format, such as `"date YYYYMMDD"`.
const DATED: &[Word] = &[
    "date",
    "time",
    "ordered_at",
    "expires_at",
    "canceled_at",
    "filled_at",
    "opens_at",
    "closes_at",
    "extended_opens_at",
    "extended_closes_at",
];

/// The words of a value table's kind.
pub fn kind_words(kind: &str) -> &'static [&'static str] {
    match kind {
        "side" => &["buy", "sell"],
        "order_type" => &[
            "limit",
            "market",
            "conditional limit",
            "best limit",
            "primary limit",
            "mid price",
            "stop limit",
            "closing price",
        ],
        "time_in_force" => &["day", "ioc", "fok", "gtc"],
        "session" => &[
            "regular",
            "opening auction",
            "closing auction",
            "pre market",
            "after hours",
            "after hours auction",
            "after market",
            "gtp",
        ],
        "security_type" => &[
            "stock",
            "foreign stock",
            "depositary receipt",
            "infrastructure fund",
            "reit",
            "etf",
            "foreign etf",
            "etn",
            "stock warrant",
            "crypto",
        ],
        "listing" => &["scheduled", "active", "delisted"],
        "interval" => &[super::hosts::INTERVAL_FORM],
        "adjusted" => &["adjusted", "unadjusted"],
        "venue" => super::hosts::VENUES,
        "status" => &[
            "open",
            "partially filled",
            "filled",
            "canceled",
            "rejected",
            "expired",
            "cancel pending",
            "replace pending",
            "cancel rejected",
            "replace rejected",
            "replaced",
        ],
        _ => &[],
    }
}

/// A reply word whose field is read through a value table.
pub fn reply_kind(word: &str) -> Option<&'static str> {
    [
        "side",
        "order_type",
        "time_in_force",
        "status",
        "session",
        "venue",
        "security_type",
        "listing",
    ]
    .into_iter()
    .find(|k| *k == word)
}

impl Reader<'_> {
    /// `field = "word"`, or `field = { ... }` for the fields inside an object or the rows of an array.
    pub(super) fn mapping(&mut self, node: &Node, path: &str, op: Option<Op>) -> Vec<Mapped> {
        let mut out = vec![];
        self.mapped(node, path, "", op, &mut out);
        out
    }

    fn mapped(&mut self, node: &Node, path: &str, at: &str, op: Option<Op>, out: &mut Vec<Mapped>) {
        let Some(entries) = self.any_table(node, path) else {
            return;
        };
        for e in entries {
            let field = if at.is_empty() {
                e.key.clone()
            } else {
                format!("{at}.{}", e.key)
            };
            match &e.value.kind {
                _ if e.key.contains('[') && !self.pick(&e.key, e.key_span, op) => {}
                Kind::Table(_) => self.mapped(&e.value, &format!("{path}.{}", e.key), &field, op, out),
                Kind::Str(_) | Kind::Array(_) => {
                    let texts: Vec<&Node> = match &e.value.kind {
                        Kind::Array(items) => items.iter().collect(),
                        _ => vec![&e.value],
                    };
                    for node in texts {
                        let Some(text) = self.str_of(node, &format!("`{path}.{}`", e.key)) else {
                            continue;
                        };
                        let mut parts: Vec<&str> = text.split(' ').collect();
                        let presence = match parts.last() {
                            Some(&"required") if parts.len() > 1 => Some(true),
                            Some(&"optional") if parts.len() > 1 => Some(false),
                            _ => None,
                        };
                        if presence.is_some() {
                            parts.pop();
                        }
                        let unsigned = parts.len() > 1 && parts[1] == "unsigned" && NUMBERS.contains(&parts[0]);
                        if unsigned {
                            parts.remove(1);
                        }
                        if let Some((word, format, form)) = self.word(&parts.join(" "), node.span, op) {
                            let allowed = match presence {
                                Some(true) => {
                                    ["symbol", "expires_in", "expires_at"].contains(&word) || NUMBERS.contains(&word)
                                }
                                Some(false) => word == "open",
                                None => true,
                            };
                            if !allowed {
                                self.error(
                                    Code::BadValue,
                                    "`required` is for symbol, expires_in, expires_at and number words, and `optional` for open",
                                    node.span,
                                    "here",
                                );
                            }
                            out.push(Mapped {
                                path: field.clone(),
                                key: e.key.clone(),
                                word,
                                format,
                                form,
                                unsigned,
                                presence,
                                span: node.span,
                            });
                        }
                    }
                }
                _ => self.error(
                    Code::WrongType,
                    format!(
                        "`{path}.{}` is a word or a table of fields, not {}",
                        e.key,
                        e.value.type_name()
                    ),
                    e.value.span,
                    "here",
                ),
            }
        }
    }

    /// A row pick, `name[field=value]` with `first ` or `last ` before the field where rows may repeat; the value is
    /// literal or `{symbol}`, or `{currency}` in buying power.
    fn pick(&mut self, key: &str, span: Span, op: Option<Op>) -> bool {
        let inner = key
            .split_once('[')
            .and_then(|(_, rest)| rest.strip_suffix(']'))
            .map(|p| p.strip_prefix("first ").or(p.strip_prefix("last ")).unwrap_or(p));
        let value = inner
            .and_then(|p| p.split_once('='))
            .filter(|(f, v)| !f.is_empty() && !v.is_empty());
        let ok = value.is_some_and(|(f, v)| {
            let bad = |t: &str| t.contains(['.', '[', ']', '{', '}', '=']);
            !bad(f) && (v == "{symbol}" || v == "{currency}" && op == Some(Op::BuyingPower) || !bad(v))
        });
        if !ok {
            self.error(
                Code::BadValue,
                format!("`{key}` is not a row pick: `name[field=value]`, `first` or `last` before the field, the value literal or `{{symbol}}`"),
                span,
                "here",
            );
        }
        ok
    }

    /// `WORD`, `WORD FORMAT` for a date or a time, or `WORD FORM`.
    fn word(&mut self, text: &str, span: Span, op: Option<Op>) -> Option<(Word, Option<Format>, Option<Form>)> {
        let (name, format) = match text.split_once(' ') {
            Some((n, f)) => (n, Some(f.trim())),
            None => (text, None),
        };
        let known = words(op);
        let call = op.map_or("token", Op::name);
        let Some(word) = known.iter().find(|w| **w == name).copied() else {
            let mut d = crate::diag::Diag::new(
                Code::UnknownWord,
                format!("`{name}` is not a word {call} reads: {}", known.join(", ")),
                span,
                "unknown",
            );
            if let Some(near) = nearest(name, known) {
                d = d.note(format!("did you mean `{near}`?"));
            }
            self.diags.push(d);
            return None;
        };
        let dated = DATED.contains(&word);
        let numeric = NUMBERS.contains(&word);
        let form = match format.filter(|_| !dated) {
            Some("unless 0") if numeric => Some(Form::UnlessZero),
            Some("percent") if word == "return" => Some(Form::Percent),
            Some("or filled") if word == "quantity" && matches!(op, Some(Op::WorkingOrders | Op::OrderHistory)) => {
                Some(Form::OrFilled)
            }
            Some(f)
                if numeric
                    && f.strip_prefix("unless ")
                        .is_some_and(|c| c.split_once('=').is_some_and(|(k, _)| !k.is_empty())) =>
            {
                Some(Form::UnlessField(f["unless ".len()..].to_string()))
            }
            Some(f)
                if numeric
                    && f.strip_prefix("when ")
                        .is_some_and(|c| c.split_once('=').is_some_and(|(k, _)| !k.is_empty())) =>
            {
                Some(Form::WhenField(f["when ".len()..].to_string()))
            }
            Some(f) if word == "symbol" && f.matches("{}").count() == 1 => Some(match f.strip_prefix("from ") {
                Some(strip) => Form::Strip(strip.to_string()),
                None => Form::Add(f.to_string()),
            }),
            _ => None,
        };
        if form.is_some() {
            return Some((word, None, form));
        }
        let format = match (format, dated) {
            (None, false) => None,
            (None, true) => {
                self.error(
                    Code::MissingFormat,
                    format!("`{word}` needs its format, such as \"{word} YYYYMMDD\""),
                    span,
                    "no format",
                );
                return None;
            }
            (Some(f), false) => {
                self.error(
                    Code::UnknownFormat,
                    format!("`{word}` takes no format, not `{f}`"),
                    span,
                    "here",
                );
                return None;
            }
            (Some(f), true) => match Format::parse(f) {
                Some(p) if word != "date" || p.is_date() => Some(p),
                _ => {
                    let want = if word == "date" {
                        "a date pattern such as YYYYMMDD"
                    } else {
                        FORMATS
                    };
                    self.error(
                        Code::UnknownFormat,
                        format!("`{f}` is not a format of `{word}`: {want}"),
                        span,
                        "here",
                    );
                    return None;
                }
            },
        };
        Some((word, format, None))
    }

    /// `[values]`: a table per field, from the broker's code to the plain word.
    pub(super) fn values(&mut self, node: &Node) -> Vec<Table> {
        let Some(entries) = self.any_table(node, "values") else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let path = format!("values.{}", e.key);
            let Some(codes) = self.any_table(&e.value, &path) else {
                continue;
            };
            let mut table = Table {
                field: e.key.clone(),
                span: e.key_span,
                entries: vec![],
                read_only: vec![],
                omit: vec![],
                contains: false,
            };
            for c in codes {
                let what = format!("`{path}.{}`", c.key);
                match (c.key.as_str(), &c.value.kind) {
                    ("contains", Kind::Table(inner)) => {
                        table.contains = true;
                        for i in inner {
                            if let Some(word) = self.str_of(&i.value, &format!("`{path}.contains.{}`", i.key)) {
                                table.entries.push((i.key.clone(), word.to_string(), i.value.span));
                            }
                        }
                    }
                    ("omit", _) => {
                        for (word, span) in self.words_of(&c.value, &what) {
                            table.omit.push((word, span));
                        }
                    }
                    (_, Kind::Table(inner)) => match &inner[..] {
                        [r] if r.key == "read" => {
                            if let Some(word) = self.str_of(&r.value, &format!("`{path}.{}.read`", c.key)) {
                                table.read_only.push((c.key.clone(), word.to_string(), r.value.span));
                            }
                        }
                        _ => self.error(
                            Code::UnknownKey,
                            format!("{what} is a word, a list of words or `{{ read = \"word\" }}`"),
                            c.value.span,
                            "here",
                        ),
                    },
                    _ => {
                        for (word, span) in self.words_of(&c.value, &what) {
                            table.entries.push((c.key.clone(), word, span));
                        }
                    }
                }
            }
            out.push(table);
        }
        out
    }
}

impl Reader<'_> {
    /// A word, or a list of words.
    pub(super) fn words_of(&mut self, node: &Node, what: &str) -> Vec<(String, Span)> {
        let items: Vec<&Node> = match &node.kind {
            Kind::Array(items) => items.iter().collect(),
            _ => vec![node],
        };
        items
            .into_iter()
            .filter_map(|n| self.str_of(n, what).map(|w| (w.to_string(), n.span)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::diag::Code;
    use crate::spec::tests::{codes, read_text, sample_with};

    #[test]
    fn replies_read_as_known_words() {
        let d = read_text(&sample_with("last = \"price\"", "last = \"prcie\"")).unwrap_err();
        assert_eq!(d[0].code, Code::UnknownWord);
        assert_eq!(d[0].notes, ["did you mean `price`?"]);
        assert_eq!(
            codes(&sample_with("day = \"date YYYYMMDD\"", "day = \"date\"")),
            [Code::MissingFormat]
        );
        assert_eq!(
            codes(&sample_with("day = \"date YYYYMMDD\"", "day = \"date HHmmss\"")),
            [Code::UnknownFormat]
        );
        assert_eq!(
            codes(&sample_with("last = \"price\"", "last = \"price x\"")),
            [Code::UnknownFormat]
        );
    }

    #[test]
    fn a_call_reads_what_it_needs() {
        assert_eq!(
            codes(&sample_with("last = \"price\"", "last = \"volume\"")),
            [Code::MissingWord]
        );
        assert_eq!(
            codes(&sample_with("cash = \"cash\"", "cash = \"currency\"")),
            [Code::MissingWord]
        );
    }

    #[test]
    fn a_table_holds_words_of_its_use() {
        let text = sample_with("SELL = \"sell\"", "SELL = \"short\"");
        assert_eq!(codes(&text), [Code::UnknownWord]);
        assert_eq!(codes(&sample_with("D = \"1d\"", "D = \"1x\"")), [Code::UnknownWord]);
        assert_eq!(codes(&sample_with("adj = { Y", "adjust = { Y")), [Code::UnknownName]);
    }
}
