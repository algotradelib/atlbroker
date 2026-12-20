//! The checks across sections, once every section reads.

use super::calls::{Body, Call, PathPiece, SIDES};
use super::outcomes::may_overlap;
use super::tables::{kind_words, of_kind, reply_kind, required};
use super::template::{Absent, Name, Template};
use super::{Op, Spec};
use crate::diag::{Code, Diag, Span};

pub(super) fn check(spec: &Spec, anchor: Span, prefix: &str, diags: &mut Vec<Diag>) {
    // A case shares its call's keys: what they get wrong is reported once.
    let mut err = |code: Code, message: String, span: Span, label: &str| {
        if !diags
            .iter()
            .any(|d| d.code == code && d.span == span && d.message == message)
        {
            diags.push(Diag::new(code, message, span, label));
        }
    };
    // The tables used, each with the kinds of words it was checked for.
    let mut seen: Vec<(String, &str)> = vec![];
    let section = |name: &str| format!("[{prefix}{name}]");
    for h in &spec.headers {
        for case in &h.value.cases {
            placeholders(spec, None, "every call", &case.value, &mut err);
            environment(spec, case.env, case.span, &mut err);
        }
    }
    if let Some(signing) = &spec.signing {
        for t in std::iter::once(&signing.key).chain(&signing.access) {
            placeholders(spec, None, "[signing]", t, &mut err);
        }
    }
    if let Some(p) = spec.envelope.rate_limited.iter().find(|p| p.pace)
        && spec.hosts.iter().all(|h| h.budget.is_none())
    {
        err(
            Code::MissingKey,
            "`pace` holds a host's budget, and no host in [hosts] has one".into(),
            p.span,
            "here",
        );
    }
    if let Some(p) = spec.envelope.rate_limited.iter().find(|p| p.stated)
        && spec.envelope.message.is_none()
    {
        err(
            Code::MissingKey,
            "`stated = \"message\"` reads [response] message, which the spec does not give".into(),
            p.span,
            "here",
        );
    }
    let calendar = spec.calendar.iter().flat_map(|c| &c.call);
    let cases = spec.calls.iter().chain(calendar.clone()).flat_map(|c| &c.cases);
    let before = spec.calls.iter().flat_map(|c| c.before.iter().map(|b| &b.call));
    if let Some(span) = spec.calendar.as_ref().and_then(|c| c.demo) {
        environment(spec, Some("demo"), span, &mut err);
    }
    for call in spec
        .token
        .iter()
        .chain(&spec.calls)
        .chain(calendar)
        .chain(cases)
        .chain(before)
    {
        if let Some(span) = call.checks.on_tick
            && spec.market.price_rule.is_none()
        {
            err(
                Code::MissingKey,
                "`on_tick` checks the price on [market] price_rule, which the spec does not give".into(),
                span,
                "here",
            );
        }
        let valid = call.skip.iter().chain(&call.keep).flat_map(|p| &p.conds).find(|c| {
            c.key == "symbol" && matches!(c.lits.as_slice(), [(None, super::outcomes::Lit::Is(k))] if k == "symbol")
        });
        if let Some(c) = valid
            && spec.market.symbol.is_none()
        {
            err(
                Code::MissingKey,
                "`symbol = \"valid\"` checks a row's symbol on [market] symbol, which the spec does not give".into(),
                c.span,
                "here",
            );
        }
        if call.incomplete.is_some() {
            continue;
        }
        environment(spec, call.when.env, call.span, &mut err);
        let signed = spec.signing.as_ref().filter(|_| !call.unsigned);
        if call.unsigned && spec.signing.is_none() {
            err(
                Code::BadValue,
                format!("{} is unsigned, but no [signing] signs a call", call.section),
                call.span,
                "here",
            );
        }
        if signed.is_some_and(|s| s.scheme == "ed25519") && call.body == Body::Json {
            err(
                Code::BadValue,
                format!(
                    "{} is signed with ed25519, which signs a query or a form body, not JSON",
                    call.section
                ),
                call.span,
                "here",
            );
        }
        let host = call.host.as_ref().map_or("rest", |(h, _)| h.as_str());
        if !spec.hosts.iter().any(|h| h.name == host) {
            let span = call.host.as_ref().map_or(call.span, |(_, s)| *s);
            err(
                Code::UnknownName,
                format!("{} goes to host `{host}`, which [hosts] does not have", call.section),
                span,
                "no such host",
            );
        }
        if let Some((name, span)) = &call.paging
            && !spec.paging.iter().any(|p| &p.name == name)
        {
            err(
                Code::UnknownName,
                format!("no [{prefix}paging.{name}]"),
                *span,
                "no such rule",
            );
        }
        for field in call.request.iter().chain(&call.headers) {
            for case in &field.value.cases {
                placeholders(spec, call.op, &call.section, &case.value, &mut err);
                environment(spec, case.env, case.span, &mut err);
            }
        }
        for rule in &call.status {
            if let Some(read) = &rule.read
                && !call.response.iter().any(|m| &m.key == read && m.word == "status")
            {
                err(
                    Code::UnknownName,
                    format!("a status rule reads `{read}`, which `response` does not read as status"),
                    rule.when.span,
                    "here",
                );
            }
        }
        if let Some(word) = &call.unique
            && word != "reference"
            && !call.response.iter().any(|m| m.word == word)
        {
            err(
                Code::UnknownName,
                format!("`unique` is `reference` or a word `response` reads, not `{word}`"),
                call.span,
                "here",
            );
        }
        for (_, field, _, span) in &call.echo {
            if !call.request.iter().any(|f| &f.name == field) {
                err(
                    Code::UnknownName,
                    format!("an echo repeats a request field, and `request` has no `{field}`"),
                    *span,
                    "no such field",
                );
            }
        }
        for case in &call.path.cases {
            environment(spec, case.env, case.span, &mut err);
            for piece in &case.value {
                if let PathPiece::Field(name, span) = piece
                    && !call.request.iter().any(|f| &f.name == name)
                {
                    err(
                        Code::UnknownName,
                        format!("the path's `{{{name}}}` is a request field, and `request` has no `{name}`"),
                        *span,
                        "no such field",
                    );
                }
            }
        }
        paths(spec, call, &mut err);
        // A read before placing reads no operation's words.
        if !call.section.contains(".before.") {
            words(spec, call, &mut seen, &mut err);
        }
        tables(spec, call, &mut seen, &mut err);
        if call.op.is_some_and(Op::is_order) {
            bindings(spec, call, &mut err);
            outcomes(spec, call, &mut err);
        }
    }
    for t in &spec.values {
        if !seen.iter().any(|(f, _)| *f == t.field) {
            err(
                Code::UnknownName,
                format!(
                    "no field sends or reads `{}` through a value table: name the table after the field",
                    t.field
                ),
                t.span,
                "an unused table",
            );
        }
    }
    for op in Op::ALL {
        if op != Op::BuyingPower && spec.call(op).is_none() {
            err(
                Code::MissingOperation,
                format!(
                    "a broker needs {}: every operation of the profile but buying_power",
                    section(op.name())
                ),
                anchor,
                "in this spec",
            );
        }
    }
}

