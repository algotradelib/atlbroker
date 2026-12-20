//! Outcomes: `[response]`, the replies that are a success, and the refusals an order call lists.

use super::Reader;
use super::hosts::ENVIRONMENTS;
use crate::diag::{Code, Span};
use crate::toml::{Entry, Kind, Node};

/// A value a condition admits: an HTTP status range, or a field's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Status(u16, u16),
    Text(String),
    /// A TOML integer or boolean: a JSON number or boolean of that text.
    Json(String),
    /// `{ is = "text" }`: a non-empty JSON string; `absent`, `object` or `null` the same.
    Is(String),
}

/// `key = value`: `status`, `code` or `message` (the fields `[response]` names), or a field's path.
#[derive(Clone, Debug)]
pub struct Cond {
    pub key: String,
    pub span: Span,
    /// The values, each for every environment or for one.
    pub lits: Vec<(Option<&'static str>, Lit)>,
}

/// The kinds `is` names: a non-empty JSON string, a missing field, an object, a JSON integer of 0 or more, a UUID, a
/// JSON null.
const KINDS: &[&str] = &["text", "absent", "object", "natural", "uuid", "null"];

/// A reply matches when every condition holds.
#[derive(Clone, Debug)]
pub struct Pred {
    pub conds: Vec<Cond>,
    pub span: Span,
    /// `rate_limited`'s `wait`: the seconds to hold when no header states them.
    pub wait: Option<i64>,
    /// `rate_limited`'s `pace = true`: an order's reply holds its host's budget for the wait too.
    pub pace: bool,
    /// `rate_limited`'s `stated = "message"`: the wait the message states, where it is the longer.
    pub stated: bool,
}

/// An acknowledgement field and its empty forms: absent and `""` always, and with `zero` an all-zero number or text.
#[derive(Clone, Debug)]
pub struct Ack {
    pub path: String,
    pub span: Span,
    pub zero: bool,
    /// `0`, not only `"0"`: a number zero is empty too.
    pub number_zero: bool,
}

/// A reply that proves the broker declined the order.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub name: String,
    pub span: Span,
    pub pred: Pred,
    pub acknowledgement: Vec<Ack>,
    /// `as = "authentication"` or `"rate limit"`; an invalid argument otherwise.
    pub category: Option<String>,
    /// `opposing = true`: an order of the other side waits.
    pub opposing: bool,
}

/// How every reply reads.
#[derive(Clone, Debug, Default)]
pub struct Envelope {
    pub ok: Option<Pred>,
    pub code: Option<(String, Span)>,
    /// `code = [first, ...]`: fields read where the first gives no code.
    pub codes: Vec<String>,
    pub message: Option<(String, Span)>,
    pub unauthorized: Vec<Pred>,
    pub rate_limited: Vec<Pred>,
    /// The header that states a wait in seconds, or the epoch second it ends: `(path, at)`.
    pub retry: Option<(String, bool)>,
    /// `unless 0` after the header: a wait of zero or less is none.
    pub retry_unless_zero: bool,
    /// `object = true`: a reply that is not a JSON object is unreadable.
    pub object: bool,
}

