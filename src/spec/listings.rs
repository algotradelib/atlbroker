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
}

impl Reader<'_> {
    pub(super) fn paging(&mut self, node: &Node) -> Vec<Paging> {
        let Some(entries) = self.any_table(node, "paging") else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let path = format!("paging.{}", e.key);
            const KEYS: &[&str] = &["request", "more", "last", "absent", "carry", "full_page", "max_pages"];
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
            };
            let mut absent_span = None;
            for i in items {
                let what = format!("`{path}.{}`", i.key);
                match i.key.as_str() {
                    "request" => p.request = self.page_requests(&i.value, &what),
                    "more" => p.more = self.flag(&i.value, &what),
                    "last" => p.last = self.flag(&i.value, &what),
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
                    "full_page" | "max_pages" => {
                        let n = self.int_of(&i.value, &what);
                        if n.is_some_and(|n| n < 1) {
                            self.error(Code::BadValue, format!("{what} is at least 1"), i.value.span, "here");
                        }
                        if i.key == "full_page" {
                            p.full_page = n;
                        } else {
                            p.max_pages = n;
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
            if p.more.is_some() && p.request.is_empty() && p.carry.is_empty() {
                self.error(
                    Code::NoNextPage,
                    format!("{section} says when another page follows, but sends nothing to ask for it: add `request` or `carry`"),
                    e.key_span,
                    "this rule",
                );
            }
            if p.more.is_none() && p.carry.is_empty() && p.full_page.is_none() {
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
