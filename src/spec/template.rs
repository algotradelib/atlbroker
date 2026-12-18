//! Templates: literal text with `{placeholders}`, and the date and time formats they and replies are written in.

use super::Reader;
use crate::diag::{Code, Span};
use crate::toml::Node;

/// A value a call sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Name {
    Symbol,
    Side,
    Quantity,
    Price,
    OrderType,
    TimeInForce,
    Venue,
    Interval,
    Count,
    Before,
    Adjusted,
    Currency,
    From,
    To,
    OrderId,
    Branch,
    Token,
    Now,
    /// An order's flag, `true` or absent: a JSON body sends it as a boolean.
    ConfirmHighValue,
    Login(String),
    Option(String),
}

impl Name {
    fn parse(text: &str) -> Option<Name> {
        if let Some(field) = text.strip_prefix("login.") {
            return Some(Name::Login(field.to_string()));
        }
        if let Some(option) = text.strip_prefix("option.") {
            return Some(Name::Option(option.to_string()));
        }
        Some(match text {
            "symbol" => Name::Symbol,
            "side" => Name::Side,
            "quantity" => Name::Quantity,
            "price" => Name::Price,
            "order_type" => Name::OrderType,
            "time_in_force" => Name::TimeInForce,
            "venue" => Name::Venue,
            "interval" => Name::Interval,
            "count" => Name::Count,
            "before" => Name::Before,
            "adjusted" => Name::Adjusted,
            "currency" => Name::Currency,
            "from" => Name::From,
            "to" => Name::To,
            "order_id" => Name::OrderId,
            "branch" => Name::Branch,
            "token" => Name::Token,
            "now" => Name::Now,
            "confirm_high_value" => Name::ConfirmHighValue,
            _ => return None,
        })
    }

    /// The kind of words a value table read through this name holds.
    pub fn table_kind(&self) -> Option<&'static str> {
        Some(match self {
            Name::Side => "side",
            Name::OrderType => "order_type",
            Name::TimeInForce => "time_in_force",
            Name::Interval => "interval",
            Name::Adjusted => "adjusted",
            Name::Venue => "venue",
            _ => return None,
        })
    }
}

/// What a placeholder sends when its value is absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Absent {
    /// Nothing written: the value is never absent where it is used.
    Required,
    /// `?`: the field or header is left out.
    Omit,
    /// `or TEXT`: TEXT is sent; `''` is the empty text.
    Or(String),
    /// `{before ... or now}`: the time of the call.
    Now,
    /// `{before ... or today}`: the start of the market's day.
    Today,
}

/// `start` or `end`: the instant a date begins, or begins plus 24 hours; `left`: the bars a page still wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
    Left,
}

#[derive(Clone, Debug)]
pub struct Placeholder {
    pub name: Name,
    pub text: String,
    pub format: Option<Format>,
    pub absent: Absent,
    pub edge: Option<Edge>,
    /// Added to the value: milliseconds for a time, a number for `{count}`.
    pub offset: i64,
    /// `{count max N}`.
    pub cap: Option<i64>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Piece {
    Lit(String),
    Ph(Placeholder),
}

#[derive(Clone, Debug)]
pub struct Template {
    pub pieces: Vec<Piece>,
    pub span: Span,
}

impl Template {
    pub fn placeholders(&self) -> impl Iterator<Item = &Placeholder> {
        self.pieces.iter().filter_map(|p| match p {
            Piece::Ph(ph) => Some(ph),
            Piece::Lit(_) => None,
        })
    }

    /// The template is one placeholder and nothing else.
    pub fn only(&self) -> Option<&Placeholder> {
        match &self.pieces[..] {
            [Piece::Ph(ph)] => Some(ph),
            _ => None,
        }
    }
}

/// How a date or a time is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    /// Made of `YYYY`, `MM`, `DD`, `HH`, `mm`, `ss`, `SSS` and the separators `-`, `:`, `.`, `/`, `T` and space.
    Pattern(String),
    Rfc3339,
    EpochSeconds,
    EpochMillis,
}