type Err<'a> = dyn FnMut(Code, String, Span, &str) + 'a;

/// Whether a call has a value for a name; `None` for `[token]`, `headers` for the headers of every call.
fn binds(spec: &Spec, name: &Name, op: Option<Op>, headers: bool) -> bool {
    use Name::*;
    let Some(op) = op else {
        return matches!(name, Login(_) | Option(_) | Now) || (headers && *name == Token);
    };
    match name {
        Login(_) | Option(_) | Token | Now => true,
        Symbol => matches!(op, Op::Quote | Op::Bars | Op::Instrument | Op::Place | Op::Cancel),
        Interval | Count | Before | Adjusted => op == Op::Bars,
        Currency => op == Op::BuyingPower,
        Side | OrderType | TimeInForce | Venue | Price => op.is_order(),
        Quantity => op.is_order(),
        ConfirmHighValue => op == Op::Place,
        OrderId => op == Op::Cancel,
        Branch => op == Op::Cancel && spec.reference.parts.contains(&"branch"),
        From => matches!(op, Op::OrderHistory | Op::Calendar),
        To => {
            op == Op::OrderHistory || op == Op::Calendar && spec.calendar.as_ref().is_some_and(|c| c.covers.is_some())
        }
    }
}

/// `call` is the section, or "every call" for `[headers]`.
fn placeholders(spec: &Spec, op: Option<Op>, call: &str, t: &Template, err: &mut Err) {
    let headers = call == "every call";
    for ph in t.placeholders() {
        if !binds(spec, &ph.name, op, headers) {
            err(
                Code::UnboundPlaceholder,
                format!("{call} has no value for `{{{}}}`", ph.text),
                ph.span,
                "not bound here",
            );
            continue;
        }
        match &ph.name {
            Name::Login(f) if !spec.login.iter().any(|l| &l.name == f) => {
                err(
                    Code::UnknownName,
                    format!("[login] has no field `{f}`"),
                    ph.span,
                    "no such field",
                );
                continue;
            }
            Name::Option(o) if !spec.options.iter().any(|d| &d.name == o) => {
                err(
                    Code::UnknownName,
                    format!("[options] has no `{o}`"),
                    ph.span,
                    "no such option",
                );
                continue;
            }
            Name::Token if spec.token.is_none() => {
                err(
                    Code::UnknownName,
                    "`{token}` needs [token], the call that gets it".into(),
                    ph.span,
                    "no token",
                );
                continue;
            }
            _ => {}
        }
        if (ph.name == Name::Price || optional(spec, &ph.name)) && ph.absent == Absent::Required {
            err(
                Code::AbsentValue,
                format!(
                    "`{{{0}}}` may have no value: write `{{{0}?}}` to leave it out, or `{{{0} or TEXT}}`",
                    ph.text
                ),
                ph.span,
                "may be absent",
            );
        }
    }
}

