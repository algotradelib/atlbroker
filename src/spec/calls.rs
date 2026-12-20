//! The operations' sections and `[token]`: where a call goes and what it sends.

use super::hosts::{ENVIRONMENTS, INTERVALS};
use super::outcomes::{Lit, Pred, Refusal};
use super::tables::Mapped;
use super::template::Template;
use super::{Op, Reader};
use crate::diag::{Code, Span};
use crate::toml::{Entry, Kind, Node};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

/// Where the request's fields go: the query string, a JSON body or a form body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    Query,
    Json,
    Form,
}

pub const SIDES: &[&str] = &["buy", "sell"];
/// The order types a value may differ by.
pub const TYPES: &[&str] = &["limit", "market"];

/// One case of a value that differs by environment, by side, or by both (environment first).
#[derive(Clone, Debug)]
pub struct Case<T> {
    pub env: Option<&'static str>,
    pub side: Option<&'static str>,
    pub order_type: Option<&'static str>,
    pub span: Span,
    pub value: T,
}

#[derive(Clone, Debug)]
pub struct Varied<T> {
    pub cases: Vec<Case<T>>,
}

impl<T> Varied<T> {
    /// The value sent for an environment, a side and an order type, or none when the spec gives none; no order type
    /// takes any.
    pub fn pick(&self, env: &str, side: Option<&str>, order_type: Option<&str>) -> Option<&T> {
        self.cases
            .iter()
            .find(|c| {
                c.env.is_none_or(|e| e == env)
                    && c.side.is_none_or(|s| side == Some(s))
                    && c.order_type.is_none_or(|t| order_type.is_none_or(|o| o == t))
            })
            .map(|c| &c.value)
    }

    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.cases.iter().map(|c| &c.value)
    }
}

#[derive(Clone, Debug)]
pub enum PathPiece {
    Lit(String),
    /// A request field sent in the path.
    Field(String, Span),
}

/// A header or a request field.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub span: Span,
    pub value: Varied<Template>,
}

#[derive(Clone, Debug)]
pub struct Call {
    /// None for `[token]`.
    pub op: Option<Op>,
    pub section: String,
    pub span: Span,
    pub host: Option<(String, Span)>,
    pub method: Method,
    pub method_span: Span,
    pub path: Varied<Vec<PathPiece>>,
    pub headers: Vec<Field>,
    pub request: Vec<Field>,
    pub body: Body,
    pub response: Vec<Mapped>,
    pub paging: Option<(String, Span)>,
    pub ok: Option<Pred>,
    pub refused: Vec<Refusal>,
    pub incomplete: Option<String>,
    /// Holdings: `sellable = "whole holding"`.
    pub whole_holding: bool,
    /// What a row pick with no row reads as: `fail`, `not_listed` or `zero`.
    pub no_match: Option<String>,
    /// Where this call replaces the one it is a case of.
    pub when: When,
    /// Calls that replace this one, the most words first.
    pub cases: Vec<Call>,
    /// Bars: `stamp = "close"`, `in_progress = "dropped"`, `adjusted = false`, `order = "newest first"`.
    pub close_stamp: bool,
    pub drop_in_progress: bool,
    /// Bars: `later = "dropped"`, a row stamped after the asked `before`, or the call's time, is left out;
    /// `later = "fails"`, a row at or after the time a page's request sends fails the read; `"fails after"`, one after it.
    pub drop_later: bool,
    pub later_fails: bool,
    pub later_after: bool,
    /// Bars: `cursor = "oldest"`, the oldest bar's time is the series' cursor where the last page offered more.
    pub cursor_oldest: bool,
    pub never_adjusted: bool,
    pub newest_first: bool,
    /// Rows left out.
    pub skip: Option<Pred>,
    /// Listings: only rows that hold are read; the others are skipped.
    pub keep: Option<Pred>,
    /// Number words compared beside `skip` and `keep`.
    pub skip_compare: Vec<(String, char, String)>,
    pub keep_compare: Vec<(String, char, String)>,
    /// Listings: the word no two rows may share, or `reference`.
    pub unique: Option<String>,
    /// Listings: every row holds one of these, and no kept row one of `fail`, or the read fails.
    pub require: Vec<Pred>,
    pub fail: Vec<Pred>,
    /// Listings: `rows = "optional"`, a reply without rows is an empty page.
    pub rows_optional: bool,
    /// `rows = "optional or null"`: rows that are null are an empty page too.
    pub rows_null: bool,
    /// Instrument: what the reply's fields must hold, as a read before placing's `require`.
    pub fields: Vec<Require>,
    /// Order history: the most dates one request covers.
    pub max_days: Option<i64>,
    /// Bars: the most one request asks for without `page_through_`.
    pub max_count: Option<i64>,
    /// The two listings: a status from the first rule that holds.
    pub status: Vec<StatusRule>,
    /// `signed = false`: a public call, never signed.
    pub unsigned: bool,
    /// Place and cancel: replies whose outcome is unknown, never a refusal.
    pub unknown: Vec<Pred>,
    /// Buying power: the currencies it is priced in; `[market]`'s alone when empty.
    pub currencies: Vec<String>,
    /// Place and cancel: reply paths and the request fields they repeat, with `or absent`.
    pub echo: Vec<(String, String, bool, Span)>,
    /// Place: checks before sending.
    pub checks: Checks,
    /// Place: reads before sending.
    pub before: Vec<Before>,
    /// `constant = { word = "text" }`: a word's value where the reply reads none.
    pub constants: Vec<(String, String, Span)>,
    /// Holdings: `totals = { KRW = { purchase_value = PATH, ... } }`, from the first page's root.
    pub totals: Vec<(String, Vec<(String, String)>)>,
    /// Listings: the average as filled amount over filled, to this many decimals, where none is read.
    pub average: Option<i64>,
    /// Holdings: `totals.page = "last"` reads the totals of the last page that states them.
    pub last_totals: bool,
}