const TOKENS: &[&str] = &["YYYY", "SSS", "MM", "DD", "HH", "mm", "ss"];
const SEPARATORS: &[char] = &['-', ':', '.', '/', 'T', ' '];

impl Format {
    pub fn parse(text: &str) -> Option<Format> {
        match text {
            "RFC 3339" => return Some(Format::Rfc3339),
            "epoch s" => return Some(Format::EpochSeconds),
            "epoch ms" => return Some(Format::EpochMillis),
            _ => {}
        }
        let mut rest = text;
        let mut tokens = 0;
        while !rest.is_empty() {
            if let Some(t) = TOKENS.iter().find(|t| rest.starts_with(**t)) {
                rest = &rest[t.len()..];
                tokens += 1;
            } else if rest.starts_with(SEPARATORS) {
                rest = &rest[1..];
            } else {
                return None;
            }
        }
        (tokens > 0).then(|| Format::Pattern(text.to_string()))
    }

    /// A day and nothing finer: `YYYY`, `MM` and `DD` with separators.
    pub fn is_date(&self) -> bool {
        match self {
            Format::Pattern(p) => {
                let stripped: String = p.chars().filter(|c| !SEPARATORS.contains(c)).collect();
                ["YYYY", "MM", "DD"].iter().all(|t| stripped.matches(t).count() == 1) && stripped.len() == 8
            }
            _ => false,
        }
    }
}

pub const FORMATS: &str =
    "a pattern of YYYY, MM, DD, HH, mm, ss and SSS (such as YYYYMMDD or HH:mm:ss), RFC 3339, epoch s or epoch ms";