/// Whether a value may be absent where a call has it, a market order's price aside.
fn optional(spec: &Spec, name: &Name) -> bool {
    match name {
        Name::Before | Name::ConfirmHighValue => true,
        Name::Login(f) => spec
            .login
            .iter()
            .any(|l| &l.name == f && l.optional && l.default.is_none()),
        Name::Option(o) => spec
            .options
            .iter()
            .any(|d| &d.name == o && !d.required && d.default.is_none()),
        _ => false,
    }
}

fn environment(spec: &Spec, env: Option<&'static str>, span: Span, err: &mut Err) {
    if let Some(env) = env
        && !spec.environments.contains(&env)
    {
        err(
            Code::UnknownName,
            format!(
                "no host serves `{env}`: the environments are {}",
                spec.environments.join(", ")
            ),
            span,
            "no such environment",
        );
    }
}

/// The words a call must read, and the parts of the order reference where one is made.
fn words(spec: &Spec, call: &Call, seen: &mut Vec<(String, &'static str)>, err: &mut Err) {
    let read = |w: &str| call.response.iter().any(|m| m.word == w);
    for any in required(call.op) {
        if !any.iter().any(|w| read(w)) {
            err(
                Code::MissingWord,
                format!("{} reads no `{}` from its reply", call.section, any.join("` or `")),
                call.span,
                "this call",
            );
        }
    }
    if matches!(call.op, Some(Op::Place | Op::WorkingOrders | Op::OrderHistory)) {
        // A placement has the symbol it sends in every order it places.
        let sends_symbol = call.op == Some(Op::Place)
            && variants(spec, call)
                .iter()
                .all(|v| carries(spec, call, &Name::Symbol, v));
        for part in &spec.reference.parts {
            if !(read(part) || *part == "symbol" && sends_symbol) {
                err(
                    Code::MissingWord,
                    format!("{} reads no `{part}`, a part of the order's reference", call.section),
                    call.span,
                    "this call",
                );
            }
        }
    }
    for m in &call.response {
        let table = spec.reply_table(call.op, &m.key);
        if let Some(kind) = reply_kind(m.word) {
            table_words(spec, &table, kind, seen, err);
        } else if m.word == "segment" {
            // A segment's table gives any text.
            seen.push((table, "segment"));
        }
    }
    let known = super::tables::words(call.op);
    for (word, text, span) in &call.constants {
        let kind = reply_kind(word);
        if !known.contains(&word.as_str()) || kind.is_some_and(|k| !of_kind(text, k)) {
            err(
                Code::UnknownWord,
                format!(
                    "`{word} = \"{text}\"` is no word {} reads with a value of its kind",
                    call.section
                ),
                *span,
                "here",
            );
        }
    }
}

/// The order types the profile places.
const PLACED: [&str; 2] = ["limit", "market"];

/// A request a call can send: its environment and, for place and cancel, a side and an order type.
/// Only a limit order has a price, and optional values are absent unless `optionals`: an absent value only leaves
/// fields out, so a variant without them is the one to check.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Variant {
    env: &'static str,
    side: Option<&'static str>,
    order_type: Option<&'static str>,
    optionals: bool,
}

