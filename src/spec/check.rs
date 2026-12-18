//! The checks across sections, once every section reads.

use super::calls::{Call, PathPiece, SIDES};
use super::outcomes::may_overlap;
use super::tables::{kind_words, reply_kind, required};
use super::template::{Absent, Name, Template};
use super::{Op, Spec};
use crate::diag::{Code, Diag, Span};

pub(super) fn check(spec: &Spec, anchor: Span, prefix: &str, diags: &mut Vec<Diag>) {
    let mut err =
        |code: Code, message: String, span: Span, label: &str| diags.push(Diag::new(code, message, span, label));
    let mut seen = vec![];
    let section = |name: &str| format!("[{prefix}{name}]");
    for h in &spec.headers {
        for case in &h.value.cases {
            placeholders(spec, None, "every call", &case.value, &mut err);
            environment(spec, case.env, case.span, &mut err);
        }
    }
    for call in spec.token.iter().chain(&spec.calls) {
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
        words(spec, call, &mut seen, &mut err);
        tables(spec, call, &mut seen, &mut err);
        if call.op.is_some_and(Op::is_order) {
            bindings(spec, call, &mut err);
            outcomes(spec, call, &mut err);
        }
    }
    for t in &spec.values {
        if !seen.contains(&t.field) {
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
        return matches!(name, Login(_) | Option(_)) || (headers && *name == Token);
    };
    match name {
        Login(_) | Option(_) | Token => true,
        Symbol => matches!(op, Op::Quote | Op::Bars | Op::Instrument | Op::Place | Op::Cancel),
        Interval | Count | Before | Adjusted => op == Op::Bars,
        Currency => op == Op::BuyingPower,
        Side | OrderType | TimeInForce | Venue | Price => op.is_order(),
        Quantity => op == Op::Place,
        OrderId => op == Op::Cancel,
        Branch => op == Op::Cancel && spec.reference.parts.contains(&"branch"),
        From | To => op == Op::OrderHistory,
    }
}

/// `call` is the section, or "every call" for `[headers]`.
fn placeholders(spec: &Spec, op: Option<Op>, call: &str, t: &Template, err: &mut Err) {
    let headers = call == "every call";
    for ph in t.placeholders() {
        if !binds(spec, &ph.name, op, headers) {
            let why = match ph.name {
                Name::Quantity if op == Some(Op::Cancel) => ": a cancel is for the whole remainder, never a quantity",
                _ => "",
            };
            err(
                Code::UnboundPlaceholder,
                format!("{call} has no value for `{{{}}}`{why}", ph.text),
                ph.span,
                "not bound here",
            );
            continue;
        }
        let may_be_absent = match &ph.name {
            Name::Price | Name::Before => true,
            Name::Login(f) => match spec.login.iter().find(|l| &l.name == f) {
                Some(l) => l.optional && l.default.is_none(),
                None => {
                    err(
                        Code::UnknownName,
                        format!("[login] has no field `{f}`"),
                        ph.span,
                        "no such field",
                    );
                    continue;
                }
            },
            Name::Option(o) => match spec.options.iter().find(|d| &d.name == o) {
                Some(d) => !d.required && d.default.is_none(),
                None => {
                    err(
                        Code::UnknownName,
                        format!("[options] has no `{o}`"),
                        ph.span,
                        "no such option",
                    );
                    continue;
                }
            },
            Name::Token if spec.token.is_none() => {
                err(
                    Code::UnknownName,
                    "`{token}` needs [token], the call that gets it".into(),
                    ph.span,
                    "no token",
                );
                continue;
            }
            _ => false,
        };
        if may_be_absent && ph.absent == Absent::Required {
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
fn words(spec: &Spec, call: &Call, seen: &mut Vec<String>, err: &mut Err) {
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
        for part in &spec.reference.parts {
            if !read(part) {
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
        if let Some(kind) = reply_kind(m.word) {
            table_words(spec, &m.key, kind, seen, err);
        }
    }
}

/// Each environment and side an order call can send.
fn variants(spec: &Spec) -> Vec<(&'static str, &'static str)> {
    spec.environments
        .iter()
        .flat_map(|e| SIDES.iter().map(move |s| (*e, *s)))
        .collect()
}

fn variant_name(spec: &Spec, env: &str, side: &str) -> String {
    if spec.environments.len() > 1 {
        format!("{side} orders on {env}")
    } else {
        format!("{side} orders")
    }
}

/// Place sends the quantity and, for a limit order, the price; cancel sends every part of the reference.
fn bindings(spec: &Spec, call: &Call, err: &mut Err) {
    let mut needed: Vec<(Name, &str, &str)> = vec![];
    if call.op == Some(Op::Place) {
        needed.push((Name::Quantity, "quantity", "the order would not carry its quantity"));
        if limit_orders(spec, call) {
            needed.push((Name::Price, "price", "a limit order would not carry its price"));
        }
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
    let all = variants(spec);
    for (name, text, why) in needed {
        let missing: Vec<String> = all
            .iter()
            .filter(|(env, side)| {
                !call
                    .sent(env, Some(side))
                    .iter()
                    .any(|(_, t)| t.placeholders().any(|p| p.name == name))
            })
            .map(|(env, side)| variant_name(spec, env, side))
            .collect();
        if missing.is_empty() {
            continue;
        }
        let when = if missing.len() == all.len() {
            String::new()
        } else {
            format!(" for {}", missing.join(", "))
        };
        err(
            Code::MissingBinding,
            format!("{} sends no `{{{text}}}`{when}: {why}", call.section),
            call.span,
            "this call",
        );
    }
}

/// Whether a placement can send a limit order: its order type's table has the word, or it has no table.
fn limit_orders(spec: &Spec, call: &Call) -> bool {
    let mut carriers = call
        .request
        .iter()
        .chain(&call.headers)
        .filter(|f| {
            f.value
                .values()
                .any(|t| t.placeholders().any(|p| p.name == Name::OrderType))
        })
        .peekable();
    if carriers.peek().is_none() {
        return true;
    }
    carriers.any(|f| match spec.values.iter().find(|t| t.field == f.name) {
        Some(table) => table.entries.iter().any(|(_, w, _)| w == "limit"),
        None => true,
    })
}

/// The tables a call sends through hold words of their kind; side, order type and time in force go through one table
/// each, so the orders a call accepts are clear.
fn tables(spec: &Spec, call: &Call, seen: &mut Vec<String>, err: &mut Err) {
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
                Some(t) => t.entries.iter().map(|(_, w, _)| w.as_str()).collect(),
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

/// The words of `field`'s value table, if it has one, are words of `kind`.
fn table_words(spec: &Spec, field: &str, kind: &str, seen: &mut Vec<String>, err: &mut Err) {
    let Some(table) = spec.values.iter().find(|t| t.field == field) else {
        return;
    };
    if seen.iter().any(|s| s == field) {
        return;
    }
    seen.push(field.to_string());
    let words = kind_words(kind);
    for (code, word, span) in &table.entries {
        if !words.contains(&word.as_str()) {
            err(
                Code::UnknownWord,
                format!(
                    "`{code}` reads as `{word}`, which is not a {kind}: {}",
                    words.join(", ")
                ),
                *span,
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
        if may_overlap(ok, &r.pred, &field_of) {
            err(
                Code::OverlappingOutcomes,
                format!(
                    "refusal `{}` of {} can match a reply that `ok` reads as a success: state a status or a field value that keeps them apart",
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
    use crate::spec::tests::{codes, read_text, sample_with, without_section};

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
        let market_only = sample_with("LMT = \"limit\", ", "");
        let market_only = market_only.replace("price = \"{price?}\"", "price = \"0\"");
        assert!(codes(&market_only).is_empty());
        let one_side = sample_with("qty = \"{quantity}\"", "qty = { buy = \"{quantity}\", sell = \"1\" }");
        let d = read_text(&one_side).unwrap_err();
        assert_eq!(
            d[0].message,
            "[place] sends no `{quantity}` for sell orders on real, sell orders on demo: the order would not carry its quantity"
        );
    }

    #[test]
    fn cancel_names_the_order() {
        let text = sample_with("org_no = \"{branch}\"", "org_no = \"001\"");
        assert_eq!(codes(&text), [Code::MissingBinding]);
    }

    #[test]
    fn a_call_sends_only_what_it_has() {
        assert_eq!(
            codes(&sample_with(
                "request = { code = \"{symbol}\" }",
                "request = { code = \"{quantity}\" }"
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
    fn order_words_go_through_one_table() {
        let text = sample_with(
            "ord_type = \"{order_type}\"",
            "ord_type = \"{order_type}\", kind = \"{order_type}\"",
        );
        assert_eq!(codes(&text), [Code::TwoTables]);
    }
}