impl Reader<'_> {
    /// A template from a string node; placeholders are checked against the names atlbroker knows, and their formats.
    pub(super) fn template(&mut self, node: &Node, what: &str) -> Option<Template> {
        let text = self.str_of(node, what)?;
        let base = self.contents(node, text);
        let at = |from: usize, to: usize| match base {
            Some(b) => Span::new(b + from, b + to),
            None => node.span,
        };
        let mut pieces = vec![];
        let mut lit = String::new();
        let mut i = 0;
        let bytes = text.as_bytes();
        let mut ok = true;
        while i < text.len() {
            match bytes[i] {
                b'{' if bytes.get(i + 1) == Some(&b'{') => {
                    lit.push('{');
                    i += 2;
                }
                b'}' if bytes.get(i + 1) == Some(&b'}') => {
                    lit.push('}');
                    i += 2;
                }
                b'{' => {
                    let Some(len) = text[i..].find('}') else {
                        self.error(Code::BadPlaceholder, "a `{` is not closed", at(i, i + 1), "opened here");
                        return None;
                    };
                    if !lit.is_empty() {
                        pieces.push(Piece::Lit(std::mem::take(&mut lit)));
                    }
                    match self.placeholder(&text[i + 1..i + len], at(i, i + len + 1)) {
                        Some(ph) => pieces.push(Piece::Ph(ph)),
                        None => ok = false,
                    }
                    i += len + 1;
                }
                _ => {
                    let c = text[i..].chars().next().unwrap_or_default();
                    lit.push(c);
                    i += c.len_utf8();
                }
            }
        }
        if !lit.is_empty() {
            pieces.push(Piece::Lit(lit));
        }
        ok.then_some(Template {
            pieces,
            span: node.span,
        })
    }

    /// `NAME`, `NAME FORMAT`, either followed by `?` or by `or TEXT`.
    fn placeholder(&mut self, inner: &str, span: Span) -> Option<Placeholder> {
        let text = inner.trim();
        let (body, absent) = if let Some(body) = text.strip_suffix('?') {
            (body.trim_end(), Absent::Omit)
        } else if let Some((body, or)) = text
            .split_once(" or ")
            .or_else(|| text.strip_suffix(" or").map(|b| (b, "")))
        {
            let or = or.trim();
            let value = if or == "''" { String::new() } else { or.to_string() };
            if value.is_empty() && or != "''" {
                self.error(
                    Code::BadPlaceholder,
                    "`or` needs a text: write `or ''` for the empty one",
                    span,
                    "here",
                );
                return None;
            }
            (body.trim_end(), Absent::Or(value))
        } else {
            (text, Absent::Required)
        };
        let (name_text, mut rest) = body.split_once(' ').map_or((body, ""), |(n, r)| (n, r.trim()));
        let mut edge = None;
        for (word, e) in [("start", Edge::Start), ("end", Edge::End), ("left", Edge::Left)] {
            if rest == word || rest.starts_with(&format!("{word} ")) {
                edge = Some(e);
                rest = rest[word.len()..].trim_start();
            }
        }
        let mut offset = 0;
        let sign = match rest.chars().next() {
            Some('+') => 1,
            Some('-') => -1,
            _ => 0,
        };
        if sign != 0 {
            let (amount, after) = rest[1..]
                .trim_start()
                .split_once(' ')
                .unwrap_or((rest[1..].trim_start(), ""));
            let Some(v) = amount_of(amount, name_text == "count") else {
                self.error(
                    Code::BadPlaceholder,
                    format!("`{amount}` is not an amount: a whole number, with ms, s, h or d for a time"),
                    span,
                    "here",
                );
                return None;
            };
            offset = sign * v;
            rest = after.trim();
        }
        let mut cap = None;
        if let Some(after) = rest.strip_prefix("max ") {
            let (n, after) = after.split_once(' ').unwrap_or((after, ""));
            cap = n.parse::<i64>().ok().filter(|n| *n > 0);
            if cap.is_none() {
                self.error(
                    Code::BadPlaceholder,
                    format!("`max {n}` is not a whole number above 0"),
                    span,
                    "here",
                );
                return None;
            }
            rest = after.trim();
        }
        let format_text = (!rest.is_empty()).then_some(rest);
        if name_text.is_empty() {
            self.error(Code::BadPlaceholder, "an empty placeholder: name a value", span, "here");
            return None;
        }
        let Some(name) = Name::parse(name_text) else {
            self.error(
                Code::UnknownPlaceholder,
                format!("`{{{name_text}}}` is not a value atlbroker knows"),
                span,
                "unknown",
            );
            return None;
        };
        let timed = matches!(name, Name::Before | Name::From | Name::To | Name::Now);
        let misplaced = if edge == Some(Edge::Left) && name != Name::Count {
            Some("`left`")
        } else if edge.is_some_and(|e| e != Edge::Left) && !matches!(name, Name::From | Name::To) {
            Some("`start` and `end`")
        } else if offset != 0 && !timed && name != Name::Count {
            Some("an offset")
        } else if cap.is_some() && name != Name::Count {
            Some("`max`")
        } else {
            None
        };
        if let Some(what) = misplaced {
            self.error(
                Code::BadPlaceholder,
                format!("`{{{name_text}}}` takes no {what}"),
                span,
                "here",
            );
            return None;
        }
        let absent = match absent {
            Absent::Or(t) if t == "now" && name == Name::Before => Absent::Now,
            Absent::Or(t) if t == "today" && name == Name::Before => Absent::Today,
            other => other,
        };
        let dated = timed;
        let format = match (format_text, dated) {
            (None, false) => None,
            (None, true) => {
                self.error(
                    Code::MissingFormat,
                    format!("`{{{name_text}}}` needs a format, such as `{{{name_text} YYYYMMDD}}`"),
                    span,
                    "no format",
                );
                return None;
            }
            (Some(f), false) => {
                self.error(
                    Code::UnknownFormat,
                    format!("`{{{name_text}}}` takes no format, not `{f}`"),
                    span,
                    "here",
                );
                return None;
            }
            (Some(f), true) => {
                let parsed = Format::parse(f);
                let date_only = matches!(name, Name::From | Name::To) && edge.is_none();
                match parsed {
                    Some(p) if !date_only || p.is_date() => Some(p),
                    _ => {
                        let want = if date_only {
                            "a date pattern such as YYYYMMDD"
                        } else {
                            FORMATS
                        };
                        self.error(
                            Code::UnknownFormat,
                            format!("`{f}` is not a format of `{{{name_text}}}`: {want}"),
                            span,
                            "here",
                        );
                        return None;
                    }
                }
            }
        };
        Some(Placeholder {
            name,
            text: name_text.to_string(),
            format,
            absent,
            edge,
            offset,
            cap,
            span,
        })
    }
}