/// Place: `decimals`, `on_tick`, `total` and `refuse`.
#[derive(Clone, Debug, Default)]
pub struct Checks {
    pub quantity_decimals: Option<i64>,
    pub price_decimals: Option<i64>,
    /// `exact_decimals = true`: the decimals as written, trailing zeros included.
    pub exact: bool,
    pub on_tick: Option<Span>,
    pub total: Option<(String, String)>,
    pub refuse: Vec<(Option<&'static str>, Vec<String>)>,
}

/// `[place.before.NAME]`: a read made before placing, and what its reply must hold.
#[derive(Clone, Debug)]
pub struct Before {
    pub name: String,
    pub call: Call,
    pub side: Option<&'static str>,
    pub missing: Option<String>,
    /// A reply path and its texts; `>= {quantity}` as `at_least`.
    pub require: Vec<Require>,
    pub cancelled: bool,
}

/// A reply path and its texts; `>= {quantity}` as `at_least`; the JSON kind a value is: `s`tring, `n`umber, `b`oolean.
pub type Require = (String, Vec<String>, bool, char);

/// The words an order's `refuse` entry may hold.
pub const ORDER_WORDS: &[&str] = &[
    "buy",
    "sell",
    "limit",
    "market",
    "day",
    "gtc",
    "ioc",
    "fok",
    "KRX",
    "NXT",
    "COMBINED",
    "unspecified",
];

/// A case's interval, environment and `today`, a bound in today's market day or none.
#[derive(Clone, Debug, Default)]
pub struct When {
    pub interval: Option<String>,
    pub env: Option<&'static str>,
    pub today: bool,
}

impl When {
    /// The case a key names, such as `"1m"`, `demo` or `"1m today"`.
    pub(super) fn of(key: &str, op: Option<Op>) -> Option<When> {
        let bars = op == Some(Op::Bars);
        let mut when = When::default();
        for word in key.split(' ') {
            if let Some(env) = ENVIRONMENTS.iter().find(|e| **e == word) {
                when.env = Some(when.env.is_none().then_some(*env)?);
            } else if bars && INTERVALS.contains(&word) && when.interval.is_none() {
                when.interval = Some(word.to_string());
            } else if bars && word == "today" && !when.today {
                when.today = true;
            } else {
                return None;
            }
        }
        Some(when)
    }

    fn words(&self) -> usize {
        usize::from(self.interval.is_some()) + usize::from(self.env.is_some()) + usize::from(self.today)
    }
}

impl Call {
    pub fn name(&self) -> &str {
        self.op.map_or("token", Op::name)
    }

