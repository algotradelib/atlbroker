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
    pub span: Span,
}

pub type Word = &'static str;

/// A broker's codes for one field: `code = "word"`.
#[derive(Clone, Debug)]
pub struct Table {
    pub field: String,
    pub span: Span,
    pub entries: Vec<(String, String, Span)>,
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
        "filled",
        "remaining",
        "average_price",
        "ordered_at",
        "date",
        "time",
    ];
    match op {
        None => &["token", "expires_in", "expires_at"],
        Some(Op::Quote) => &["symbol", "price", "volume", "date", "time"],
        Some(Op::Bars) => &["date", "time", "open", "high", "low", "close", "volume", "traded_value"],
        Some(Op::Holdings) => &[
            "symbol",
            "name",
            "quantity",
            "sellable",
            "average_price",
            "last_price",
            "market_value",
            "profit_loss",
        ],
        Some(Op::Instrument) => &["symbol", "name", "lot", "tick"],
        Some(Op::BuyingPower) => &["cash", "currency"],
        Some(Op::Place | Op::Cancel) => &["order_id", "branch", "symbol"],
        Some(Op::WorkingOrders | Op::OrderHistory) => ROWS,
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
        Some(Op::Instrument | Op::Place | Op::Cancel) => &[],
    }
}

/// Words written with a format, such as `"date YYYYMMDD"`.
const DATED: &[Word] = &["date", "time", "ordered_at", "expires_at"];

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
        ],
        "time_in_force" => &["day", "ioc", "fok", "gtc"],
        "interval" => super::hosts::INTERVALS,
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
            "replaced",
        ],
        _ => &[],
    }
}

/// A reply word whose field is read through a value table.
pub fn reply_kind(word: Word) -> Option<&'static str> {
    ["side", "order_type", "time_in_force", "status"]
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
                Kind::Table(_) => self.mapped(&e.value, &format!("{path}.{}", e.key), &field, op, out),
                Kind::Str(text) => {
                    if let Some((word, format)) = self.word(text, e.value.span, op) {
                        out.push(Mapped {
                            path: field,
                            key: e.key.clone(),
                            word,
                            format,
                            span: e.value.span,
                        });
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

    /// `WORD` or `WORD FORMAT`.
    fn word(&mut self, text: &str, span: Span, op: Option<Op>) -> Option<(Word, Option<Format>)> {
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
        Some((word, format))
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
            };
            for c in codes {
                if let Some(word) = self.str_of(&c.value, &format!("`{path}.{}`", c.key)) {
                    table.entries.push((c.key.clone(), word.to_string(), c.value.span));
                }
            }
            out.push(table);
        }
        out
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