/// A count, or a time in milliseconds: `1ms`, `1s`, `1h` or `1d`.
fn amount_of(text: &str, count: bool) -> Option<i64> {
    if count {
        return text.parse().ok();
    }
    let digits = text.trim_end_matches(char::is_alphabetic);
    let unit = match &text[digits.len()..] {
        "ms" => 1,
        "s" => 1_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        _ => return None,
    };
    digits.parse::<i64>().ok().map(|n| n * unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Reader;

    fn read(text: &str) -> (Option<Template>, Vec<Code>) {
        let source = format!("v = \"{text}\"");
        let root = crate::toml::parse(&source).unwrap();
        let mut r = Reader {
            source: &source,
            prefix: "",
            diags: vec![],
            rows: false,
        };
        let t = r.template(&root.get("v").unwrap().value, "v");
        (t, r.diags.iter().map(|d| d.code).collect())
    }

    #[test]
    fn placeholders_read() {
        let (t, _) = read("/a/{symbol}/{price or 0}/{before RFC 3339?}{{x}}");
        let t = t.unwrap();
        let phs: Vec<&Placeholder> = t.placeholders().collect();
        assert_eq!(phs[0].name, Name::Symbol);
        assert_eq!(phs[1].absent, Absent::Or("0".into()));
        assert_eq!(
            (&phs[2].format, &phs[2].absent),
            (&Some(Format::Rfc3339), &Absent::Omit)
        );
        assert!(matches!(t.pieces.last(), Some(Piece::Lit(l)) if l == "{x}"));
        assert_eq!(
            read("{price or ''}").0.unwrap().only().unwrap().absent,
            Absent::Or(String::new())
        );
    }

    #[test]
    fn a_placeholder_points_at_itself() {
        let source = "v = \"ab{symbl}\"";
        let root = crate::toml::parse(source).unwrap();
        let mut r = Reader {
            source,
            prefix: "",
            diags: vec![],
            rows: false,
        };
        r.template(&root.get("v").unwrap().value, "v");
        assert_eq!(&source[r.diags[0].span.start..r.diags[0].span.end], "{symbl}");
    }

    #[test]
    fn bad_placeholders_are_refused() {
        assert_eq!(read("{symbol").1, [Code::BadPlaceholder]);
        assert_eq!(read("{}").1, [Code::BadPlaceholder]);
        assert_eq!(read("{qty}").1, [Code::UnknownPlaceholder]);
        assert_eq!(read("{symbol YYYY}").1, [Code::UnknownFormat]);
        assert_eq!(read("{from}").1, [Code::MissingFormat]);
        assert_eq!(read("{from HH:mm}").1, [Code::UnknownFormat]);
        assert_eq!(read("{price or }").1, [Code::BadPlaceholder]);
    }

    #[test]
    fn formats_read() {
        assert!(Format::parse("YYYY-MM-DD HH:mm:ss.SSS").is_some());
        assert!(Format::parse("YYYYMMDD").unwrap().is_date());
        assert!(!Format::parse("YYYYMMDDHHmmss").unwrap().is_date());
        assert_eq!(Format::parse("epoch ms"), Some(Format::EpochMillis));
        assert_eq!(Format::parse("ISO 8601"), None);
        assert_eq!(Format::parse("-"), None);
    }
}