    /// The fields and headers sent for an environment and a side, with the request fields the path takes.
    pub fn sent(&self, env: &str, side: Option<&str>, order_type: Option<&str>) -> Vec<(&Field, &Template)> {
        self.request
            .iter()
            .chain(&self.headers)
            .filter_map(|f| f.value.pick(env, side, order_type).map(|t| (f, t)))
            .collect()
    }
}

impl Reader<'_> {
    pub(super) fn call(&mut self, entry: &Entry, op: Option<Op>) -> Call {
        let section = self.section(&entry.key);
        let mut known = vec![
            "doc", "host", "method", "path", "headers", "request", "body", "response", "ok", "refused", "signed",
        ];
        if op.is_some_and(Op::pages) || op == Some(Op::Calendar) {
            known.push("paging");
        }
        if op.is_some_and(Op::is_listing) {
            known.push("incomplete");
        }
        if op.is_some_and(Op::is_order) {
            known.extend(["unknown", "echo"]);
        }
        if op == Some(Op::Place) {
            known.extend(["decimals", "exact_decimals", "on_tick", "total", "refuse", "before"]);
        }
        if op == Some(Op::Holdings) {
            known.extend(["sellable", "totals"]);
        }
        if matches!(op, Some(Op::Instrument | Op::WorkingOrders | Op::OrderHistory)) {
            known.push("constant");
        }
        if op.is_some_and(Op::is_listing) {
            known.push("average");
        }
        if matches!(op, Some(Op::Quote | Op::Instrument | Op::BuyingPower)) {
            known.push("no_match");
        }
        if op == Some(Op::BuyingPower) {
            known.push("currencies");
        }
        if op.is_some_and(Op::pages) {
            known.extend(["skip", "keep", "unique", "rows", "require", "fail"]);
        }
        if op == Some(Op::OrderHistory) {
            known.push("max_days");
        }
        if op.is_some_and(Op::is_listing) {
            known.push("status");
        }
        if op == Some(Op::Bars) {
            known.extend([
                "stamp",
                "in_progress",
                "later",
                "adjusted",
                "order",
                "max_count",
                "cursor",
            ]);
        }
        if op == Some(Op::Instrument) {
            known.push("require");
        }
        // A table named by an interval, an environment or `today` is a case: the call with its keys in place.
        let (cases, rest): (Vec<&Entry>, Vec<&Entry>) = entry
            .value
            .entries()
            .unwrap_or_default()
            .iter()
            .partition(|e| matches!(e.value.kind, Kind::Table(_)) && When::of(&e.key, op).is_some());
        let mut base = entry.clone();
        if !cases.is_empty() {
            base.value.kind = Kind::Table(rest.iter().map(|e| (*e).clone()).collect());
        }
        let entry = &base;
        let mut call = Call {
            op,
            section: section.clone(),
            span: entry.key_span,
            host: None,
            method: Method::Get,
            method_span: entry.key_span,
            path: Varied { cases: vec![] },
            headers: vec![],
            request: vec![],
            body: Body::Query,
            response: vec![],
            paging: None,
            ok: None,
            refused: vec![],
            incomplete: None,
            whole_holding: false,
            no_match: None,
            when: When::default(),
            cases: vec![],
            close_stamp: false,
            drop_in_progress: false,
            drop_later: false,
            later_fails: false,
            later_after: false,
            cursor_oldest: false,
            never_adjusted: false,
            newest_first: false,
            skip: None,
            keep: None,
            skip_compare: vec![],
            keep_compare: vec![],
            unique: None,
            require: vec![],
            fail: vec![],
            rows_optional: false,
            rows_null: false,
            fields: vec![],
            max_days: None,
            max_count: None,
            status: vec![],
            unsigned: false,
            unknown: vec![],
            echo: vec![],
            currencies: vec![],
            checks: Checks::default(),
            before: vec![],
            constants: vec![],
            totals: vec![],
            average: None,
            last_totals: false,
        };
        for case in &cases {
            let mut merged: Vec<Entry> = rest
                .iter()
                .filter(|e| !case.value.entries().unwrap_or_default().iter().any(|c| c.key == e.key))
                .map(|e| (*e).clone())
                .collect();
            merged.extend(case.value.entries().unwrap_or_default().iter().cloned());
            let named = Entry {
                key: format!("{}.\"{}\"", entry.key, case.key),
                key_span: case.key_span,
                value: Node {
                    span: case.value.span,
                    kind: Kind::Table(merged),
                },
            };
            let mut one = self.call(&named, op);
            one.when = When::of(&case.key, op).unwrap_or_default();
            call.cases.push(one);
        }
        call.cases.sort_by_key(|c| std::cmp::Reverse(c.when.words()));
        let Some(entries) = self.table(&entry.value, &entry.key, &known) else {
            return call;
        };
        if let Some(e) = entries.iter().find(|e| e.key == "incomplete")
            && op.is_some_and(Op::is_listing)
        {
            call.incomplete = self
                .str_of(&e.value, &format!("`{}.incomplete`", entry.key))
                .map(String::from);
            for other in entries
                .iter()
                .filter(|o| o.key != "incomplete" && known.contains(&o.key.as_str()))
            {
                self.error(
                    Code::UnknownKey,
                    format!(
                        "{section} is incomplete, so it has no `{}`: it is never called",
                        other.key
                    ),
                    other.key_span,
                    "beside `incomplete`",
                );
            }
            return call;
        }
        let sided = op.is_some_and(Op::is_order);
        let mut body = None;
        let missing: Vec<String> = ["method", "path"]
            .into_iter()
            .filter(|k| !entries.iter().any(|e| e.key == *k))
            .map(|k| format!("`{k}`"))
            .collect();
        if !missing.is_empty() {
            let keys = missing.join(" and ");
            let message = if op == Some(Op::BuyingPower) {
                format!("{section} declares buying power without its call: give {keys}, or leave the section out")
            } else {
                format!("{section} needs {keys}")
            };
            self.error(Code::MissingKey, message, entry.key_span, "this call");
        }
        for e in entries {
            let what = format!("`{}.{}`", entry.key, e.key);
            match e.key.as_str() {
                "doc" => {
                    self.str_of(&e.value, &what);
                }
                "host" => call.host = self.str_of(&e.value, &what).map(|h| (h.to_string(), e.value.span)),
                "method" => {
                    call.method_span = e.value.span;
                    if let Some(m) = self.str_of(&e.value, &what) {
                        call.method = match m {
                            "GET" => Method::Get,
                            "POST" => Method::Post,
                            "PUT" => Method::Put,
                            "PATCH" => Method::Patch,
                            "DELETE" => Method::Delete,
                            _ => {
                                self.error(
                                    Code::UnknownValue,
                                    format!("a method is GET, POST, PUT, PATCH or DELETE, not `{m}`"),
                                    e.value.span,
                                    "here",
                                );
                                Method::Post
                            }
                        };
                        if call.method == Method::Get && sided {
                            self.error(
                                Code::UnsafeMethod,
                                format!("{section} sends an order: it is never GET, which a client may send twice"),
                                e.value.span,
                                "an order sent as GET",
                            );
                        }
                    }
                }
                "path" => call.path = self.varied(&e.value, &what, sided, &mut |r, n| r.path(n)),
                "headers" => call.headers = self.fields(&e.value, &format!("{}.headers", entry.key), sided),
                "request" => call.request = self.fields(&e.value, &format!("{}.request", entry.key), sided),
                "body" => {
                    body = self.str_of(&e.value, &what).and_then(|b| match b {
                        "query" => Some(Body::Query),
                        "json" => Some(Body::Json),
                        "form" => Some(Body::Form),
                        _ => {
                            self.error(
                                Code::UnknownValue,
                                format!("`body` is query, json or form, not `{b}`"),
                                e.value.span,
                                "here",
                            );
                            None
                        }
                    });
                }
                "response" => call.response = self.mapping(&e.value, &format!("{}.response", entry.key), op),
                "paging" => call.paging = self.str_of(&e.value, &what).map(|p| (p.to_string(), e.value.span)),
                "no_match" => {
                    let allowed: &[&str] = match op {
                        Some(Op::Instrument) => &["fail", "not_listed"],
                        Some(Op::BuyingPower) => &["fail", "zero"],
                        _ => &["fail"],
                    };
                    match self.str_of(&e.value, &what) {
                        Some(v) if allowed.contains(&v) => call.no_match = Some(v.to_string()),
                        Some(v) => self.error(
                            Code::UnknownValue,
                            format!("{section}'s `no_match` is {}, not `{v}`", allowed.join(" or ")),
                            e.value.span,
                            "here",
                        ),
                        None => {}
                    }
                }
                "currencies" => {
                    for (code, span) in self.words_of(&e.value, &what) {
                        if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
                            call.currencies.push(code);
                        } else {
                            self.error(
                                Code::BadValue,
                                format!("`{code}` is not a currency code such as USD"),
                                span,
                                "here",
                            );
                        }
                    }
                }
                "constant" => {
                    for c in self.any_table(&e.value, &what).unwrap_or_default() {
                        if let Some(text) = self.str_of(&c.value, &format!("{what}.{}", c.key)) {
                            call.constants.push((c.key.clone(), text.to_string(), c.key_span));
                        }
                    }
                }
                "totals" => {
                    for c in self.any_table(&e.value, &what).unwrap_or_default() {
                        let at = format!("{what}.{}", c.key);
                        if c.key == "page" {
                            match self.str_of(&c.value, &at) {
                                Some("last") => call.last_totals = true,
                                Some("first") => {}
                                _ => self.error(
                                    Code::BadValue,
                                    format!("{at} is \"first\" or \"last\""),
                                    c.value.span,
                                    "here",
                                ),
                            }
                            continue;
                        }
                        let names = ["purchase_value", "market_value", "profit_loss"];
                        let paths: Vec<(String, String)> = self
                            .table(&c.value, &at, &names)
                            .unwrap_or_default()
                            .iter()
                            .filter_map(|f| self.str_of(&f.value, &at).map(|p| (f.key.clone(), p.to_string())))
                            .collect();
                        if paths.len() != names.len() {
                            self.error(
                                Code::MissingKey,
                                format!("{at} reads purchase_value, market_value and profit_loss"),
                                c.key_span,
                                "here",
                            );
                        }
                        call.totals.push((c.key.clone(), paths));
                    }
                }
                "average" => match e.value.kind {
                    Kind::Int(n) if (0..=18).contains(&n) => call.average = Some(n),
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is a number of decimals, 0 to 18"),
                        e.value.span,
                        "here",
                    ),
                },
                "sellable" => match self.str_of(&e.value, &what) {
                    Some("whole holding") => call.whole_holding = true,
                    Some(other) => self.error(
                        Code::UnknownValue,
                        format!("`sellable` is \"whole holding\", not `{other}`"),
                        e.value.span,
                        "here",
                    ),
                    None => {}
                },
                "ok" => {
                    call.ok = self.pred(&e.value, &what);
                    for c in call.ok.iter().flat_map(|p| &p.conds).filter(|c| c.key == "body") {
                        if !matches!(c.lits.as_slice(), [(None, Lit::Text(t))] if t == "empty" || t == "any") {
                            self.error(Code::BadValue, "`body` is \"empty\" or \"any\"", c.span, "here");
                        }
                    }
                }
                "stamp" | "in_progress" | "later" | "order" => {
                    let (choices, flag): (&[&str], &mut bool) = match e.key.as_str() {
                        "stamp" => (&["open", "close"], &mut call.close_stamp),
                        "in_progress" => (&["dropped"], &mut call.drop_in_progress),
                        "later" if matches!(&e.value.kind, Kind::Str(s) if s.starts_with("fails")) => {
                            call.later_after = matches!(&e.value.kind, Kind::Str(s) if s == "fails after");
                            (&["fails", "fails after"], &mut call.later_fails)
                        }
                        "later" => (&["dropped", "fails", "fails after"], &mut call.drop_later),
                        _ => (&["newest first"], &mut call.newest_first),
                    };
                    match self.str_of(&e.value, &what) {
                        Some(v) if choices.contains(&v) => *flag = v != "open",
                        Some(v) => self.error(
                            Code::UnknownValue,
                            format!("{what} is {}, not `{v}`", choices.join(" or ")),
                            e.value.span,
                            "here",
                        ),
                        None => {}
                    }
                }
                "cursor" => match self.str_of(&e.value, &what) {
                    Some("oldest") => call.cursor_oldest = true,
                    _ => self.error(Code::BadValue, format!("{what} is \"oldest\""), e.value.span, "here"),
                },
                "signed" => match e.value.kind {
                    Kind::Bool(false) => call.unsigned = true,
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is false, for a public call"),
                        e.value.span,
                        "here",
                    ),
                },
                "adjusted" => match e.value.kind {
                    Kind::Bool(false) => call.never_adjusted = true,
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is false, for bars never adjusted"),
                        e.value.span,
                        "here",
                    ),
                },
                "skip" | "keep" => {
                    // `compare` is over number words, beside the fields.
                    let mut value = e.value.clone();
                    if let Kind::Table(entries) = &value.kind
                        && let Some(is) = entries.iter().find(|c| c.key == "is")
                    {
                        self.error(
                            Code::UnknownKey,
                            format!("{what} names rows by their fields; `is` gives a status in a `status` rule"),
                            is.key_span,
                            "here",
                        );
                    }
                    if let Kind::Table(entries) = &mut value.kind
                        && let Some(at) = entries.iter().position(|c| c.key == "compare")
                    {
                        let compare = entries.remove(at);
                        let compare = self.compare(&compare, &what);
                        if e.key == "skip" {
                            call.skip_compare = compare;
                        } else {
                            call.keep_compare = compare;
                        }
                    }
                    self.rows = true;
                    let rule = self.pred(&value, &what);
                    self.rows = false;
                    let mut rule = rule;
                    // `symbol = "valid"`: the row's symbol word has [market]'s shape.
                    for c in rule.iter_mut().flat_map(|p| &mut p.conds) {
                        if c.key == "symbol" && matches!(c.lits.as_slice(), [(None, Lit::Text(t))] if t == "valid") {
                            c.lits = vec![(None, Lit::Is("symbol".into()))];
                        }
                    }
                    if e.key == "skip" {
                        call.skip = rule;
                    } else {
                        call.keep = rule;
                    }
                }
                "status" => {
                    self.rows = true;
                    call.status = self.status_rules(&e.value, &what);
                    self.rows = false;
                }
                "require" if op == Some(Op::Instrument) => {
                    call.fields = self.required(&e.value, &what);
                    if call.fields.iter().any(|r| r.2) {
                        self.error(Code::BadValue, "an instrument has no quantity", e.value.span, "here");
                    }
                }
                "require" | "fail" => {
                    self.rows = true;
                    let preds = self.preds(&e.value, &what);
                    self.rows = false;
                    if e.key == "require" {
                        call.require = preds;
                    } else {
                        call.fail = preds;
                    }
                }
                "unique" => call.unique = self.str_of(&e.value, &what).map(str::to_string),
                "rows" => match self.str_of(&e.value, &what) {
                    Some("optional") => call.rows_optional = true,
                    Some("optional or null") => (call.rows_optional, call.rows_null) = (true, true),
                    Some(other) => self.error(
                        Code::UnknownValue,
                        format!("`rows` is \"optional\" or \"optional or null\", not `{other}`"),
                        e.value.span,
                        "here",
                    ),
                    None => {}
                },
                "max_days" | "max_count" => match e.value.kind {
                    Kind::Int(n) if n >= 1 && e.key == "max_days" => call.max_days = Some(n),
                    Kind::Int(n) if n >= 1 => call.max_count = Some(n),
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is a whole number, at least 1"),
                        e.value.span,
                        "here",
                    ),
                },
                "decimals" => {
                    for d in self
                        .table(&e.value, &format!("{}.decimals", entry.key), &["quantity", "price"])
                        .unwrap_or_default()
                    {
                        match self.int_of(&d.value, &what) {
                            Some(n) if n >= 0 && d.key == "quantity" => call.checks.quantity_decimals = Some(n),
                            Some(n) if n >= 0 => call.checks.price_decimals = Some(n),
                            Some(_) => {
                                self.error(Code::BadValue, format!("{what} are at least 0"), d.value.span, "here")
                            }
                            None => {}
                        }
                    }
                }
                "exact_decimals" => call.checks.exact = self.bool_of(&e.value, &what).unwrap_or(false),
                "on_tick" => match e.value.kind {
                    Kind::Bool(true) => call.checks.on_tick = Some(e.value.span),
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is true, or left out"),
                        e.value.span,
                        "here",
                    ),
                },
                "total" => match &e.value.kind {
                    Kind::Array(items)
                        if items.len() == 2
                            && items
                                .iter()
                                .all(|i| matches!(&i.kind, Kind::Str(t) if super::hosts::decimal(t))) =>
                    {
                        let texts: Vec<String> = items
                            .iter()
                            .filter_map(|i| match &i.kind {
                                Kind::Str(t) => Some(t.clone()),
                                _ => None,
                            })
                            .collect();
                        call.checks.total = Some((texts[0].clone(), texts[1].clone()));
                    }
                    _ => self.error(
                        Code::BadValue,
                        format!("{what} is [least, most], two decimals as texts"),
                        e.value.span,
                        "here",
                    ),
                },
                "refuse" => {
                    let varied = self.varied(&e.value, &what, false, &mut |r, n| {
                        let entries = r.words_of(n, &what);
                        for (entry, span) in &entries {
                            if let Some(bad) = entry.split(' ').find(|w| !ORDER_WORDS.contains(w)) {
                                r.error(
                                    Code::UnknownValue,
                                    format!("`{bad}` is not a side, an order type, a time in force or a venue"),
                                    *span,
                                    "here",
                                );
                            }
                        }
                        Some(entries.into_iter().map(|(w, _)| w).collect::<Vec<_>>())
                    });
                    call.checks.refuse = varied.cases.into_iter().map(|c| (c.env, c.value)).collect();
                }
                "before" => {
                    for b in self.any_table(&e.value, &what).unwrap_or_default() {
                        if let Some(one) = self.before(b, &entry.key) {
                            call.before.push(one);
                        }
                    }
                }
                "refused" if sided => call.refused = self.refusals(&e.value, &format!("{}.refused", entry.key)),
                "unknown" => call.unknown = self.preds(&e.value, &what),
                "echo" => {
                    for f in self.any_table(&e.value, &what).unwrap_or_default() {
                        if let Some(sent) = self.str_of(&f.value, &format!("{what}.{}", f.key)) {
                            let (field, absent) = match sent.strip_suffix(" or absent") {
                                Some(field) => (field, true),
                                None => (sent, false),
                            };
                            call.echo.push((f.key.clone(), field.to_string(), absent, f.value.span));
                        }
                    }
                }
                "refused" => {
                    let message = if op.is_some_and(Op::is_listing) {
                        format!(
                            "{section} lists orders and refuses none: a listed order's status is read through [values]"
                        )
                    } else {
                        format!("{section} refuses nothing: only place and cancel list the broker's refusals")
                    };
                    self.error(Code::MisplacedRefusal, message, e.key_span, "here");
                }
                _ => {}
            }
        }
        if call.no_match.is_none() && call.response.iter().any(|m| m.path.contains('[')) {
            self.error(
                Code::MissingKey,
                format!("{section} picks a row: say with `no_match` what a reply without it reads as"),
                entry.key_span,
                "this call",
            );
        }
        if body.is_some_and(|b| b != Body::Query) && call.method == Method::Get {
            let at = entries
                .iter()
                .find(|e| e.key == "body")
                .map_or(entry.key_span, |e| e.value.span);
            self.error(Code::BadValue, "a GET request has no body", at, "here");
        }
        call.body = body.unwrap_or(match call.method {
            Method::Get | Method::Delete => Body::Query,
            _ => Body::Json,
        });
        call
    }

    /// `[place.before.NAME]`: a read call with `side`, `missing`, `require` and `as`.
    fn before(&mut self, b: &Entry, place: &str) -> Option<Before> {
        const OWN: &[&str] = &["side", "missing", "require", "as"];
        let entries = self.any_table(&b.value, &format!("{place}.before.{}", b.key))?;
        let (own, rest): (Vec<&Entry>, Vec<&Entry>) = entries.iter().partition(|e| OWN.contains(&e.key.as_str()));
        let read = Entry {
            key: format!("{place}.before.{}", b.key),
            key_span: b.key_span,
            value: Node {
                span: b.value.span,
                kind: Kind::Table(rest.into_iter().cloned().collect()),
            },
        };
        let mut out = Before {
            name: b.key.clone(),
            call: self.call(&read, Some(Op::Quote)),
            side: None,
            missing: None,
            require: vec![],
            cancelled: false,
        };
        for e in own {
            let what = format!("`{place}.before.{}.{}`", b.key, e.key);
            match e.key.as_str() {
                "side" => {
                    let side = self.str_of(&e.value, &what);
                    match side.and_then(|s| SIDES.iter().find(|w| **w == s)) {
                        Some(side) => out.side = Some(side),
                        None if side.is_some() => self.error(
                            Code::UnknownValue,
                            format!("{what} is buy or sell"),
                            e.value.span,
                            "here",
                        ),
                        None => {}
                    }
                }
                "missing" => out.missing = self.str_of(&e.value, &what).map(String::from),
                "as" => match self.str_of(&e.value, &what) {
                    Some("cancelled") => out.cancelled = true,
                    Some(_) => self.error(
                        Code::UnknownValue,
                        format!("{what} is \"cancelled\""),
                        e.value.span,
                        "here",
                    ),
                    None => {}
                },
                _ => out.require = self.required(&e.value, &what),
            }
        }
        Some(out)
    }

    /// Reply paths and the values each may hold, of the JSON kind written.
    fn required(&mut self, node: &Node, what: &str) -> Vec<Require> {
        let mut out = vec![];
        for r in self.any_table(node, what).unwrap_or_default() {
            let (texts, kind) = match &r.value.kind {
                Kind::Bool(v) => (vec![v.to_string()], 'b'),
                Kind::Int(v) => (vec![v.to_string()], 'n'),
                _ => (self.words_of(&r.value, what).into_iter().map(|(w, _)| w).collect(), 's'),
            };
            let at_least = texts.len() == 1 && texts[0] == ">= {quantity}";
            out.push((r.key.clone(), if at_least { vec![] } else { texts }, at_least, kind));
        }
        out
    }

    /// Headers or request fields: each a template, or templates by environment and side.
    pub(super) fn fields(&mut self, node: &Node, path: &str, sided: bool) -> Vec<Field> {
        let Some(entries) = self.any_table(node, path) else {
            return vec![];
        };
        let mut out = vec![];
        for e in entries {
            let what = format!("`{path}.{}`", e.key);
            // A list sends the field once for each value.
            let items: Vec<&Node> = match &e.value.kind {
                Kind::Array(items) if path.ends_with("request") => items.iter().collect(),
                _ => vec![&e.value],
            };
            for item in items {
                let value = self.varied(item, &what, sided, &mut |r, n| r.template(n, &what));
                out.push(Field {
                    name: e.key.clone(),
                    span: e.key_span,
                    value,
                });
            }
        }
        out
    }

    /// A value, or a table of values by environment (`real`, `demo`), by side (`buy`, `sell`), or by both.
    pub(super) fn varied<T>(
        &mut self,
        node: &Node,
        what: &str,
        sided: bool,
        leaf: &mut dyn FnMut(&mut Self, &Node) -> Option<T>,
    ) -> Varied<T> {
        let mut cases = vec![];
        self.cases(node, what, sided, None, true, leaf, &mut cases);
        Varied { cases }
    }

    #[allow(clippy::too_many_arguments)]
    fn cases<T>(
        &mut self,
        node: &Node,
        what: &str,
        sided: bool,
        env: Option<&'static str>,
        by_env: bool,
        leaf: &mut dyn FnMut(&mut Self, &Node) -> Option<T>,
        out: &mut Vec<Case<T>>,
    ) {
        let Kind::Table(entries) = &node.kind else {
            if let Some(value) = leaf(self, node) {
                out.push(Case {
                    env,
                    side: None,
                    order_type: None,
                    span: node.span,
                    value,
                });
            }
            return;
        };
        let envs = entries.iter().all(|e| ENVIRONMENTS.contains(&e.key.as_str()));
        let types = entries.iter().all(|e| TYPES.contains(&e.key.as_str()));
        let sides = types || entries.iter().all(|e| SIDES.contains(&e.key.as_str()));
        if entries.is_empty() || !(envs && by_env || sides) {
            let allowed = if by_env {
                "real and demo, or buy and sell, or limit and market"
            } else {
                "buy and sell"
            };
            self.error(
                Code::UnknownKey,
                format!("{what} is a value, or a table by {allowed}"),
                node.span,
                "here",
            );
            return;
        }
        let mut sides_reported = false;
        for e in entries {
            if envs && by_env {
                let env = ENVIRONMENTS.iter().find(|n| **n == e.key).copied();
                self.cases(&e.value, what, sided, env, false, leaf, out);
                continue;
            }
            if !sided {
                if std::mem::replace(&mut sides_reported, true) {
                    continue;
                }
                self.error(
                    Code::NoSide,
                    format!("{what} differs by side, but the call has no side: only place and cancel do"),
                    e.key_span,
                    "a side",
                );
                continue;
            }
            let side = SIDES.iter().find(|s| **s == e.key).copied();
            let order_type = TYPES.iter().find(|s| **s == e.key).copied();
            match &e.value.kind {
                Kind::Table(_) => self.error(
                    Code::WrongType,
                    format!("{what} for one side is a value, not a table"),
                    e.value.span,
                    "here",
                ),
                _ => {
                    if let Some(value) = leaf(self, &e.value) {
                        out.push(Case {
                            env,
                            side,
                            order_type,
                            span: e.key_span,
                            value,
                        });
                    }
                }
            }
        }
    }

    /// A path: `/` then literal text and `{field}`, each a request field sent in the path.
    fn path(&mut self, node: &Node) -> Option<Vec<PathPiece>> {
        let text = self.str_of(node, "a path")?;
        if !text.starts_with('/') {
            self.error(
                Code::BadValue,
                format!("a path starts with `/`, not `{text}`"),
                node.span,
                "here",
            );
            return None;
        }
        let base = self.contents(node, text);
        let mut pieces = vec![];
        let mut rest = text;
        let mut offset = 0;
        while let Some(open) = rest.find('{') {
            if open > 0 {
                pieces.push(PathPiece::Lit(rest[..open].to_string()));
            }
            let Some(close) = rest[open..].find('}') else {
                let span = base.map_or(node.span, |b| Span::new(b + offset + open, b + offset + open + 1));
                self.error(Code::BadPlaceholder, "a `{` is not closed", span, "opened here");
                return None;
            };
            let span = base.map_or(node.span, |b| {
                Span::new(b + offset + open, b + offset + open + close + 1)
            });
            pieces.push(PathPiece::Field(rest[open + 1..open + close].to_string(), span));
            offset += open + close + 1;
            rest = &rest[open + close + 1..];
        }
        if !rest.is_empty() {
            pieces.push(PathPiece::Lit(rest.to_string()));
        }
        Some(pieces)
    }
}

