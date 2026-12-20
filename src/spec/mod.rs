//! The spec: reads a broker's API spec into a checked model, as `docs/reference/` defines it.

mod calendar;
mod calls;
mod check;
mod hosts;
mod listings;
mod outcomes;
mod tables;
mod template;

pub use calendar::Calendar;
pub use calls::{Body, Call, Case, Field, Method, PathPiece, Require, Varied};
pub use hosts::{Host, LoginField, Market, OptType, OptionDecl, PriceRule, Shape, minutes};
pub use listings::{Flag, PageRequest, Paging};
pub use outcomes::{Ack, Cond, Envelope, Lit, Pred, Refusal};
pub use tables::{Form, Mapped, Table, Word};
pub use template::{Absent, Edge, Format, Name, Piece, Placeholder, Template};

use crate::diag::{Code, Diag, Span};
use crate::toml::{Entry, Kind, Node};

/// The operations of `adapter::BasicBroker`'s profile, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Quote,
    Bars,
    Holdings,
    Instrument,
    BuyingPower,
    Place,
    Cancel,
    WorkingOrders,
    OrderHistory,
    /// `[calendar]`, optional and outside the profile's list.
    Calendar,
}

impl Op {
    pub const ALL: [Op; 9] = [
        Op::Quote,
        Op::Bars,
        Op::Holdings,
        Op::Instrument,
        Op::BuyingPower,
        Op::Place,
        Op::Cancel,
        Op::WorkingOrders,
        Op::OrderHistory,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Op::Quote => "quote",
            Op::Bars => "bars",
            Op::Holdings => "holdings",
            Op::Instrument => "instrument",
            Op::BuyingPower => "buying_power",
            Op::Place => "place",
            Op::Cancel => "cancel",
            Op::WorkingOrders => "working_orders",
            Op::OrderHistory => "order_history",
            Op::Calendar => "calendar",
        }
    }

    /// Place and cancel send an order, and they alone have a side.
    pub fn is_order(self) -> bool {
        matches!(self, Op::Place | Op::Cancel)
    }

    pub fn is_listing(self) -> bool {
        matches!(self, Op::WorkingOrders | Op::OrderHistory)
    }

    pub fn pages(self) -> bool {
        matches!(self, Op::Bars | Op::Holdings | Op::WorkingOrders | Op::OrderHistory)
    }
}

/// How an order's reference is made from reply words, such as `{branch}:{order_id}`.
#[derive(Clone, Debug)]
pub struct Reference {
    pub parts: Vec<&'static str>,
    pub separators: Vec<String>,
    pub span: Span,
    pub unique: bool,
}

/// A checked spec.
#[derive(Clone, Debug)]
pub struct Spec {
    pub name: String,
    pub market: Market,
    pub login: Vec<LoginField>,
    pub options: Vec<OptionDecl>,
    pub hosts: Vec<Host>,
    pub environments: Vec<&'static str>,
    pub headers: Vec<Field>,
    pub envelope: Envelope,
    pub reference: Reference,
    pub values: Vec<Table>,
    pub paging: Vec<Paging>,
    pub token: Option<Call>,
    pub calls: Vec<Call>,
    pub signing: Option<Signing>,
    pub calendar: Option<Calendar>,
}

/// `[signing]`: how each call but those with `signed = false` is signed.
#[derive(Clone, Debug)]
pub struct Signing {
    /// `ed25519` or `jwt-hs512`.
    pub scheme: String,
    pub key: Template,
    /// jwt-hs512: the access key claim.
    pub access: Option<Template>,
    pub span: Span,
}

impl Spec {
    pub fn call(&self, op: Op) -> Option<&Call> {
        self.calls.iter().find(|c| c.op == Some(op))
    }

    /// Whether a demo account reads market data with the real login: the calendar has a demo case.
    pub fn demo_needs_real_market_data(&self) -> bool {
        self.calendar.as_ref().is_some_and(|k| k.demo.is_some())
    }

    /// The bars call for an interval and environment, a bound today or another day, chosen as the runtime chooses.
    fn bars_for(&self, interval: &str, env: &str, today: bool) -> Option<&Call> {
        let bars = self.call(Op::Bars)?;
        let holds = |c: &&Call| {
            c.when.env.is_none_or(|e| e == env)
                && c.when.interval.as_deref().is_none_or(|i| i == interval)
                && (!c.when.today || today)
        };
        Some(bars.cases.iter().find(holds).unwrap_or(bars))
    }