impl Reader<'_> {
    pub(super) fn envelope(&mut self, entry: Option<&Entry>, anchor: Span) -> Envelope {
        let mut out = Envelope::default();
        let Some(entry) = entry else {
            self.error(Code::MissingKey, "a spec needs [response]", anchor, "in this spec");
            return out;
        };
        const KEYS: &[&str] = &[
            "ok",
            "code",
            "message",
            "unauthorized",
            "rate_limited",
            "retry_after",
            "retry_at",
            "object",
        ];
        let Some(entries) = self.table(&entry.value, "response", KEYS) else {
            return out;
        };
        if !entries.iter().any(|e| e.key == "ok") {
            self.error(Code::MissingKey, "[response] needs `ok`", entry.key_span, "this table");
        }
        for e in entries {
            let what = format!("`response.{}`", e.key);
            match e.key.as_str() {
                "ok" => out.ok = self.pred(&e.value, &what),
                "code" => {
                    let mut paths = self.words_of(&e.value, &what).into_iter();
                    out.code = paths.next();
                    out.codes = paths.map(|(p, _)| p).collect();
                }
                "message" => out.message = self.str_of(&e.value, &what).map(|p| (p.to_string(), e.value.span)),
                "unauthorized" => out.unauthorized = self.preds(&e.value, &what),
                "rate_limited" => out.rate_limited = self.preds(&e.value, &what),
                "retry_after" | "retry_at" => {
                    if let Some(p) = self.str_of(&e.value, &what) {
                        let path = p.strip_suffix(" unless 0");
                        out.retry_unless_zero = path.is_some();
                        out.retry = Some((path.unwrap_or(p).to_string(), e.key == "retry_at"));
                    }
                }
                "object" => out.object = self.bool_of(&e.value, &what).unwrap_or(false),
                _ => {}
            }
        }
        out
    }

    pub(super) fn preds(&mut self, node: &Node, what: &str) -> Vec<Pred> {
        match &node.kind {
            Kind::Array(items) => items.iter().filter_map(|i| self.pred(i, what)).collect(),
            _ => self.pred(node, what).into_iter().collect(),
        }
    }

    /// A table of conditions.
    pub(super) fn pred(&mut self, node: &Node, what: &str) -> Option<Pred> {
        let Kind::Table(entries) = &node.kind else {
            self.error(
                Code::WrongType,
                format!("{what} is a table of conditions, not {}", node.type_name()),
                node.span,
                "here",
            );
            return None;
        };
        let mut conds = vec![];
        let mut wait = None;
        let mut pace = false;
        let mut stated = false;
        for e in entries {
            if e.key == "wait" && what.contains("rate_limited") {
                match e.value.kind {
                    Kind::Int(n) if n > 0 => wait = Some(n),
                    _ => self.error(Code::BadValue, "a wait is a number of seconds", e.value.span, "here"),
                }
            } else if e.key == "stated" && what.contains("rate_limited") {
                match self.str_of(&e.value, what) {
                    Some("message") => stated = true,
                    _ => self.error(Code::BadValue, "`stated` is \"message\"", e.value.span, "here"),
                }
            } else if e.key == "pace" && what.contains("rate_limited") {
                match e.value.kind {
                    Kind::Bool(b) => pace = b,
                    _ => self.error(Code::WrongType, "`pace` is true or false", e.value.span, "here"),
                }
            } else if let Some(c) = self.cond(e, what) {
                conds.push(c);
            }
        }
        Some(Pred {
            conds,
            span: node.span,
            wait,
            pace,
            stated,
        })
    }

    pub(super) fn cond(&mut self, e: &Entry, what: &str) -> Option<Cond> {
        if e.key == "body" && !(what.starts_with("`cancel") && what.ends_with(".ok`")) {
            self.error(
                Code::BadValue,
                "`body` is a condition of cancel's `ok` only, a success that needs no reply",
                e.key_span,
                "here",
            );
            return None;
        }
        let status = e.key == "status" && !self.rows;
        let mut lits = vec![];
        match &e.value.kind {
            Kind::Table(forms) if forms.iter().any(|f| f.key == "is") => {
                for f in forms {
                    let kinds: Vec<&Node> = match &f.value.kind {
                        Kind::Array(items) => items.iter().collect(),
                        _ => vec![&f.value],
                    };
                    for k in kinds {
                        match &k.kind {
                            Kind::Str(s) if f.key == "is" && KINDS.contains(&s.as_str()) => {
                                lits.push((None, Lit::Is(s.clone())))
                            }
                            _ => self.error(
                                Code::BadValue,
                                "`is` is text, absent, object, natural, uuid or null, a list of them, and alone in its table",
                                k.span,
                                "here",
                            ),
                        }
                    }
                }
            }
            Kind::Table(by_env) => {
                for env in by_env {
                    let Some(name) = ENVIRONMENTS.iter().find(|n| **n == env.key) else {
                        self.error(
                            Code::UnknownKey,
                            format!("a condition differs by environment, real or demo, not `{}`", env.key),
                            env.key_span,
                            "here",
                        );
                        continue;
                    };
                    self.lits(&env.value, status, Some(name), what, &mut lits);
                }
            }
            _ => self.lits(&e.value, status, None, what, &mut lits),
        }
        Some(Cond {
            key: e.key.clone(),
            span: e.key_span,
            lits,
        })
    }

    fn lits(
        &mut self,
        node: &Node,
        status: bool,
        env: Option<&'static str>,
        what: &str,
        out: &mut Vec<(Option<&'static str>, Lit)>,
    ) {
        if let Kind::Array(items) = &node.kind {
            for i in items {
                if let Some(l) = self.lit(i, status, what) {
                    out.push((env, l));
                }
            }
        } else if let Some(l) = self.lit(node, status, what) {
            out.push((env, l));
        }
    }

    fn lit(&mut self, node: &Node, status: bool, what: &str) -> Option<Lit> {
        let text = match &node.kind {
            Kind::Str(s) => s.clone(),
            Kind::Int(i) => i.to_string(),
            Kind::Bool(b) => b.to_string(),
            // A field's kind beside its texts, as `[0, { is = "absent" }]`.
            Kind::Table(forms) if !status => match forms.as_slice() {
                [f] if f.key == "is" && matches!(&f.value.kind, Kind::Str(k) if KINDS.contains(&k.as_str())) => {
                    let Kind::Str(kind) = &f.value.kind else { unreachable!() };
                    return Some(Lit::Is(kind.clone()));
                }
                _ => {
                    self.error(
                        Code::BadValue,
                        "a kind in a list is `{ is = \"absent\" }`, text, object, natural, uuid or null",
                        node.span,
                        "here",
                    );
                    return None;
                }
            },
            _ => {
                self.error(
                    Code::WrongType,
                    format!(
                        "a value in {what} is a string, an integer or a boolean, not {}",
                        node.type_name()
                    ),
                    node.span,
                    "here",
                );
                return None;
            }
        };
        if text == "*" {
            self.error(
                Code::Wildcard,
                "a wildcard also stands for a reply that lacks the field: list the values the document gives",
                node.span,
                "a wildcard",
            );
            return None;
        }
        if text.contains(['{', '}']) {
            self.error(
                Code::BadValue,
                "a condition holds the reply's text as written, not a template: list the codes or the texts the document gives",
                node.span,
                "a brace",
            );
            return None;
        }
        if !status {
            return Some(match node.kind {
                Kind::Str(_) => Lit::Text(text),
                _ => Lit::Json(text),
            });
        }
        let class = text
            .strip_suffix("xx")
            .and_then(|d| d.parse::<u16>().ok())
            .filter(|d| (1..=5).contains(d));
        match (&node.kind, class, text.parse::<u16>()) {
            (Kind::Str(_), Some(d), _) => Some(Lit::Status(d * 100, d * 100 + 99)),
            (Kind::Int(_), _, Ok(n)) if (100..=599).contains(&n) => Some(Lit::Status(n, n)),
            _ => {
                self.error(
                    Code::BadValue,
                    format!("a status is a number from 100 to 599, or a class such as \"4xx\", not `{text}`"),
                    node.span,
                    "here",
                );
                None
            }
        }
    }

    /// `[place.refused.NAME]`: each a condition table, with the acknowledgement fields that must be empty.
    pub(super) fn refusals(&mut self, node: &Node, path: &str) -> Vec<Refusal> {
        let Some(entries) = self.any_table(node, path) else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let what = format!("`{path}.{}`", e.key);
            let Kind::Table(items) = &e.value.kind else {
                self.error(
                    Code::WrongType,
                    format!("{what} is a table of conditions, not {}", e.value.type_name()),
                    e.value.span,
                    "here",
                );
                continue;
            };
            let mut conds = vec![];
            let mut acknowledgement = vec![];
            let mut category = None;
            let mut opposing = false;
            for i in items {
                if i.key == "wait" {
                    self.error(
                        Code::BadValue,
                        "a refusal takes no `wait`: a rate limit's wait is [response] rate_limited's",
                        i.key_span,
                        "here",
                    );
                } else if i.key == "acknowledgement" {
                    acknowledgement = self.acks(&i.value, &format!("{what}.acknowledgement"));
                } else if i.key == "as" {
                    match self.str_of(&i.value, &format!("{what}.as")) {
                        Some(c) if c == "authentication" || c == "rate limit" => category = Some(c.to_string()),
                        Some(c) => self.error(
                            Code::UnknownValue,
                            format!("a refusal is `as` authentication or rate limit, not `{c}`"),
                            i.value.span,
                            "here",
                        ),
                        None => {}
                    }
                } else if i.key == "opposing" {
                    match i.value.kind {
                        Kind::Bool(b) => opposing = b,
                        _ => self.error(
                            Code::WrongType,
                            format!("{what}.opposing is true or false"),
                            i.value.span,
                            "here",
                        ),
                    }
                } else if let Some(c) = self.cond(i, &what) {
                    conds.push(c);
                }
            }
            out.push(Refusal {
                name: e.key.clone(),
                span: e.key_span,
                pred: Pred {
                    conds,
                    span: e.value.span,
                    wait: None,
                    pace: false,
                    stated: false,
                },
                acknowledgement,
                category,
                opposing,
            });
        }
        out
    }

    fn acks(&mut self, node: &Node, what: &str) -> Vec<Ack> {
        let Kind::Table(entries) = &node.kind else {
            self.error(
                Code::WrongType,
                format!("{what} is a table of fields and their empty forms"),
                node.span,
                "here",
            );
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let forms: Vec<&Node> = match &e.value.kind {
                Kind::Array(items) => items.iter().collect(),
                _ => vec![&e.value],
            };
            let mut zero = false;
            let mut number_zero = false;
            for f in forms {
                match &f.kind {
                    Kind::Str(s) if s.is_empty() => {}
                    Kind::Str(s) if s == "0" => zero = true,
                    Kind::Int(0) => (zero, number_zero) = (true, true),
                    _ => self.error(
                        Code::UnknownValue,
                        "an acknowledgement's empty form is \"\" (absent or empty), \"0\" (a text of zeros) or 0 (also a number zero)",
                        f.span,
                        "here",
                    ),
                }
            }
            out.push(Ack {
                path: e.key.clone(),
                span: e.key_span,
                zero,
                number_zero,
            });
        }
        out
    }
}