impl Variant {
    fn lacks(&self, spec: &Spec, name: &Name) -> bool {
        match name {
            Name::Price => self.order_type != Some("limit"),
            _ => !self.optionals && optional(spec, name),
        }
    }
}

fn variants(spec: &Spec, call: &Call) -> Vec<Variant> {
    let mut out = vec![];
    for &env in &spec.environments {
        let one = |side, order_type| Variant {
            env,
            side,
            order_type,
            optionals: false,
        };
        if !call.op.is_some_and(Op::is_order) {
            out.push(one(None, None));
            continue;
        }
        for &side in SIDES {
            let types = order_types(spec, call, env, side);
            if types.is_empty() {
                out.push(one(Some(side), None));
            }
            for order_type in types {
                out.push(one(Some(side), Some(order_type)));
            }
        }
    }
    out
}

/// The order types a call sends for an environment and a side: those the table of each field sending `{order_type}`
/// there has, all of them where none does.
fn order_types(spec: &Spec, call: &Call, env: &str, side: &str) -> Vec<&'static str> {
    let mut out = PLACED.to_vec();
    for (f, t) in call.sent(env, Some(side), None) {
        if t.placeholders().any(|p| p.name == Name::OrderType)
            && let Some(table) = spec.values.iter().find(|v| v.field == f.name)
        {
            let sent = table.sent();
            out.retain(|w| {
                sent.iter()
                    .any(|s| s == w || s.strip_prefix(w).is_some_and(|l| l.starts_with(' ')))
            });
        }
    }
    out
}

/// A template is sent unless a `?` placeholder in it lacks its value.
fn survives(spec: &Spec, t: &Template, v: &Variant) -> bool {
    t.placeholders()
        .all(|p| p.absent != Absent::Omit || !v.lacks(spec, &p.name))
}

fn carries(spec: &Spec, call: &Call, name: &Name, v: &Variant) -> bool {
    call.sent(v.env, v.side, v.order_type)
        .iter()
        .any(|(_, t)| survives(spec, t, v) && t.placeholders().any(|p| p.name == *name))
}

/// `some` of `all` by what sets them apart, such as " for sell orders on demo"; empty when they are all.
fn describe(call: &Call, all: &[Variant], some: &[Variant]) -> String {
    if some.len() == all.len() {
        return String::new();
    }
    // A part is left out when changing it alone keeps every variant of `some` in `some`.
    let open = |same: &dyn Fn(&Variant, &Variant) -> bool| {
        some.iter().any(|v| all.iter().any(|w| same(v, w) && !some.contains(w)))
    };
    let mut env = open(&|v, w| v.side == w.side && v.order_type == w.order_type);
    let mut side = open(&|v, w| v.env == w.env && v.order_type == w.order_type);
    let mut order_type = open(&|v, w| v.env == w.env && v.side == w.side);
    if !(env || side || order_type) {
        (env, side, order_type) = (true, true, true);
    }
    let order = call.op.is_some_and(Op::is_order);
    let mut items: Vec<String> = vec![];
    for v in some {
        let item = if order {
            let mut words: Vec<&str> = vec![];
            if order_type {
                words.extend(v.order_type);
            }
            if side {
                words.extend(v.side);
            }
            words.push("orders");
            if env {
                words.extend(["on", v.env]);
            }
            words.join(" ")
        } else {
            v.env.to_string()
        };
        if !items.contains(&item) {
            items.push(item);
        }
    }
    format!("{}{}", if order { " for " } else { " on " }, items.join(", "))
}