#[cfg(test)]
mod tests {
    use crate::diag::Code;
    use crate::spec::tests::{codes, read_text, sample_with, without_section};
    use crate::spec::{Body, Op};

    #[test]
    fn an_order_is_never_get() {
        let text = sample_with("method = \"DELETE\"", "method = \"GET\"");
        assert_eq!(codes(&text), [Code::UnsafeMethod]);
    }

    #[test]
    fn a_body_goes_with_any_key_order() {
        let text = sample_with(
            "method = \"POST\"\npath = \"/oauth/token\"\nbody = \"form\"",
            "body = \"form\"\nmethod = \"POST\"\npath = \"/oauth/token\"",
        );
        assert!(codes(&text).is_empty());
        let text = sample_with(
            "method = \"POST\"\npath = \"/oauth/token\"",
            "method = \"GET\"\npath = \"/oauth/token\"",
        );
        assert_eq!(codes(&text), [Code::BadValue]);
    }

    #[test]
    fn a_side_needs_an_order() {
        let text = sample_with(
            "path = \"/v1/quote/{code}\"",
            "path = { buy = \"/v1/quote/{code}\", sell = \"/q\" }",
        );
        assert_eq!(codes(&text), [Code::NoSide]);
    }

    #[test]
    fn values_pick_by_environment_and_side() {
        let spec = read_text(crate::spec::tests::SAMPLE).unwrap();
        let place = spec.call(Op::Place).unwrap();
        let tr = |env, side| {
            place
                .headers
                .iter()
                .find(|h| h.name == "tr_id")
                .and_then(|h| h.value.pick(env, Some(side), None))
                .map(|t| format!("{:?}", t.pieces))
        };
        assert!(tr("real", "buy").unwrap().contains("TB"));
        assert!(tr("demo", "sell").unwrap().contains("VS"));
        assert_eq!(place.body, Body::Json);
    }