    /// The market's intervals a read by count serves: none of their bars calls pages back within one day.
    pub fn count_intervals(&self) -> Vec<&str> {
        let within_day = |c: &Call| {
            c.paging
                .as_ref()
                .and_then(|(name, _)| self.paging.iter().find(|p| &p.name == name))
                .is_some_and(|p| p.back.is_some_and(|(_, same_day)| same_day))
        };
        self.market
            .intervals
            .iter()
            .map(String::as_str)
            .filter(|i| {
                !self.environments.iter().any(|env| {
                    [false, true]
                        .into_iter()
                        .any(|today| self.bars_for(i, env, today).is_some_and(within_day))
                })
            })
            .collect()
    }

    /// Whether the demo login can read a backtest's bars: every bars call goes to one URL in both environments.
    pub fn demo_bars(&self) -> bool {
        let url = |c: &Call, env: &str| {
            let name = c.host.as_ref().map_or("rest", |(h, _)| h.as_str());
            let host = self.hosts.iter().find(|h| h.name == name)?;
            let at = |want: Option<&str>| host.urls.iter().find(|(e, _)| *e == want);
            at(Some(env)).or_else(|| at(None)).map(|(_, u)| u)
        };
        ["real", "demo"].iter().all(|e| self.environments.contains(e))
            && self.call(Op::Bars).is_some()
            && self.market.intervals.iter().all(|i| {
                [false, true].into_iter().all(|today| {
                    let real = self.bars_for(i, "real", today).and_then(|c| url(c, "real"));
                    let demo = self.bars_for(i, "demo", today).and_then(|c| url(c, "demo"));
                    real.is_some() && real == demo
                })
            })
    }

    /// The table a reply field reads through: `CALL.FIELD` where the spec has one, else the field's.
    pub fn reply_table(&self, op: Option<Op>, field: &str) -> String {
        let own = format!("{}.{field}", op.map_or("token", Op::name));
        if self.values.iter().any(|t| t.field == own) {
            own
        } else {
            field.to_string()
        }
    }
}

/// Reads a whole file as the spec.
pub fn read(root: &Node, source: &str) -> Result<Spec, Vec<Diag>> {
    let anchor = root.get("name").map(|e| e.key_span).unwrap_or_default();
    let mut r = Reader {
        source,
        diags: vec![],
        rows: false,
    };
    let spec = r.spec(root, anchor);
    // A case reads its call's keys again: what they get wrong is reported once.
    let mut seen: Vec<(Code, Span)> = vec![];
    r.diags.retain(|d| {
        let key = (d.code, d.span);
        let new = !seen.contains(&key);
        seen.push(key);
        new
    });
    if r.diags.is_empty() {
        check::check(&spec, anchor, &mut r.diags);
    }
    if r.diags.is_empty() { Ok(spec) } else { Err(r.diags) }
}

/// Reads tables, reporting every problem it meets and going on where it can.
pub(crate) struct Reader<'s> {
    pub source: &'s str,
    pub diags: Vec<Diag>,
    /// Reading a row's conditions, where `status` is a field.
    pub rows: bool,
}

