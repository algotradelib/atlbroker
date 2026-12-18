//! `[paging.NAME]`: how a listing asks for its next page and knows its last.

use super::Reader;
use crate::diag::{Code, Span};
use crate::toml::{Kind, Node};

/// A field or header sent on each page: `first` on the first (none when absent), `next` on the others.
#[derive(Clone, Debug)]
pub struct PageRequest {
    pub field: String,
    pub span: Span,
    pub first: Option<String>,
    pub next: String,
}

/// A reply field or header, and its values.
#[derive(Clone, Debug)]
pub struct Flag {
    pub path: String,
    pub span: Span,
    pub values: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Paging {
    pub name: String,
    pub span: Span,
    pub request: Vec<PageRequest>,
    /// The values that say another page follows.
    pub more: Option<Flag>,
    /// The values that say this page is the last.
    pub last: Option<Flag>,
    /// A missing `more` field ends the listing; otherwise it makes it incomplete.
    pub absent_last: bool,
    /// Request field from reply field: a cursor, sent back on the next page.
    pub carry: Vec<(String, String, Span)>,
    /// A page of this many rows makes the listing incomplete.
    pub full_page: Option<i64>,
    pub max_pages: Option<i64>,
    /// `last = "other"`: any value but `more`'s, or none, ends the listing.
    pub last_other: bool,
    /// A page of fewer rows is the last.
    pub page_size: Option<i64>,
    /// `before = "oldest - 1ms"`: the next page asks for bars before the page's oldest row, less the offset in
    /// milliseconds; with `same day` the listing ends where that crosses into another day.
    pub back: Option<(i64, bool)>,
    /// `always = true`: bars page without `page_through_`.
    pub always: bool,
    /// `ends = "partial"`: where the next page cannot be asked for, the bars so far, with the last cursor.
    pub partial: bool,
    /// `cursor = "text"`: a carried body field that is not a JSON string, null or absent fails a read that goes on.
    pub text_cursor: bool,
}

impl Reader<'_> {
    pub(super) fn paging(&mut self, node: &Node) -> Vec<Paging> {
        let Some(entries) = self.any_table(node, "paging") else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let path = format!("paging.{}", e.key);
            const KEYS: &[&str] = &[
                "request",
                "more",
                "last",
                "absent",
                "carry",
                "full_page",
                "max_pages",
                "page_size",
                "before",
                "always",
                "ends",
                "cursor",
            ];
            let Some(items) = self.table(&e.value, &path, KEYS) else {
                continue;
            };
            let mut p = Paging {
                name: e.key.clone(),
                span: e.key_span,
                request: vec![],
                more: None,
                last: None,
                absent_last: false,
                carry: vec![],
                full_page: None,
                max_pages: None,
                last_other: false,
                page_size: None,
                back: None,
                always: false,
                partial: false,
                text_cursor: false,
            };
            let mut absent_span = None;
            for i in items {
                let what = format!("`{path}.{}`", i.key);
                match i.key.as_str() {
                    "request" => p.request = self.page_requests(&i.value, &what),
                    "more" => p.more = self.flag(&i.value, &what),
                    "last" if matches!(&i.value.kind, Kind::Str(s) if s == "other") => p.last_other = true,
                    "last" => p.last = self.flag(&i.value, &what),
                    "always" => p.always = matches!(i.value.kind, Kind::Bool(true)),
                    "cursor" => match self.str_of(&i.value, &what) {
                        Some("text") => p.text_cursor = true,
                        _ => self.error(Code::BadValue, format!("{what} is \"text\""), i.value.span, "here"),
                    },
                    "ends" => match self.str_of(&i.value, &what) {
                        Some("partial") => p.partial = true,
                        Some(other) => self.error(
                            Code::UnknownValue,
                            format!("{what} is \"partial\", or left out for incomplete, not `{other}`"),
                            i.value.span,
                            "here",
                        ),
                        None => {}
                    },
                    "before" => {
                        let text = self.str_of(&i.value, &what).unwrap_or_default();
                        let (rest, same_day) = match text.strip_suffix(" same day") {
                            Some(rest) => (rest, true),
                            None => (text, false),
                        };
                        let offset = rest.strip_prefix("oldest").map(str::trim).and_then(|o| {
                            if o.is_empty() {
                                return Some(0);
                            }
                            let (sign, amount) = o.split_once(' ')?;
                            let (digits, unit) = amount.split_at(amount.find(|c: char| !c.is_ascii_digit())?);
                            let scale = match unit {
                                "ms" => 1,
                                "s" => 1000,
                                _ => return None,
                            };
                            let n = digits.parse::<i64>().ok()? * scale;
                            match sign {
                                "-" => Some(-n),
                                "+" => Some(n),
                                _ => None,
                            }
                        });
                        match offset {
                            Some(ms) => p.back = Some((ms, same_day)),
                            None => self.error(
                                Code::BadValue,
                                format!("{what} is `oldest`, with an offset such as `- 1ms` or `- 1s`, and `same day`"),
                                i.value.span,
                                "here",
                            ),
                        }
                    }
                    "absent" => {
                        absent_span = Some(i.key_span);
                        if let Some(text) = self.str_of(&i.value, &what) {
                            if text == "last" {
                                p.absent_last = true;
                            } else {
                                self.error(
                                    Code::UnknownValue,
                                    format!("{what} is \"last\", or left out for incomplete, not `{text}`"),
                                    i.value.span,
                                    "here",
                                );
                            }
                        }
                    }
                    "carry" => {
                        let Some(fields) = self.any_table(&i.value, &path) else {
                            continue;
                        };
                        for f in fields {
                            if let Some(from) = self.str_of(&f.value, &format!("`{path}.carry.{}`", f.key)) {
                                p.carry.push((f.key.clone(), from.to_string(), f.key_span));
                            }
                        }
                    }
                    "full_page" | "max_pages" | "page_size" => {
                        let n = self.int_of(&i.value, &what);
                        if n.is_some_and(|n| n < 1) {
                            self.error(Code::BadValue, format!("{what} is at least 1"), i.value.span, "here");
                        }
                        match i.key.as_str() {
                            "full_page" => p.full_page = n,
                            "page_size" => p.page_size = n,
                            _ => p.max_pages = n,
                        }
                    }
                    _ => {}
                }
            }
            let section = self.section(&path);
            if p.more.is_none() {
                for (key, span) in [("`last`", p.last.as_ref().map(|l| l.span)), ("`absent`", absent_span)] {
                    if let Some(span) = span {
                        self.error(
                            Code::MissingKey,
                            format!("{key} says when the `more` field ends the listing, and {section} has no `more`"),
                            span,
                            "here",
                        );
                    }
                }
            }
            if p.request.iter().any(|f| f.next == "+1") && p.page_size.is_none() && p.more.is_none() {
                self.error(
                    Code::MissingKey,
                    format!("{section} counts pages up, so it needs `page_size` or `more`: how a listing knows its last page"),
                    e.key_span,
                    "this rule",
                );
            }
            if p.more.is_some() && p.request.is_empty() && p.carry.is_empty() {
                self.error(
                    Code::NoNextPage,
                    format!("{section} says when another page follows, but sends nothing to ask for it: add `request` or `carry`"),
                    e.key_span,
                    "this rule",
                );
            }
            if p.more.is_none()
                && p.carry.is_empty()
                && p.full_page.is_none()
                && p.back.is_none()
                && p.page_size.is_none()
            {
                self.error(
                    Code::MissingKey,
                    format!("{section} needs `more`, `carry` or `full_page`: how a listing knows its last page"),
                    e.key_span,
                    "this rule",
                );
            }
            if let (Some(more), Some(last)) = (&p.more, &p.last)
                && more.path != last.path
            {
                self.error(
                    Code::BadValue,
                    format!(
                        "`last` reads the field `more` reads, `{}`, not `{}`",
                        more.path, last.path
                    ),
                    last.span,
                    "here",
                );
            }
            if let (Some(more), Some(last)) = (&p.more, &p.last)
                && more.path == last.path
                && let Some(both) = more.values.iter().find(|v| last.values.contains(v))
            {
                self.error(
                    Code::OverlappingOutcomes,
                    format!("`{both}` says both that another page follows and that this one is the last"),
                    last.span,
                    "here",
                );
            }
            out.push(p);
        }
        out
    }

    fn page_requests(&mut self, node: &Node, what: &str) -> Vec<PageRequest> {
        let Some(entries) = self.any_table(node, what) else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let inner = format!("{what}.{}", e.key);
            let Some(items) = self.table(&e.value, &inner, &["first", "next"]) else {
                continue;
            };
            let mut first = None;
            let mut next = None;
            for i in items {
                let text = self.str_of(&i.value, &format!("`{inner}.{}`", i.key)).map(String::from);
                if i.key == "first" {
                    first = text;
                } else {
                    next = text;
                }
            }
            if next.as_deref() == Some("+1") && first.as_deref().is_none_or(|f| f.parse::<i64>().is_err()) {
                self.error(
                    Code::BadValue,
                    format!("{inner} counts pages from `first`, a number"),
                    e.key_span,
                    "here",
                );
            }
            match next {
                Some(next) => out.push(PageRequest {
                    field: e.key.clone(),
                    span: e.key_span,
                    first,
                    next,
                }),
                None => self.error(
                    Code::MissingKey,
                    format!("{inner} needs `next`, the value that asks for the next page"),
                    e.key_span,
                    "here",
                ),
            }
        }
        out
    }

    /// `{ field = "value" }` or `{ field = ["value", ...] }`, one field.
    fn flag(&mut self, node: &Node, what: &str) -> Option<Flag> {
        let Kind::Table(entries) = &node.kind else {
            self.error(
                Code::WrongType,
                format!(
                    "{what} is a table of one field and its values, not {}",
                    node.type_name()
                ),
                node.span,
                "here",
            );
            return None;
        };
        let [e] = &entries[..] else {
            self.error(Code::BadValue, format!("{what} names one field"), node.span, "here");
            return None;
        };
        let items: Vec<&Node> = match &e.value.kind {
            Kind::Array(items) => items.iter().collect(),
            _ => vec![&e.value],
        };
        let mut values = vec![];
        for i in items {
            if let Some(v) = self.str_of(i, what) {
                if v == "*" {
                    self.error(
                        Code::Wildcard,
                        "a wildcard also stands for a reply that lacks the field: list the values the document gives",
                        i.span,
                        "a wildcard",
                    );
                }
                values.push(v.to_string());
            }
        }
        Some(Flag {
            path: e.key.clone(),
            span: e.key_span,
            values,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::diag::Code;
    use crate::spec::tests::{codes, read_text, sample_with};

    #[test]
    fn a_paging_rule_reads() {
        let spec = read_text(crate::spec::tests::SAMPLE).unwrap();
        let p = &spec.paging[0];
        assert_eq!(p.more.as_ref().unwrap().values, ["Y"]);
        assert!(p.absent_last);
        assert_eq!(p.carry[0].0, "headers.next-key");
    }

    #[test]
    fn a_flag_needs_a_way_to_the_next_page() {
        let text = sample_with("carry = { \"headers.next-key\" = \"headers.next-key\" }\n", "");
        let text = text.replace("request = { \"headers.cont-yn\" = { next = \"Y\" } }\n", "");
        assert_eq!(codes(&text), [Code::NoNextPage]);
    }

    #[test]
    fn a_value_is_either_more_or_last() {
        let text = sample_with(
            "last = { \"headers.cont-yn\" = [\"N\"] }",
            "last = { \"headers.cont-yn\" = [\"N\", \"Y\"] }",
        );
        assert_eq!(codes(&text), [Code::OverlappingOutcomes]);
    }

    #[test]
    fn more_and_last_read_one_field() {
        let text = sample_with(
            "last = { \"data.more\" = [\"N\"] }",
            "last = { \"data.terminal\" = [\"N\"] }",
        );
        assert_eq!(codes(&text), [Code::BadValue]);
    }

    #[test]
    fn absent_needs_a_flag() {
        let text = sample_with("more = { \"headers.cont-yn\" = [\"Y\"] }\n", "");
        assert!(codes(&text).contains(&Code::MissingKey));
    }
}