    #[test]
    fn a_listing_may_be_incomplete_alone() {
        let text = without_section("order_history") + "[order_history]\nincomplete = \"symbol required\"\n";
        let spec = read_text(&text).unwrap();
        let history = spec.call(Op::OrderHistory).unwrap();
        assert_eq!(history.incomplete.as_deref(), Some("symbol required"));
        let text = text.replace("incomplete = ", "method = \"GET\"\nincomplete = ");
        assert_eq!(codes(&text), [Code::UnknownKey]);
    }

    #[test]
    fn sellable_is_whole_holding_only() {
        let text = sample_with("sellable = \"whole holding\"", "sellable = \"some\"");
        assert_eq!(codes(&text), [Code::UnknownValue]);
    }

    #[test]
    fn a_case_reports_its_own_keys_once() {
        let bars = "response.data.rows = { day = \"date YYYYMMDD\", hm = \"time HHmm\", o = \"open\", h = \"high\", l = \"low\", c = \"close\", v = \"volume\" }\n";
        let text = sample_with(
            bars,
            &format!("{bars}stamp = \"clse\"\n\n[bars.\"1m\"]\nin_progress = \"dropped\"\n"),
        );
        assert_eq!(codes(&text), [Code::UnknownValue]);
        let text = sample_with(bars, &format!("{bars}\n[bars.\"1m\"]\nstamp = \"clse\"\n"));
        assert_eq!(codes(&text), [Code::UnknownValue]);
        let text = sample_with("[place]\n", "[place]\nok = { status = \"2xx\", body = \"empty\" }\n");
        assert_eq!(codes(&text), [Code::BadValue]);
    }