/// A call has a path in each variant, and a value for each field of the path, never left out.
fn paths(spec: &Spec, call: &Call, err: &mut Err) {
    let all = variants(spec, call);
    let missing: Vec<Variant> = all
        .iter()
        .filter(|v| call.path.pick(v.env, v.side, v.order_type).is_none())
        .copied()
        .collect();
    if !missing.is_empty() {
        err(
            Code::MissingBinding,
            format!("{} has no path{}", call.section, describe(call, &all, &missing)),
            call.span,
            "this call",
        );
    }
    let mut seen: Vec<&str> = vec![];
    for case in &call.path.cases {
        for piece in &case.value {
            let PathPiece::Field(name, span) = piece else {
                continue;
            };
            let Some(f) = call.request.iter().find(|f| &f.name == name) else {
                continue;
            };
            if seen.contains(&name.as_str()) {
                continue;
            }
            seen.push(name);
            let has = |v: &&Variant| {
                call.path
                    .pick(v.env, v.side, v.order_type)
                    .is_some_and(|p| p.iter().any(|x| matches!(x, PathPiece::Field(n, _) if n == name)))
            };
            let used: Vec<Variant> = all.iter().filter(has).copied().collect();
            let missing: Vec<Variant> = used
                .iter()
                .filter(|v| {
                    !f.value
                        .pick(v.env, v.side, v.order_type)
                        .is_some_and(|t| survives(spec, t, v))
                })
                .copied()
                .collect();
            if !missing.is_empty() {
                err(
                    Code::MissingBinding,
                    format!(
                        "the path's `{{{name}}}` may have no value{}: a path leaves no field out",
                        describe(call, &used, &missing)
                    ),
                    *span,
                    "no value",
                );
            }
        }
    }
}

/// Place sends the quantity and, for a limit order, the price; cancel sends every part of the reference.
fn bindings(spec: &Spec, call: &Call, err: &mut Err) {
    let all = variants(spec, call);
    let mut needed: Vec<(Name, &str, &str)> = vec![];
    if call.op == Some(Op::Place) {
        needed.push((Name::Quantity, "quantity", "the order would not carry its quantity"));
        needed.push((Name::Price, "price", "a limit order would not carry its price"));
    } else {
        for part in &spec.reference.parts {
            let name = match *part {
                "branch" => Name::Branch,
                "symbol" => Name::Symbol,
                _ => Name::OrderId,
            };
            needed.push((name, part, "the cancel would not name the order"));
        }
    }
    // A price is needed in limit orders, named by environment and side.
    let limit: Vec<Variant> = all.iter().filter(|v| v.order_type == Some("limit")).copied().collect();
    let mut sides: Vec<Variant> = vec![];
    for v in &all {
        let as_limit = Variant {
            order_type: Some("limit"),
            ..*v
        };
        if !sides.contains(&as_limit) {
            sides.push(as_limit);
        }
    }
    for (name, text, why) in needed {
        let (required, among) = if name == Name::Price {
            (&limit, &sides)
        } else {
            (&all, &all)
        };
        let missing: Vec<Variant> = required
            .iter()
            .filter(|v| !carries(spec, call, &name, v))
            .copied()
            .collect();
        if missing.is_empty() {
            continue;
        }
        let mut when = describe(call, among, &missing);
        let present = |v: &Variant| Variant { optionals: true, ..*v };
        if missing.iter().all(|v| carries(spec, call, &name, &present(v))) {
            let mut left_out: Vec<String> = vec![];
            for v in &missing {
                for (_, t) in call.sent(v.env, v.side, v.order_type) {
                    if !t.placeholders().any(|p| p.name == name) {
                        continue;
                    }
                    for p in t.placeholders() {
                        let text = format!("`{{{}}}`", p.text);
                        if p.absent == Absent::Omit
                            && p.name != Name::Price
                            && v.lacks(spec, &p.name)
                            && !left_out.contains(&text)
                        {
                            left_out.push(text);
                        }
                    }
                }
            }
            when.push_str(&format!(" when {} has no value", left_out.join(" or ")));
        }
        err(
            Code::MissingBinding,
            format!("{} sends no `{{{text}}}`{when}: {why}", call.section),
            call.span,
            "this call",
        );
    }
}