/// A condition's values in an environment.
fn lits_in<'a>(c: &'a Cond, env: &'a str) -> impl Iterator<Item = &'a Lit> {
    c.lits
        .iter()
        .filter(move |(e, _)| e.is_none_or(|e| e == env))
        .map(|(_, l)| l)
}

/// The statuses a predicate admits in an environment: those it states, or `default`.
fn statuses(p: &Pred, env: &str, default: (u16, u16)) -> Vec<(u16, u16)> {
    let stated: Vec<(u16, u16)> = p
        .conds
        .iter()
        .filter(|c| c.key == "status")
        .flat_map(|c| lits_in(c, env))
        .filter_map(|l| match l {
            Lit::Status(a, b) => Some((*a, *b)),
            _ => None,
        })
        .collect();
    if stated.is_empty() { vec![default] } else { stated }
}

/// Whether a text is a UUID in its 36-character form.
fn uuid(text: &str) -> bool {
    text.len() == 36
        && text.chars().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// Whether one reply in `env` could match both: no condition on the same field keeps them apart.
/// A success is a 2xx reply whatever `ok` says, and a condition with no value in `env` keeps nothing apart.
pub fn may_overlap(ok: &Pred, refusal: &Pred, env: &str, field_of: &dyn Fn(&str) -> String) -> bool {
    let a: Vec<(u16, u16)> = statuses(ok, env, (200, 299))
        .into_iter()
        .map(|(lo, hi)| (lo.max(200), hi.min(299)))
        .filter(|(lo, hi)| lo <= hi)
        .collect();
    let b = statuses(refusal, env, (100, 599));
    if !a.iter().any(|(lo, hi)| b.iter().any(|(l2, h2)| lo <= h2 && l2 <= hi)) {
        return false;
    }
    // A refusal's condition with no value in `env` never holds there.
    if refusal
        .conds
        .iter()
        .any(|c| c.key != "status" && lits_in(c, env).next().is_none())
    {
        return false;
    }
    for x in ok.conds.iter().filter(|c| c.key != "status") {
        for y in refusal.conds.iter().filter(|c| c.key != "status") {
            if field_of(&x.key) != field_of(&y.key) {
                continue;
            }
            let (mut xs, mut ys) = (lits_in(x, env).peekable(), lits_in(y, env).peekable());
            if xs.peek().is_none() || ys.peek().is_none() {
                continue;
            }
            let ys: Vec<&Lit> = ys.collect();
            // A field's kind keeps nothing apart from a value.
            if ys.iter().any(|l| matches!(l, Lit::Is(_))) {
                continue;
            }
            // A value is never absent or an object, and holds `natural` or `uuid` where it has their form.
            let kind_holds = |x: &Lit, y: &Lit| match (x, y) {
                (Lit::Is(k), Lit::Json(n)) if k == "natural" => n.parse::<i64>().is_ok_and(|n| n >= 0),
                (Lit::Is(k), Lit::Text(t)) if k == "uuid" => uuid(t),
                (Lit::Is(k), _) => k == "text",
                _ => false,
            };
            if !xs.any(|l| ys.contains(&l) || ys.iter().any(|y| kind_holds(l, y))) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::diag::Code;
    use crate::spec::tests::{codes, read_text, sample_with};

    #[test]
    fn a_refusal_that_a_success_can_match_is_refused() {
        let text = sample_with("status = 400, code = [\"E1001\"]", "code = [\"E1001\"]");
        assert_eq!(codes(&text), [Code::OverlappingOutcomes]);
        let text = sample_with("status = 400, code = [\"E1001\"]", "status = \"2xx\"");
        assert_eq!(codes(&text), [Code::OverlappingOutcomes]);
        let text = sample_with("status = 400, code = [\"E1001\"]", "status = 200, result = \"1\"");
        assert!(codes(&text).is_empty());
        let kind = sample_with("status = 400, code = [\"E1001\"]", "status = 200, result = 7").replace(
            "[place]\n",
            "[place]\nok = { result = { is = [\"natural\", \"uuid\"] } }\n",
        );
        assert_eq!(codes(&kind), [Code::OverlappingOutcomes]);
        assert!(codes(&kind.replace("result = 7", "result = -7")).is_empty());
        let uuid = kind.replace("result = 7", "result = \"0b9a4f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c\"");
        assert_eq!(codes(&uuid), [Code::OverlappingOutcomes]);
    }

    #[test]
    fn outcomes_are_apart_in_each_environment() {
        let text = sample_with(
            "method = \"DELETE\"",
            "method = \"DELETE\"\nok = { result = { real = \"0\", demo = \"9\" } }",
        );
        let apart = text.replace("result = \"9\", code", "result = { real = \"9\", demo = \"0\" }, code");
        assert!(codes(&apart).is_empty());
        let both = text.replace("result = \"9\", code", "result = { real = \"9\", demo = \"9\" }, code");
        let d = read_text(&both).unwrap_err();
        assert_eq!(
            d[0].message,
            "refusal `too_late` of [cancel] can match a reply that `ok` reads as a success on demo: state a status or a field value that keeps them apart"
        );
    }

    #[test]
    fn a_refusal_for_one_environment_and_a_field_kind() {
        let demo = sample_with(
            "status = 400, code = [\"E1001\"]",
            "status = 200, result = { demo = \"9\" }",
        );
        assert!(codes(&demo).is_empty());
        let kind = sample_with(
            "status = 400, code = [\"E1001\"]",
            "status = 200, result = { is = \"text\" }",
        );
        assert_eq!(codes(&kind), [Code::OverlappingOutcomes]);
    }

    #[test]
    fn a_success_is_2xx_whatever_ok_lists() {
        let text = sample_with("status = 400, code = [\"E1001\"]", "status = 400, result = \"0\"")
            .replace("[place]\n", "[place]\nok = { status = [200, 400], result = \"0\" }\n");
        assert!(codes(&text).is_empty());
    }

    #[test]
    fn a_wildcard_is_refused() {
        let text = sample_with("status = 400, code = [\"E1001\"]", "status = 400, code = \"*\"");
        assert_eq!(codes(&text), [Code::Wildcard]);
        let text = sample_with("code = [\"E1001\"]", "message = \"{any text}\"");
        assert_eq!(codes(&text), [Code::BadValue]);
    }

    #[test]
    fn a_status_is_a_number_or_a_class() {
        let text = sample_with("status = 400, code = [\"E1001\"]", "status = \"bad\"");
        assert_eq!(codes(&text), [Code::BadValue]);
    }

    #[test]
    fn acknowledgements_have_typed_empty_forms() {
        let text = sample_with(
            "acknowledgement = { \"data.qty\" = 0 }",
            "acknowledgement = { \"data.qty\" = \"none\" }",
        );
        assert_eq!(codes(&text), [Code::UnknownValue]);
    }
}