    #[test]
    fn buying_power_needs_its_call() {
        let text = sample_with("path = \"/v1/accounts/{account}/cash\"\n", "");
        let d = read_text(&text).unwrap_err();
        assert_eq!(d[0].code, Code::MissingKey);
        assert!(
            d[0].message.contains("declares buying power without its call"),
            "{}",
            d[0].message
        );
    }
}

/// A listed order's status rule: row conditions and comparisons that must hold, then a status or a field to read.
#[derive(Clone, Debug)]
pub struct StatusRule {
    pub when: Pred,
    /// `filled > 0`: a number word, `=`, `<` or `>`, and a number word or 0.
    pub compare: Vec<(String, char, String)>,
    pub is: Option<String>,
    /// A field mapped as `status`, whose table gives the word; a code it lacks goes on to the next rule.
    pub read: Option<String>,
}

impl Reader<'_> {
    /// `"filled > 0, remaining = 0"`: number words or 0, compared with `=`, `<` or `>`.
    pub(super) fn compare(&mut self, e: &Entry, what: &str) -> Vec<(String, char, String)> {
        let mut out = vec![];
        for part in self.str_of(&e.value, what).unwrap_or_default().split(',') {
            let words: Vec<&str> = part.split_whitespace().collect();
            let number = |w: &str| w == "0" || super::tables::NUMBERS.contains(&w);
            match words[..] {
                [a, op @ ("=" | "<" | ">"), b] if number(a) && number(b) => {
                    out.push((a.to_string(), op.chars().next().unwrap_or('='), b.to_string()))
                }
                _ => self.error(
                    Code::BadValue,
                    format!("`{}` is not a comparison such as `filled > 0`", part.trim()),
                    e.value.span,
                    "here",
                ),
            }
        }
        out
    }

    fn status_rules(&mut self, node: &Node, what: &str) -> Vec<StatusRule> {
        let Kind::Array(items) = &node.kind else {
            self.error(Code::WrongType, format!("{what} is a list of rules"), node.span, "here");
            return vec![];
        };
        let mut out = vec![];
        for item in items {
            let Some(entries) = self.any_table(item, what) else {
                continue;
            };
            let mut rule = StatusRule {
                when: Pred {
                    conds: vec![],
                    span: item.span,
                    wait: None,
                    pace: false,
                    stated: false,
                },
                compare: vec![],
                is: None,
                read: None,
            };
            for e in entries {
                match e.key.as_str() {
                    "is" => match self.str_of(&e.value, what) {
                        Some(w) if super::tables::kind_words("status").contains(&w) => rule.is = Some(w.to_string()),
                        Some(w) => self.error(
                            Code::UnknownWord,
                            format!("`{w}` is not a status"),
                            e.value.span,
                            "here",
                        ),
                        None => {}
                    },
                    "read" => rule.read = self.str_of(&e.value, what).map(str::to_string),
                    "compare" => rule.compare = self.compare(e, what),
                    _ => {
                        if let Some(c) = self.cond(e, what) {
                            rule.when.conds.push(c);
                        }
                    }
                }
            }
            if rule.is.is_some() == rule.read.is_some() {
                self.error(
                    Code::MissingKey,
                    "a status rule has `is` or `read`, one of them",
                    item.span,
                    "here",
                );
            }
            out.push(rule);
        }
        out
    }
}