/// The tables a call sends through hold words of their kind; side, order type and time in force go through one table
/// each, so the orders a call accepts are clear.
fn tables(spec: &Spec, call: &Call, seen: &mut Vec<(String, &'static str)>, err: &mut Err) {
    let kinds = [
        Name::Side,
        Name::OrderType,
        Name::TimeInForce,
        Name::Venue,
        Name::Interval,
        Name::Adjusted,
    ];
    for kind_name in kinds {
        let kind = kind_name.table_kind().unwrap_or_default();
        let mut first: Option<(&str, Vec<&str>)> = None;
        for f in call.request.iter().chain(&call.headers) {
            let Some(ph) = f
                .value
                .values()
                .flat_map(|t| t.placeholders())
                .find(|p| p.name == kind_name)
            else {
                continue;
            };
            table_words(spec, &f.name, kind, seen, err);
            let mut words: Vec<&str> = match spec.values.iter().find(|t| t.field == f.name) {
                Some(t) => t.sent(),
                None => kind_words(kind).to_vec(),
            };
            words.sort_unstable();
            words.dedup();
            match &first {
                None => first = Some((&f.name, words)),
                Some((other, before))
                    if *before != words && matches!(kind_name, Name::Side | Name::OrderType | Name::TimeInForce) =>
                {
                    err(
                        Code::TwoTables,
                        format!(
                            "{} sends `{{{}}}` in `{other}` and in `{}` through tables of different words: the orders it accepts would depend on which one is read",
                            call.section, ph.text, f.name
                        ),
                        f.span,
                        "a second table",
                    )
                }
                _ => {}
            }
        }
    }
}

/// The words of `field`'s value table, if it has one, are words of `kind`, at each use of another kind.
fn table_words(spec: &Spec, field: &str, kind: &'static str, seen: &mut Vec<(String, &'static str)>, err: &mut Err) {
    let Some(table) = spec.values.iter().find(|t| t.field == field) else {
        return;
    };
    if seen.iter().any(|(f, k)| f == field && *k == kind) {
        return;
    }
    seen.push((field.to_string(), kind));
    let words = kind_words(kind);
    for (code, word, span) in table.words() {
        if !of_kind(word, kind) {
            err(
                Code::UnknownWord,
                format!(
                    "`{code}` reads as `{word}`, which is not a {kind}: {}",
                    words.join(", ")
                ),
                span,
                "here",
            );
        }
    }
}

