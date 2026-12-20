//! `[calendar]`: a read call for the market's trading days, or `open = "always"` with none.

use super::calls::{Call, When};
use super::outcomes::{Lit, Pred};
use super::{Op, Reader};
use crate::diag::{Code, Span};
use crate::toml::{Entry, Kind, Node};

#[derive(Clone, Debug)]
pub struct Calendar {
    /// None with `open = "always"`.
    pub call: Option<Call>,
    pub span: Span,
    pub covers: Option<i64>,
    pub earlier: i64,
    /// `unlisted = "closed"`: a covered date no row lists is closed.
    pub unlisted: bool,
    pub open: Option<Pred>,
    pub closed: Option<Pred>,
    /// Named day objects, `true` where `open` and `closed` read the day.
    pub days: Vec<(String, bool)>,
    pub reuse: bool,
    /// `demo = "unsupported"`: a demo login reads it with a real one.
    pub demo: Option<Span>,
}

impl Calendar {
    pub fn always(&self) -> bool {
        self.call.is_none()
    }

    /// The regular session's hours are read, or every day is open all day.
    pub fn sessions(&self) -> bool {
        self.call
            .as_ref()
            .is_none_or(|c| c.response.iter().any(|m| m.word == "opens_at"))
    }
}

const OWN: &[&str] = &[
    "covers", "earlier", "unlisted", "open", "closed", "days", "reuse", "demo",
];