impl Reader<'_> {
    pub fn error(&mut self, code: Code, message: impl Into<String>, span: Span, label: impl Into<String>) {
        self.diags.push(Diag::new(code, message, span, label));
    }

    /// `[name]` as the user wrote it.
    pub fn section(&self, path: &str) -> String {
        if path.is_empty() {
            "the spec".into()
        } else {
            format!("[{path}]")
        }
    }

    /// The entries of a table, each unknown key reported, with the nearest known one.
    pub fn table<'n>(&mut self, node: &'n Node, path: &str, known: &[&str]) -> Option<&'n [Entry]> {
        let entries = self.any_table(node, path)?;
        for e in entries {
            if !known.contains(&e.key.as_str()) {
                self.unknown_key(&e.key, e.key_span, path, known);
            }
        }
        Some(entries)
    }

    /// The entries of a table whose keys are names the spec chooses.
    pub fn any_table<'n>(&mut self, node: &'n Node, path: &str) -> Option<&'n [Entry]> {
        let entries = node.entries();
        if entries.is_none() {
            self.error(
                Code::WrongType,
                format!("{} is a table, not {}", self.section(path), node.type_name()),
                node.span,
                "here",
            );
        }
        entries
    }

    pub fn unknown_key(&mut self, key: &str, span: Span, path: &str, known: &[&str]) {
        let mut d = Diag::new(
            Code::UnknownKey,
            format!("{} has no key `{key}`", self.section(path)),
            span,
            "unknown",
        );
        if let Some(near) = nearest(key, known) {
            d = d.note(format!("did you mean `{near}`?"));
        }
        self.diags.push(d);
    }

    pub fn str_of<'n>(&mut self, node: &'n Node, what: &str) -> Option<&'n str> {
        match &node.kind {
            Kind::Str(s) => Some(s),
            _ => {
                self.error(
                    Code::WrongType,
                    format!("{what} is a string, not {}", node.type_name()),
                    node.span,
                    "here",
                );
                None
            }
        }
    }

    pub fn bool_of(&mut self, node: &Node, what: &str) -> Option<bool> {
        match node.kind {
            Kind::Bool(b) => Some(b),
            _ => {
                self.error(
                    Code::WrongType,
                    format!("{what} is a boolean, not {}", node.type_name()),
                    node.span,
                    "here",
                );
                None
            }
        }
    }

    pub fn int_of(&mut self, node: &Node, what: &str) -> Option<i64> {
        match node.kind {
            Kind::Int(i) => Some(i),
            _ => {
                self.error(
                    Code::WrongType,
                    format!("{what} is an integer, not {}", node.type_name()),
                    node.span,
                    "here",
                );
                None
            }
        }
    }

    /// The string's contents and where they start, when the source holds them as they are (no escapes).
    pub fn contents(&self, node: &Node, text: &str) -> Option<usize> {
        let raw = self.source.get(node.span.start..node.span.end)?;
        for quote in ["\"\"\"", "'''", "\"", "'"] {
            if raw.len() >= 2 * quote.len()
                && raw.starts_with(quote)
                && raw.ends_with(quote)
                && &raw[quote.len()..raw.len() - quote.len()] == text
            {
                return Some(node.span.start + quote.len());
            }
        }
        None
    }

    fn signing(&mut self, entry: &Entry) -> Option<Signing> {
        let entries = self.table(&entry.value, "signing", &["scheme", "key", "access"])?;
        let get = |key: &str| entries.iter().find(|e| e.key == key);
        let scheme = get("scheme").and_then(|e| self.str_of(&e.value, "`signing.scheme`").map(|s| (s, e.value.span)));
        let jwt = match scheme {
            Some(("ed25519", _)) => false,
            Some(("jwt-hs512", _)) => true,
            Some((other, span)) => {
                self.error(
                    Code::UnknownValue,
                    format!("`signing.scheme` is ed25519 or jwt-hs512, not `{other}`"),
                    span,
                    "here",
                );
                return None;
            }
            None => {
                self.error(
                    Code::MissingKey,
                    "[signing] needs `scheme`",
                    entry.key_span,
                    "this table",
                );
                return None;
            }
        };
        let Some(key) = get("key").and_then(|e| self.template(&e.value, "`signing.key`")) else {
            self.error(Code::MissingKey, "[signing] needs `key`", entry.key_span, "this table");
            return None;
        };
        let access = get("access").and_then(|e| self.template(&e.value, "`signing.access`"));
        if jwt != access.is_some() {
            self.error(
                Code::MissingKey,
                "[signing] has `access` for jwt-hs512, its access key claim, and only then",
                entry.key_span,
                "this table",
            );
        }
        Some(Signing {
            scheme: scheme.map(|(s, _)| s.to_string()).unwrap_or_default(),
            key,
            access,
            span: entry.key_span,
        })
    }

    fn spec(&mut self, block: &Node, anchor: Span) -> Spec {
        const KEYS: &[&str] = &[
            "name",
            "doc",
            "market",
            "login",
            "options",
            "hosts",
            "headers",
            "response",
            "orders",
            "values",
            "paging",
            "token",
            "signing",
            "quote",
            "bars",
            "holdings",
            "instrument",
            "buying_power",
            "place",
            "cancel",
            "working_orders",
            "order_history",
            "calendar",
        ];
        self.table(block, "", KEYS);
        let name = match block.get("name") {
            Some(e) => {
                let name = self.str_of(&e.value, "`name`").map(String::from);
                let problem = match name.as_deref() {
                    None => None,
                    Some(n) if !is_name(n) => Some(format!(
                        "`name` is a lowercase letter, then lowercase letters, digits and `_`, not `{n}`"
                    )),
                    Some(n) if n.contains("__") => Some(format!(
                        "`name` names the broker's C++ namespace, and `{n}` has `__`, which C++ reserves"
                    )),
                    Some(n) if CPP_KEYWORDS.contains(&n) => Some(format!(
                        "`name` names the broker's C++ namespace, and `{n}` is a C++ keyword"
                    )),
                    Some(n)
                        if n == "posix"
                            || n.strip_prefix("std")
                                .is_some_and(|d| d.chars().all(|c| c.is_ascii_digit())) =>
                    {
                        Some(format!(
                            "`name` names the broker's C++ namespace, and C++ reserves `{n}`"
                        ))
                    }
                    Some(_) => None,
                };
                if let Some(message) = problem {
                    self.error(Code::BadValue, message, e.value.span, "here");
                }
                name.unwrap_or_default()
            }
            None => {
                self.error(Code::MissingKey, "a spec needs `name`", anchor, "in this spec");
                String::new()
            }
        };
        if let Some(e) = block.get("doc") {
            self.str_of(&e.value, "`doc`");
        }
        let market = self.market(block.get("market"), anchor);
        let login = block.get("login").map(|e| self.login(&e.value)).unwrap_or_default();
        let options = block.get("options").map(|e| self.options(&e.value)).unwrap_or_default();
        let (hosts, environments) = self.hosts(block.get("hosts"), anchor);
        let headers = match block.get("headers") {
            Some(e) => self.fields(&e.value, "headers", false),
            None => vec![],
        };
        let envelope = self.envelope(block.get("response"), anchor);
        let reference = self.reference(block.get("orders"));
        let values = block.get("values").map(|e| self.values(&e.value)).unwrap_or_default();
        let paging = block.get("paging").map(|e| self.paging(&e.value)).unwrap_or_default();
        let token = block.get("token").map(|e| self.call(e, None));
        let signing = block.get("signing").and_then(|e| self.signing(e));
        let mut calls = vec![];
        for op in Op::ALL {
            if let Some(e) = block.get(op.name()) {
                calls.push(self.call(e, Some(op)));
            }
        }
        let calendar = block.get("calendar").and_then(|e| self.calendar(e));
        let pager = calendar.iter().flat_map(|c| &c.call).filter_map(|c| c.paging.as_ref());
        for (name, span) in pager {
            if paging.iter().any(|p| &p.name == name && !p.partial) {
                let rule = self.section(&format!("paging.{name}"));
                self.error(
                    Code::MissingKey,
                    format!("{rule} pages a calendar, so it needs `ends = \"partial\"`: a page that stops it keeps the days read"),
                    *span,
                    "this rule",
                );
            }
        }
        Spec {
            name,
            market,
            login,
            options,
            hosts,
            environments,
            headers,
            envelope,
            reference,
            values,
            paging,
            token,
            calls,
            signing,
            calendar,
        }
    }

    fn reference(&mut self, orders: Option<&Entry>) -> Reference {
        let mut out = Reference {
            parts: vec!["order_id"],
            separators: vec![],
            span: Span::default(),
            unique: false,
        };
        let Some(orders) = orders else {
            return out;
        };
        out.span = orders.key_span;
        let Some(entries) = self.table(&orders.value, "orders", &["reference", "unique_references"]) else {
            return out;
        };
        for e in entries {
            match e.key.as_str() {
                "unique_references" => out.unique = self.bool_of(&e.value, "`unique_references`").unwrap_or(false),
                "reference" => {
                    if let Some(text) = self.str_of(&e.value, "`reference`") {
                        out.span = e.value.span;
                        if let Some((parts, separators)) = self.reference_text(text, e.value.span) {
                            out.parts = parts;
                            out.separators = separators;
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// `{a}SEP{b}...`: reply words, each once, apart by a separator, so a reference splits back into its parts.
    fn reference_text(&mut self, text: &str, span: Span) -> Option<(Vec<&'static str>, Vec<String>)> {
        const PARTS: &[&str] = &["order_id", "branch", "symbol"];
        let bad = |r: &mut Self, message: String| {
            r.error(Code::BadValue, message, span, "here");
            None
        };
        let mut parts: Vec<&'static str> = vec![];
        let mut separators = vec![];
        let mut rest = text;
        loop {
            let Some(after) = rest.strip_prefix('{') else {
                return bad(
                    self,
                    format!("a reference is `{{word}}` parts apart by separators, not `{text}`"),
                );
            };
            let Some(close) = after.find('}') else {
                return bad(self, "a `{` is not closed".into());
            };
            let word = &after[..close];
            let Some(part) = PARTS.iter().find(|p| **p == word) else {
                self.error(
                    Code::UnknownWord,
                    format!("a reference is made of order_id, branch and symbol, not `{word}`"),
                    span,
                    "here",
                );
                return None;
            };
            if parts.contains(part) {
                return bad(self, format!("`{{{word}}}` is in the reference twice"));
            }
            parts.push(part);
            rest = &after[close + 1..];
            if rest.is_empty() {
                break;
            }
            match rest.find('{') {
                None => return bad(self, format!("a reference ends with a part, not `{rest}`")),
                Some(0) => return bad(self, "two parts need a separator between them".into()),
                Some(end) => {
                    let separator = &rest[..end];
                    if separator.chars().count() != 1 || separator.chars().any(char::is_control) {
                        return bad(
                            self,
                            format!(
                                "a reference's separator is one character, not a control character: not {separator:?}"
                            ),
                        );
                    }
                    separators.push(separator.to_string());
                    rest = &rest[end..];
                }
            }
        }
        if !parts.contains(&"order_id") {
            return bad(self, "a reference holds `{order_id}`".into());
        }
        Some((parts, separators))
    }
}

/// The keywords and alternative tokens of C++, up to C++26, which no namespace is named.
pub(crate) const CPP_KEYWORDS: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "class",
    "co_await",
    "co_return",
    "co_yield",
    "compl",
    "concept",
    "const",
    "const_cast",
    "consteval",
    "constexpr",
    "constinit",
    "continue",
    "contract_assert",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
];

/// A lowercase letter, then lowercase letters, digits and `_`.
pub fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The known word nearest to `word`, if it is near enough to be a misspelling.
pub fn nearest<'a>(word: &str, known: &[&'a str]) -> Option<&'a str> {
    known
        .iter()
        .map(|k| (distance(word, k), *k))
        .filter(|(d, k)| *d <= 2.max(k.len() / 4))
        .min_by_key(|(d, _)| *d)
        .map(|(_, k)| k)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(row[j + 1] + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The made-up broker of `tests/specs/sample.toml`, valid.
    pub const SAMPLE: &str = include_str!("../../tests/specs/sample.toml");

    pub fn read_text(text: &str) -> Result<Spec, Vec<Diag>> {
        let root = crate::toml::parse(text).map_err(|d| vec![d])?;
        read(&root, text)
    }

    /// The codes of the diagnostics `text` gives.
    pub fn codes(text: &str) -> Vec<Code> {
        match read_text(text) {
            Ok(_) => vec![],
            Err(diags) => diags.iter().map(|d| d.code).collect(),
        }
    }

    /// The sample with `from` replaced by `to`, which must occur once.
    pub fn sample_with(from: &str, to: &str) -> String {
        assert_eq!(SAMPLE.matches(from).count(), 1, "{from}");
        SAMPLE.replace(from, to)
    }

    /// The sample without one section, its subsections included.
    pub fn without_section(name: &str) -> String {
        let mut out = String::new();
        let mut skip = false;
        for line in SAMPLE.lines() {
            if line.starts_with('[') {
                skip = line == format!("[{name}]") || line.starts_with(&format!("[{name}."));
            }
            if !skip {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }

    #[test]
    fn the_sample_reads() {
        let spec = read_text(SAMPLE).unwrap();
        assert_eq!(spec.name, "sample");
        assert_eq!(spec.calls.len(), 9);
        assert_eq!(spec.reference.parts, ["branch", "symbol", "order_id"]);
        assert_eq!(spec.environments, ["real", "demo"]);
    }

    #[test]
    fn the_name_is_a_cpp_namespace() {
        for bad in ["", "Sample", "class", "and", "a__b", "std", "std2", "posix"] {
            let text = sample_with("name = \"sample\"", &format!("name = \"{bad}\""));
            assert_eq!(codes(&text), [Code::BadValue], "{bad}");
        }
        assert!(codes(&sample_with("name = \"sample\"", "name = \"kis_2\"")).is_empty());
    }

    #[test]
    fn a_misspelt_key_is_named() {
        let d = read_text(&sample_with("[holdings]", "[holdngs]")).unwrap_err();
        assert_eq!(d[0].code, Code::UnknownKey);
        assert_eq!(d[0].notes, ["did you mean `holdings`?"]);
    }

    #[test]
    fn a_reference_splits_back() {
        for (text, ok) in [
            ("{order_id}", true),
            ("{branch}:{order_id}", true),
            ("{order_id}{branch}", false),
            ("{branch}:{branch}", false),
            ("{branch}", false),
            ("x{order_id}", false),
            ("{order_id}:", false),
            ("{branch}aa{symbol}:{order_id}", false),
            ("{branch}\\u0000{symbol}:{order_id}", false),
            ("{branch}\\t{symbol}:{order_id}", false),
        ] {
            let mut spec = sample_with(
                "reference = \"{branch}:{symbol}:{order_id}\"",
                &format!("reference = \"{text}\""),
            );
            if !text.contains("{branch}") {
                spec = spec.replace("org_no = \"{branch}\", ", "");
            }
            assert_eq!(read_text(&spec).is_ok(), ok, "{text}");
        }
    }
}