/// No reply is both a success and a refusal.
fn outcomes(spec: &Spec, call: &Call, err: &mut Err) {
    let Some(ok) = call.ok.as_ref().or(spec.envelope.ok.as_ref()) else {
        return;
    };
    let envelope = &spec.envelope;
    for r in &call.refused {
        for c in &r.pred.conds {
            let (key, named) = match c.key.as_str() {
                "code" => ("code", &envelope.code),
                "message" => ("message", &envelope.message),
                _ => continue,
            };
            if named.is_none() {
                err(
                    Code::UnknownName,
                    format!("`{key}` is the field [response] names as `{key}`, and it names none"),
                    c.span,
                    "here",
                );
            }
        }
        let field_of = |key: &str| match key {
            "code" => envelope.code.as_ref().map_or(key.to_string(), |(p, _)| p.clone()),
            "message" => envelope.message.as_ref().map_or(key.to_string(), |(p, _)| p.clone()),
            _ => key.to_string(),
        };
        // A throttling code is never a success, and a success is read before any refusal.
        let throttled = r.category.as_deref() == Some("rate limit");
        let envs: Vec<&str> = spec
            .environments
            .iter()
            .copied()
            .filter(|env| !throttled && may_overlap(ok, &r.pred, env, &field_of))
            .collect();
        if !envs.is_empty() {
            let on = if envs.len() < spec.environments.len() {
                format!(" on {}", envs.join(", "))
            } else {
                String::new()
            };
            err(
                Code::OverlappingOutcomes,
                format!(
                    "refusal `{}` of {} can match a reply that `ok` reads as a success{on}: state a status or a field value that keeps them apart",
                    r.name, call.section
                ),
                r.span,
                "this refusal",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::diag::Code;
    use crate::spec::tests::{SAMPLE, codes, in_api, read_text, sample_with, without_section};

    #[test]
    fn rows_refusals_and_pages_are_checked() {
        let throttled = "gateway = { status = 403 }\nslow = { status = 200, code = [\"E9\"], as = \"rate limit\" }\n";
        assert!(
            codes(&sample_with(
                "gateway = { status = 403 }\n\n[cancel]",
                &format!("{throttled}\n[cancel]")
            ))
            .is_empty()
        );
        let waiting = "declined = { status = 400, code = [\"E1001\"], wait = 1 }";
        assert_eq!(
            codes(&sample_with("declined = { status = 400, code = [\"E1001\"] }", waiting)),
            [Code::BadValue]
        );
        let unique = "paging = \"cursor\"\nunique = \"symbl\"\n";
        assert_eq!(
            codes(&sample_with("paging = \"cursor\"\n", unique)),
            [Code::UnknownName]
        );
        let counted = "[paging.cursor]\nrequest = { page = { first = \"1\", next = \"+1\" } }\n";
        let counted = sample_with(
            "[paging.cursor]\nmore = { \"data.more\" = [\"Y\"] }\nlast = { \"data.more\" = [\"N\"] }\ncarry = { cursor = \"data.next\" }\n",
            counted,
        );
        assert!(codes(&counted).contains(&Code::MissingKey));
        let is = "paging = \"cursor\"\nskip = { is = \"filled\" }\n";
        assert!(codes(&sample_with("paging = \"cursor\"\n", is)).contains(&Code::UnknownKey));
    }

    #[test]
    fn every_operation_is_there() {
        assert_eq!(codes(&without_section("instrument")), [Code::MissingOperation]);
        assert!(codes(&without_section("buying_power")).is_empty());
    }

    #[test]
    fn place_sends_quantity_and_price() {
        assert_eq!(
            codes(&sample_with("qty = \"{quantity}\"", "qty = \"1\"")),
            [Code::MissingBinding]
        );
        assert_eq!(
            codes(&sample_with("price = \"{price?}\"", "price = \"0\"")),
            [Code::MissingBinding]
        );
        let other_only = sample_with("LMT = \"limit\", MKT = \"market\"", "SL = \"stop limit\"");
        assert_eq!(
            codes(&other_only.replace("qty = \"{quantity}\"", "qty = \"1\"")),
            [Code::MissingBinding]
        );
        let market_only = sample_with("LMT = \"limit\", ", "");
        let market_only = market_only.replace("price = \"{price?}\"", "price = \"0\"");
        assert!(codes(&market_only).is_empty());
        let one_side = sample_with("qty = \"{quantity}\"", "qty = { buy = \"{quantity}\", sell = \"1\" }");
        let d = read_text(&one_side).unwrap_err();
        assert_eq!(
            d[0].message,
            "[place] sends no `{quantity}` for sell orders: the order would not carry its quantity"
        );
    }

    #[test]
    fn cancel_names_the_order() {
        let text = sample_with("org_no = \"{branch}\"", "org_no = \"001\"");
        assert_eq!(codes(&text), [Code::MissingBinding]);
    }

    #[test]
    fn a_binding_counts_only_where_its_field_is_sent() {
        let text = sample_with("qty = \"{quantity}\"", "qty = \"{quantity}{price?}\"");
        let d = read_text(&text).unwrap_err();
        assert_eq!(
            d[0].message,
            "[place] sends no `{quantity}` for market orders: the order would not carry its quantity"
        );
        let text = sample_with("org_no = \"{branch}\"", "org_no = \"{branch}{price?}\"");
        assert_eq!(codes(&text), [Code::MissingBinding]);
        let text = sample_with(
            "account = { type = \"string\", required = true }",
            "account = { type = \"string\", required = true }\nsuffix = { type = \"string\" }",
        );
        let text = in_api(&text.replace("price = \"{price?}\"", "price = \"{price?}{option.suffix?}\""));
        let d = read_text(&text).unwrap_err();
        assert_eq!(
            d[0].message,
            "[api.place] sends no `{price}` when `{option.suffix}` has no value: a limit order would not carry its price"
        );
    }

    #[test]
    fn a_market_only_table_on_one_side_leaves_the_other_limit() {
        let text = sample_with("LMT = \"limit\", ", "");
        let text = text.replace(
            "ord_type = \"{order_type}\"",
            "ord_type = { buy = \"{order_type}\", sell = \"LMT\" }",
        );
        let text = text.replace(", price = \"{price?}\"", "");
        let d = read_text(&text).unwrap_err();
        assert_eq!(
            d[0].message,
            "[place] sends no `{price}` for sell orders: a limit order would not carry its price"
        );
    }

    #[test]
    fn a_path_is_there_for_every_order() {
        let text = sample_with(
            "path = \"/v1/orders/{ord_no}\"",
            "path = { real = { buy = \"/v1/orders/{ord_no}\" } }",
        );
        let d = read_text(&text).unwrap_err();
        assert_eq!(d[0].code, Code::MissingBinding);
        assert_eq!(
            d[0].message,
            "[cancel] has no path for sell orders on real, buy orders on demo, sell orders on demo"
        );
        let text = sample_with("ord_no = \"{order_id}\"", "ord_no = { real = \"{order_id}\" }");
        let d = read_text(&text).unwrap_err();
        assert_eq!(
            d[0].message,
            "the path's `{ord_no}` may have no value for orders on demo: a path leaves no field out"
        );
    }

    #[test]
    fn a_call_sends_only_what_it_has() {
        assert_eq!(
            codes(&sample_with(
                "request = { code = \"{symbol}\" }",
                "request = { code = \"{order_id}\" }"
            )),
            [Code::UnboundPlaceholder]
        );
        assert_eq!(
            codes(&sample_with("price = \"{price?}\"", "price = \"{price}\"")),
            [Code::AbsentValue]
        );
        assert_eq!(
            codes(&sample_with("\"{login.key}\"", "\"{login.kye}\"")),
            [Code::UnknownName]
        );
    }

    #[test]
    fn a_placement_may_take_the_symbol_from_its_request() {
        let text = sample_with(
            "reference = \"{branch}:{symbol}:{order_id}\"",
            "reference = \"{symbol}:{order_id}\"",
        )
        .replace("org_no = \"{branch}\", ", "");
        assert!(codes(&text).is_empty());
        let text = sample_with(
            "ord_no = \"order_id\", org_no = \"branch\" }",
            "ord_no = \"order_id\" }",
        );
        assert_eq!(codes(&text), [Code::MissingWord]);
        let text = SAMPLE.replacen("org_no = \"branch\", code", "code", 1);
        assert_eq!(codes(&text), [Code::MissingWord]);
        let borrowed = sample_with(
            "reference = \"{branch}:{symbol}:{order_id}\"",
            "reference = \"{symbol}:{order_id}\"",
        )
        .replace("org_no = \"{branch}\", ", "");
        for code in [
            "code = { buy = \"{symbol}\", sell = \"FIXED\" }",
            "code = \"{symbol}{price?}\"",
        ] {
            let text = borrowed.replace("code = \"{symbol}\", side", &format!("{code}, side"));
            assert_ne!(text, borrowed);
            assert!(codes(&text).contains(&Code::MissingWord), "{code}");
        }
    }

    #[test]
    fn order_words_go_through_one_table() {
        let text = sample_with(
            "ord_type = \"{order_type}\"",
            "ord_type = \"{order_type}\", kind = \"{order_type}\"",
        );
        assert_eq!(codes(&text), [Code::TwoTables]);
    }

    #[test]
    fn a_path_and_a_body_send_the_same_words_in_their_own_codes() {
        let text = sample_with(
            "path = \"/v1/orders\"\nheaders",
            "path = \"/v1/orders/{kind}\"\nheaders",
        )
        .replace(
            "ord_type = \"{order_type}\", ",
            "ord_type = \"{order_type}\", kind = \"{order_type}\", ",
        )
        .replace(
            "[values]\n",
            "[values]\nkind = { \"00\" = \"limit\", \"01\" = \"market\" }\n",
        );
        assert!(codes(&text).is_empty());
        let text = text.replace(", \"01\" = \"market\" }", " }");
        assert_eq!(codes(&text), [Code::TwoTables]);
    }

    #[test]
    fn a_table_is_checked_at_each_use() {
        let text = sample_with("unit = \"{interval}\"", "wire = \"{interval}\"")
            .replace("unit = { \"1\"", "wire = { \"1\"")
            .replace("ord_type = \"{order_type}\", ", "wire = \"{order_type}\", ");
        assert_eq!(codes(&text), [Code::UnknownWord, Code::UnknownWord]);
    }
}