impl Reader<'_> {
    pub(super) fn calendar(&mut self, entry: &Entry) -> Option<Calendar> {
        let entries = self.any_table(&entry.value, "calendar")?;
        let section = self.section("calendar");
        let (cases, entries): (Vec<&Entry>, Vec<&Entry>) = entries
            .iter()
            .partition(|e| matches!(e.value.kind, Kind::Table(_)) && When::of(&e.key, Some(Op::Calendar)).is_some());
        for e in cases {
            self.error(
                Code::UnknownKey,
                format!(
                    "{section} has no case `{}`: a demo server that does not serve it is `demo = \"unsupported\"`",
                    e.key
                ),
                e.key_span,
                "a case",
            );
        }
        let (own, rest): (Vec<&Entry>, Vec<&Entry>) = entries.into_iter().partition(|e| OWN.contains(&e.key.as_str()));
        let always = own
            .iter()
            .any(|e| e.key == "open" && matches!(&e.value.kind, Kind::Str(s) if s == "always"));
        let mut out = Calendar {
            call: None,
            span: entry.key_span,
            covers: None,
            earlier: 0,
            unlisted: false,
            open: None,
            closed: None,
            days: vec![],
            reuse: false,
            demo: None,
        };
        if always {
            for e in own
                .iter()
                .filter(|e| !["open", "covers", "earlier"].contains(&e.key.as_str()))
                .chain(&rest)
            {
                self.error(
                    Code::UnknownKey,
                    format!("{section} is open always, so it has no `{}`: it sends nothing", e.key),
                    e.key_span,
                    "beside `open = \"always\"`",
                );
            }
        } else {
            let call = Entry {
                key: entry.key.clone(),
                key_span: entry.key_span,
                value: Node {
                    span: entry.value.span,
                    kind: Kind::Table(rest.iter().map(|e| (*e).clone()).collect()),
                },
            };
            out.call = Some(self.call(&call, Some(Op::Calendar)));
        }
        let at = |key: &str| own.iter().find(|e| e.key == key).map(|e| e.key_span);
        for e in &own {
            let what = format!("`calendar.{}`", e.key);
            match e.key.as_str() {
                "covers" | "earlier" => match e.value.kind {
                    Kind::Int(n) if n >= 1 && e.key == "covers" => out.covers = Some(n),
                    Kind::Int(n) if n >= 0 && e.key == "earlier" => out.earlier = n,
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is a number of days"),
                        e.value.span,
                        "here",
                    ),
                },
                "unlisted" => match self.str_of(&e.value, &what) {
                    Some("closed") => out.unlisted = true,
                    Some(other) => self.error(
                        Code::UnknownValue,
                        format!("{what} is \"closed\", not `{other}`"),
                        e.value.span,
                        "here",
                    ),
                    None => {}
                },
                "open" if always => {}
                "open" | "closed" => {
                    self.rows = true;
                    let pred = self.pred(&e.value, &what);
                    self.rows = false;
                    if e.key == "open" {
                        out.open = pred;
                    } else {
                        out.closed = pred;
                    }
                }
                "days" => {
                    for d in self.any_table(&e.value, &what).unwrap_or_default() {
                        match self.str_of(&d.value, &format!("{what}.{}", d.key)) {
                            Some(s @ ("open" | "read")) => out.days.push((d.key.clone(), s == "read")),
                            Some(other) => self.error(
                                Code::UnknownValue,
                                format!("a named day is \"open\" or \"read\", not `{other}`"),
                                d.value.span,
                                "here",
                            ),
                            None => {}
                        }
                    }
                }
                "reuse" => out.reuse = self.bool_of(&e.value, &what).unwrap_or(false),
                _ => match self.str_of(&e.value, &what) {
                    Some("unsupported") => out.demo = Some(e.key_span),
                    Some(other) => self.error(
                        Code::UnknownValue,
                        format!("{what} is \"unsupported\", where the demo server does not serve it, not `{other}`"),
                        e.value.span,
                        "here",
                    ),
                    None => {}
                },
            }
        }
        if out.covers.is_none() && (always || out.unlisted) {
            let form = if always { "`open = \"always\"`" } else { "`unlisted`" };
            self.error(
                Code::MissingKey,
                format!("{section} with {form} needs `covers`, the days it answers for"),
                entry.key_span,
                "this call",
            );
        }
        if always {
            return Some(out);
        }
        let paging = rest.iter().find(|e| e.key == "paging").map(|e| e.key_span);
        if let Some(span) = paging.filter(|_| out.unlisted || !out.days.is_empty()) {
            self.error(
                Code::UnknownKey,
                format!("{section} reads one reply with `unlisted` or `days`, so it has no `paging`"),
                span,
                "here",
            );
        }
        if out.unlisted {
            for key in ["open", "closed"] {
                if let Some(span) = at(key) {
                    self.error(
                        Code::UnknownKey,
                        format!("{section} opens every listed row with `unlisted`, so it has no `{key}`"),
                        span,
                        "beside `unlisted`",
                    );
                }
            }
        } else if out.open.is_none() || out.closed.is_none() {
            self.error(
                Code::MissingKey,
                format!("{section} needs `open` and `closed`, the rows of each, or `unlisted`"),
                entry.key_span,
                "this call",
            );
        }
        if let (Some(open), Some(closed)) = (&out.open, &out.closed)
            && may_overlap(open, closed)
        {
            self.error(
                Code::OverlappingOutcomes,
                format!(
                    "a row can hold both `open` and `closed` of {section}: state a field value that keeps them apart"
                ),
                at("closed").unwrap_or(entry.key_span),
                "here",
            );
        }
        if let Some(call) = &out.call {
            let read = |w: &str| call.response.iter().any(|m| m.word == w);
            for (a, b, needs) in [
                ("opens_at", "closes_at", None),
                ("extended_opens_at", "extended_closes_at", Some("opens_at")),
            ] {
                let missing = if read(a) != read(b) {
                    Some(if read(a) { b } else { a })
                } else {
                    needs.filter(|n| read(a) && !read(n))
                };
                if let Some(word) = missing {
                    self.error(
                        Code::MissingWord,
                        format!("{section} reads `{a}` and `{b}` together, the extended pair with the regular one: it reads no `{word}`"),
                        entry.key_span,
                        "this call",
                    );
                }
            }
        }
        Some(out)
    }
}

/// Whether one row could hold both: no field's values keep them apart, `object` and `null` being apart.
fn may_overlap(a: &Pred, b: &Pred) -> bool {
    let apart = |x: &Lit, y: &Lit| match (x, y) {
        (Lit::Is(k), Lit::Is(j)) => (k == "object" && j == "null") || (k == "null" && j == "object"),
        (Lit::Is(_), _) | (_, Lit::Is(_)) => false,
        _ => x != y,
    };
    !a.conds.iter().any(|x| {
        b.conds.iter().any(|y| {
            x.key == y.key && !x.lits.is_empty() && x.lits.iter().all(|(_, l)| y.lits.iter().all(|(_, m)| apart(l, m)))
        })
    })
}
