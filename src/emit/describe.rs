//! The spec as the engine reads it: `described()`, a C++ function that builds an `engine::Spec`.

use super::{Out, lit};
use crate::spec::{
    Absent, Body, Calendar, Call, Cond, Edge, Field, Form, Format, Lit, Method, Name, Op, PathPiece, Piece, Pred,
    PriceRule, Spec, Template, Varied,
};

pub(super) fn spec(o: &mut Out, spec: &Spec) {
    o.line("/** @brief The spec, as the engine reads it. */");
    o.open("inline const engine::Spec& described() {");
    o.open("static const engine::Spec spec = [] {");
    o.line("engine::Spec s;");
    o.line(&format!("s.name_ = {};", lit(&spec.name)));
    let m = &spec.market;
    o.line(&format!("s.country_ = atl::Country::{};", m.country));
    let venue = if m.venue == "unspecified" {
        "UNSPECIFIED"
    } else {
        &m.venue
    };
    o.line(&format!("s.venue_ = atl::Venue::{venue};"));
    o.line(&format!("s.currency_ = {};", lit(&m.currency)));
    if let Some(shape) = &m.symbol {
        o.line(&format!(
            "s.symbol_ = engine::Shape{{{}, {}, {}, {}, {}}};",
            lit(&shape.prefix),
            lit(&shape.suffix),
            lit(&shape.characters),
            shape.low,
            shape.high
        ));
    }
    if let Some(lot) = &m.lot {
        o.line(&format!("s.lot_ = {};", lit(lot)));
    }
    for (currency, country) in &m.countries {
        o.line(&format!("s.countries_[{}] = {};", lit(currency), lit(country)));
    }
    match &m.price_rule {
        Some(PriceRule::Krx) => o.line("s.price_rule_ = \"krx\";"),
        Some(PriceRule::UsEquity) => o.line("s.price_rule_ = \"us equity\";"),
        Some(PriceRule::Bands(bands)) => {
            let pairs: Vec<String> = bands
                .iter()
                .map(|(from, tick)| format!("{{{}, {}}}", lit(from), lit(tick)))
                .collect();
            o.line(&format!("s.bands_ = {{{}}};", pairs.join(", ")));
        }
        None => {}
    }
    for f in &spec.login {
        if let Some(n) = f.digits {
            o.line(&format!("s.digits_[{}] = {n};", lit(&f.name)));
        }
    }
    let offset = crate::spec::minutes(&m.utc_offset, true).unwrap_or(0);
    o.line(&format!("s.utc_offset_ = std::chrono::minutes({offset});"));
    if let Some(zone) = &m.time_zone {
        o.line(&format!("s.time_zone_ = {};", lit(zone)));
    }
    let intervals: Vec<String> = m
        .intervals
        .iter()
        .map(|i| format!("atl::BarInterval::{}", interval(i)))
        .collect();
    o.line(&format!("s.intervals_ = {{{}}};", intervals.join(", ")));
    let envs: Vec<String> = spec.environments.iter().map(|e| lit(e)).collect();
    o.line(&format!("s.environments_ = {{{}}};", envs.join(", ")));
    for h in &spec.hosts {
        let urls: Vec<String> = h
            .urls
            .iter()
            .map(|(env, url)| format!("{{{}, \"\", {}, \"\"}}", lit(env.unwrap_or("")), lit(url)))
            .collect();
        let budget = h.budget.map_or("std::nullopt".to_string(), |[rate, burst, reserve]| {
            format!("atl::network::RateLimitBudget{{{burst}, {rate}, {reserve}}}")
        });
        o.line(&format!(
            "s.hosts_.push_back({{{}, {{{}}}, {budget}}});",
            lit(&h.name),
            urls.join(", ")
        ));
    }
    for f in &spec.headers {
        o.line(&format!("s.headers_.push_back({});", field(f)));
    }
    let e = &spec.envelope;
    if let Some(ok) = &e.ok {
        o.line(&format!("s.ok_ = {};", pred(spec, ok)));
    }
    if let Some((path, _)) = &e.code {
        let (path, pattern) = path.split_once(' ').unwrap_or((path, ""));
        o.line(&format!("s.code_ = {};", lit(path)));
        if !pattern.is_empty() {
            o.line(&format!("s.code_pattern_ = {};", lit(pattern)));
        }
    }
    for path in &e.codes {
        let (path, pattern) = path.split_once(' ').unwrap_or((path, ""));
        o.line(&format!("s.codes_.push_back({{{}, {}}});", lit(path), lit(pattern)));
    }
    if let Some((path, _)) = &e.message {
        o.line(&format!("s.message_ = {};", lit(path)));
    }
    for p in &e.unauthorized {
        o.line(&format!("s.unauthorized_.push_back({});", pred(spec, p)));
    }
    if let Some((path, at)) = &e.retry {
        o.line(&format!("s.retry_ = {};", lit(path)));
        o.line(&format!("s.retry_at_ = {at};"));
        o.line(&format!("s.retry_unless_zero_ = {};", e.retry_unless_zero));
    }
    if e.object {
        o.line("s.object_ = true;");
    }
    for p in &e.rate_limited {
        o.line(&format!("s.rate_limited_.push_back({});", pred(spec, p)));
        o.line(&format!("s.waits_.push_back({});", p.wait.unwrap_or(0)));
        o.line(&format!("s.paces_.push_back({});", p.pace));
        o.line(&format!("s.stated_.push_back({});", p.stated));
    }
    let parts: Vec<String> = spec.reference.parts.iter().map(|p| lit(p)).collect();
    o.line(&format!("s.parts_ = {{{}}};", parts.join(", ")));
    let separators: Vec<String> = spec.reference.separators.iter().map(|p| lit(p)).collect();
    o.line(&format!("s.separators_ = {{{}}};", separators.join(", ")));
    for t in &spec.values {
        let pairs = |list: &[(String, String, crate::diag::Span)]| {
            let codes: Vec<String> = list
                .iter()
                .map(|(code, word, _)| format!("{{{}, {}}}", lit(code), lit(word)))
                .collect();
            codes.join(", ")
        };
        let omit: Vec<String> = t.omit.iter().map(|(w, _)| lit(w)).collect();
        o.line(&format!(
            "s.tables_.push_back({{{}, {{{}}}, {{{}}}, {{{}}}, {}}});",
            lit(&t.field),
            pairs(&t.entries),
            pairs(&t.read_only),
            omit.join(", "),
            t.contains
        ));
    }
    if let Some(token) = &spec.token {
        o.line("s.token_.emplace();");
        call(o, spec, token, "(*s.token_)");
    }
    if let Some(signing) = &spec.signing {
        o.line("s.signing_.emplace();");
        if signing.scheme == "jwt-hs512" {
            o.line("s.signing_->jwt_ = true;");
        }
        o.line(&format!("s.signing_->key_ = {};", template(&signing.key)));
        if let Some(access) = &signing.access {
            o.line(&format!("s.signing_->access_ = {};", template(access)));
        }
    }
    for c in &spec.calls {
        let op = c.op.expect("an operation");
        if op == Op::BuyingPower {
            o.line("s.buying_power_.emplace();");
            call(o, spec, c, "(*s.buying_power_)");
        } else {
            call(o, spec, c, &format!("s.{}_", op.name()));
            befores(o, spec, c);
        }
    }
    if let Some(k) = &spec.calendar {
        calendar(o, spec, k);
    }
    o.line("return s;");
    o.close("}();");
    o.line("return spec;");
    o.close("}");
    o.line("");
}

fn interval(word: &str) -> &'static str {
    match word {
        "1m" => "ONE_MINUTE",
        "3m" => "THREE_MINUTES",
        "5m" => "FIVE_MINUTES",
        "10m" => "TEN_MINUTES",
        "15m" => "FIFTEEN_MINUTES",
        "30m" => "THIRTY_MINUTES",
        "1h" => "ONE_HOUR",
        "4h" => "FOUR_HOURS",
        _ => "ONE_DAY",
    }
}

fn call(o: &mut Out, spec: &Spec, c: &Call, at: &str) {
    o.line(&format!("{at}.name_ = {};", lit(c.name())));
    if let Some(why) = &c.incomplete {
        o.line(&format!("{at}.incomplete_ = {};", lit(why)));
        return;
    }
    if let Some((host, _)) = &c.host {
        o.line(&format!("{at}.host_ = {};", lit(host)));
    }
    let method = match c.method {
        Method::Get => "get",
        Method::Post => "post",
        Method::Put => "put",
        Method::Patch => "patch",
        Method::Delete => "delete_",
    };
    o.line(&format!("{at}.method_ = engine::http::verb::{method};"));
    let paths = varied(&c.path, |pieces| {
        let segments: Vec<String> = pieces
            .iter()
            .map(|p| match p {
                PathPiece::Lit(text) => format!("{{false, {}}}", lit(text)),
                PathPiece::Field(name, _) => format!("{{true, {}}}", lit(name)),
            })
            .collect();
        format!("{{{}}}", segments.join(", "))
    });
    o.line(&format!("{at}.path_ = {paths};"));
    for f in &c.headers {
        o.line(&format!("{at}.headers_.push_back({});", field(f)));
    }
    for f in &c.request {
        o.line(&format!("{at}.request_.push_back({});", field(f)));
    }
    let body = match c.body {
        Body::Query => "QUERY",
        Body::Json => "JSON",
        Body::Form => "FORM",
    };
    o.line(&format!("{at}.body_ = engine::Body::{body};"));
    let listed = c.op == Some(Op::Calendar) && spec.calendar.as_ref().is_some_and(|k| k.days.is_empty());
    let rows = if c.op.is_some_and(Op::pages) || listed {
        rows(c)
    } else {
        vec![]
    };
    if !rows.is_empty() {
        o.line(&format!("{at}.rows_ = {};", lit(&rows.join("."))));
    }
    for m in &c.response {
        let path: Vec<&str> = m.path.split('.').skip(rows.len()).collect();
        let (format, pattern) = match &m.form {
            None => format(m.format.as_ref()),
            Some(Form::UnlessZero) => ("UNLESS_ZERO", String::new()),
            Some(Form::Percent) => ("PERCENT", String::new()),
            Some(Form::OrFilled) => ("OR_FILLED", String::new()),
            Some(Form::UnlessField(c)) => ("UNLESS_FIELD", c.clone()),
            Some(Form::WhenField(c)) => ("WHEN_FIELD", c.clone()),
            Some(Form::Add(p)) => ("ADD", p.clone()),
            Some(Form::Strip(p)) => ("STRIP", p.clone()),
        };
        o.line(&format!(
            "{at}.response_.push_back({{{}, {}, {}, engine::Format::{format}, {}, {}, {}, {}}});",
            lit(m.word),
            lit(&path.join(".")),
            lit(&spec.reply_table(c.op, &m.key)),
            lit(&pattern),
            m.unsigned,
            m.presence == Some(false),
            m.presence == Some(true)
        ));
    }
    if let Some((name, _)) = &c.paging
        && let Some(p) = spec.paging.iter().find(|p| &p.name == name)
    {
        o.line(&format!("{at}.paging_.emplace();"));
        for r in &p.request {
            let first = r.first.as_deref().map_or("std::nullopt".to_string(), lit);
            o.line(&format!(
                "{at}.paging_->request_.push_back({{{}, {first}, {}}});",
                lit(&r.field),
                lit(&r.next)
            ));
        }
        for (key, flag) in [("more_", &p.more), ("last_", &p.last)] {
            if let Some(flag) = flag {
                let values: Vec<String> = flag.values.iter().map(|v| lit(v)).collect();
                o.line(&format!(
                    "{at}.paging_->{key} = engine::Flag{{{}, {{{}}}}};",
                    lit(&flag.path),
                    values.join(", ")
                ));
            }
        }
        if p.absent_last {
            o.line(&format!("{at}.paging_->absent_last_ = true;"));
        }
        for (field, from, _) in &p.carry {
            o.line(&format!(
                "{at}.paging_->carry_.push_back({{{}, {}}});",
                lit(field),
                lit(from)
            ));
        }
        if let Some(n) = p.full_page {
            o.line(&format!("{at}.paging_->full_page_ = {n};"));
        }
        if let Some(n) = p.max_pages {
            o.line(&format!("{at}.paging_->max_pages_ = {n};"));
        }
        if let Some(n) = p.page_size {
            o.line(&format!("{at}.paging_->page_size_ = {n};"));
        }
        if let Some((ms, same_day)) = p.back {
            o.line(&format!("{at}.paging_->back_ = {ms};"));
            o.line(&format!("{at}.paging_->same_day_ = {same_day};"));
        }
        for (flag, set) in [
            ("last_other_", p.last_other),
            ("always_", p.always),
            ("partial_", p.partial),
            ("text_cursor_", p.text_cursor),
        ] {
            if set {
                o.line(&format!("{at}.paging_->{flag} = true;"));
            }
        }
    }
    if let Some(ok) = &c.ok {
        o.line(&format!("{at}.ok_ = {};", pred(spec, ok)));
    }
    if let Some(no_match) = &c.no_match {
        let no_match = match no_match.as_str() {
            "not_listed" => "NOT_LISTED",
            "zero" => "ZERO",
            _ => "FAIL",
        };
        o.line(&format!("{at}.no_match_ = engine::NoMatch::{no_match};"));
    }
    for (word, text, _) in &c.constants {
        o.line(&format!("{at}.constants_[{}] = {};", lit(word), lit(text)));
    }
    for (currency, paths) in &c.totals {
        let path = |name: &str| paths.iter().find(|(k, _)| k == name).map_or("", |(_, p)| p.as_str());
        o.line(&format!(
            "{at}.totals_.push_back({{{}, {}, {}, {}}});",
            lit(currency),
            lit(path("purchase_value")),
            lit(path("market_value")),
            lit(path("profit_loss"))
        ));
    }
    if let Some(n) = c.average {
        o.line(&format!("{at}.average_ = {n};"));
    }
    if c.last_totals {
        o.line(&format!("{at}.last_totals_ = true;"));
    }
    if c.whole_holding {
        o.line(&format!("{at}.whole_holding_ = true;"));
    }
    for (flag, key) in [
        (c.close_stamp, "close_stamp_"),
        (c.drop_in_progress, "drop_in_progress_"),
        (c.drop_later, "drop_later_"),
        (c.later_fails, "later_fails_"),
        (c.later_after, "later_after_"),
        (c.cursor_oldest, "cursor_oldest_"),
        (c.rows_null, "rows_null_"),
        (c.checks.exact, "exact_decimals_"),
        (c.never_adjusted, "never_adjusted_"),
        (c.newest_first, "newest_first_"),
        (c.when.today, "when_today_"),
    ] {
        if flag {
            o.line(&format!("{at}.{key} = true;"));
        }
    }
    if c.unsigned {
        o.line(&format!("{at}.unsigned_ = true;"));
    }
    for (name, rule, compare) in [("skip", &c.skip, &c.skip_compare), ("keep", &c.keep, &c.keep_compare)] {
        if let Some(rule) = rule {
            o.line(&format!("{at}.{name}_ = {};", pred_row(spec, rule)));
        }
        for (a, op, b) in compare {
            o.line(&format!(
                "{at}.{name}_compare_.push_back({{{}, '{op}', {}}});",
                lit(a),
                lit(b)
            ));
        }
    }
    if let Some(word) = &c.unique {
        o.line(&format!("{at}.unique_ = {};", lit(word)));
    }
    if c.rows_optional {
        o.line(&format!("{at}.rows_optional_ = true;"));
    }
    for rule in &c.status {
        let conds: Vec<String> = rule.when.conds.iter().map(|c| cond(spec, c, true)).collect();
        let compare: Vec<String> = rule
            .compare
            .iter()
            .map(|(a, op, b)| format!("{{{}, '{op}', {}}}", lit(a), lit(b)))
            .collect();
        o.line(&format!(
            "{at}.status_.push_back({{engine::Pred{{{}}}, {{{}}}, {}, {}}});",
            conds.join(", "),
            compare.join(", "),
            lit(rule.is.as_deref().unwrap_or("")),
            lit(rule.read.as_deref().unwrap_or(""))
        ));
    }
    if let Some(days) = c.max_days {
        o.line(&format!("{at}.max_days_ = {days};"));
    }
    if let Some(count) = c.max_count {
        o.line(&format!("{at}.max_count_ = {count};"));
    }
    if let Some(interval) = &c.when.interval {
        o.line(&format!("{at}.when_interval_ = {};", lit(interval)));
    }
    if let Some(env) = c.when.env {
        o.line(&format!("{at}.when_env_ = {};", lit(env)));
    }
    for case in &c.cases {
        o.line(&format!("{at}.cases_.emplace_back();"));
        call(o, spec, case, &format!("{at}.cases_.back()"));
    }
    for r in &c.refused {
        let acks: Vec<String> = r
            .acknowledgement
            .iter()
            .map(|a| format!("{{{}, {}, {}}}", lit(&a.path), a.zero, a.number_zero))
            .collect();
        let category = match r.category.as_deref() {
            Some("authentication") => "AUTHENTICATION",
            Some(_) => "RATE_LIMIT",
            None => "INVALID_ARGUMENT",
        };
        o.line(&format!(
            "{at}.refused_.push_back({{{}, {}, {{{}}}, atl::ErrorCategory::{category}, {}, {}}});",
            lit(&r.name),
            pred(spec, &r.pred),
            acks.join(", "),
            r.opposing,
            r.category.is_some()
        ));
    }
    for p in &c.unknown {
        o.line(&format!("{at}.unknown_.push_back({});", pred(spec, p)));
    }
    for p in &c.require {
        o.line(&format!("{at}.require_.push_back({});", pred_row(spec, p)));
    }
    for p in &c.fail {
        o.line(&format!("{at}.fail_.push_back({});", pred_row(spec, p)));
    }
    require(o, &format!("{at}.fields_"), &c.fields);
    for code in &c.currencies {
        o.line(&format!("{at}.currencies_.push_back({});", lit(code)));
    }
    for (path, field, absent, _) in &c.echo {
        o.line(&format!(
            "{at}.echo_.push_back({{{}, {}, {absent}}});",
            lit(path),
            lit(field)
        ));
    }
    let k = &c.checks;
    if let Some(n) = k.quantity_decimals {
        o.line(&format!("{at}.quantity_decimals_ = {n};"));
    }
    if let Some(n) = k.price_decimals {
        o.line(&format!("{at}.price_decimals_ = {n};"));
    }
    if k.on_tick.is_some() {
        o.line(&format!("{at}.on_tick_ = true;"));
    }
    if let Some((least, most)) = &k.total {
        o.line(&format!("{at}.least_total_ = {};", lit(least)));
        o.line(&format!("{at}.most_total_ = {};", lit(most)));
    }
    for (env, words) in &k.refuse {
        let words: Vec<String> = words.iter().map(|w| lit(w)).collect();
        o.line(&format!(
            "{at}.refuse_.push_back({{{}, \"\", {{{}}}, \"\"}});",
            lit(env.unwrap_or("")),
            words.join(", ")
        ));
    }
}

fn calendar(o: &mut Out, spec: &Spec, k: &Calendar) {
    o.line("s.calendar_.emplace();");
    let at = "s.calendar_->";
    if let Some(n) = k.covers {
        o.line(&format!("{at}covers_ = {n};"));
    }
    if k.earlier > 0 {
        o.line(&format!("{at}earlier_ = {};", k.earlier));
    }
    for (flag, key) in [(k.unlisted, "unlisted_"), (k.always(), "always_"), (k.reuse, "reuse_")] {
        if flag {
            o.line(&format!("{at}{key} = true;"));
        }
    }
    for (key, rule) in [("open_", &k.open), ("closed_", &k.closed)] {
        if let Some(rule) = rule {
            o.line(&format!("{at}{key} = {};", pred_row(spec, rule)));
        }
    }
    for (path, read) in &k.days {
        o.line(&format!("{at}days_.push_back({{{}, {read}}});", lit(path)));
    }
    let mut parent: Option<Vec<&str>> = None;
    for (path, _) in &k.days {
        let mut parts: Vec<&str> = path.split('.').collect();
        parts.pop();
        parent = Some(match parent {
            None => parts,
            Some(prefix) => prefix
                .into_iter()
                .zip(parts)
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    if let Some(parent) = parent.filter(|p| !p.is_empty()) {
        o.line(&format!("{at}parent_ = {};", lit(&parent.join("."))));
    }
    if let Some(c) = &k.call {
        call(o, spec, c, "s.calendar_->call_");
    }
}

/// The reads before placing, into the spec.
fn befores(o: &mut Out, spec: &Spec, place: &Call) {
    for (index, b) in place.before.iter().enumerate() {
        o.line("s.before_.emplace_back();");
        let to = format!("s.before_[{index}]");
        o.line(&format!("{to}.name_ = {};", lit(&b.name)));
        call(o, spec, &b.call, &format!("{to}.call_"));
        o.line(&format!("{to}.call_.name_ = {};", lit(&b.name)));
        if let Some(side) = b.side {
            o.line(&format!("{to}.side_ = {};", lit(side)));
        }
        if let Some(missing) = &b.missing {
            o.line(&format!("{to}.missing_ = {};", lit(missing)));
        }
        require(o, &format!("{to}.require_"), &b.require);
        if b.cancelled {
            o.line(&format!("{to}.cancelled_ = true;"));
        }
    }
}

/// What a reply's fields must hold, into `to`.
fn require(o: &mut Out, to: &str, required: &[crate::spec::Require]) {
    for (path, texts, at_least, kind) in required {
        let texts: Vec<String> = texts.iter().map(|t| lit(t)).collect();
        o.line(&format!(
            "{to}.push_back({{{}, {{{}}}, {at_least}, '{kind}'}});",
            lit(path),
            texts.join(", ")
        ));
    }
}

/// The path of a listing's rows: what every word's path starts with, its last part aside.
fn rows(c: &Call) -> Vec<&str> {
    let mut common: Option<Vec<&str>> = None;
    for m in &c.response {
        let mut parts: Vec<&str> = m.path.split('.').collect();
        parts.pop();
        common = Some(match common {
            None => parts,
            Some(prefix) => prefix
                .into_iter()
                .zip(parts)
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    common.unwrap_or_default()
}

fn varied<T>(v: &Varied<T>, each: impl Fn(&T) -> String) -> String {
    let cases: Vec<String> = v
        .cases
        .iter()
        .map(|c| {
            format!(
                "{{{}, {}, {}, {}}}",
                lit(c.env.unwrap_or("")),
                lit(c.side.unwrap_or("")),
                each(&c.value),
                lit(c.order_type.unwrap_or(""))
            )
        })
        .collect();
    format!("{{{}}}", cases.join(", "))
}

fn field(f: &Field) -> String {
    format!("engine::Field{{{}, {}}}", lit(&f.name), varied(&f.value, template))
}

fn template(t: &Template) -> String {
    let pieces: Vec<String> = t
        .pieces
        .iter()
        .map(|p| match p {
            Piece::Lit(text) => format!("engine::text({})", lit(text)),
            Piece::Ph(ph) => {
                let (name, arg) = match &ph.name {
                    Name::Login(f) => ("LOGIN", f.as_str()),
                    Name::Option(o) => ("OPTION", o.as_str()),
                    other => (name(other), ""),
                };
                let (absent, otherwise) = match &ph.absent {
                    Absent::Required => ("REQUIRED", ""),
                    Absent::Omit => ("OMIT", ""),
                    Absent::Or(text) => ("OR", text.as_str()),
                    Absent::Now => ("NOW", ""),
                    Absent::Today => ("TODAY", ""),
                };
                let (format, pattern) = format(ph.format.as_ref());
                let mut args = vec![format!("engine::Name::{name}")];
                let tail = [
                    format!("engine::Absent::{absent}"),
                    lit(otherwise),
                    lit(arg),
                    format!("engine::Format::{format}"),
                    lit(&pattern),
                    format!("{}", ph.offset),
                    format!("{}", ph.cap.unwrap_or(0)),
                    match ph.edge {
                        None => "engine::Edge::NONE",
                        Some(Edge::Start) => "engine::Edge::START",
                        Some(Edge::End) => "engine::Edge::END",
                        Some(Edge::Left) => "engine::Edge::LEFT",
                    }
                    .to_string(),
                ];
                let defaults = [
                    "engine::Absent::REQUIRED",
                    "\"\"",
                    "\"\"",
                    "engine::Format::NONE",
                    "\"\"",
                    "0",
                    "0",
                    "engine::Edge::NONE",
                ];
                let used = (0..tail.len())
                    .rev()
                    .find(|&i| tail[i] != defaults[i])
                    .map_or(0, |i| i + 1);
                args.extend(tail.into_iter().take(used));
                format!("engine::value({})", args.join(", "))
            }
        })
        .collect();
    format!("engine::Template{{{}}}", pieces.join(", "))
}

fn name(n: &Name) -> &'static str {
    match n {
        Name::Symbol => "SYMBOL",
        Name::Side => "SIDE",
        Name::Quantity => "QUANTITY",
        Name::Price => "PRICE",
        Name::OrderType => "ORDER_TYPE",
        Name::TimeInForce => "TIME_IN_FORCE",
        Name::Venue => "VENUE",
        Name::Interval => "INTERVAL",
        Name::Count => "COUNT",
        Name::Before => "BEFORE",
        Name::Adjusted => "ADJUSTED",
        Name::Currency => "CURRENCY",
        Name::From => "FROM",
        Name::To => "TO",
        Name::OrderId => "ORDER_ID",
        Name::Branch => "BRANCH",
        Name::Token => "TOKEN",
        Name::Now => "NOW",
        Name::ConfirmHighValue => "CONFIRM_HIGH_VALUE",
        Name::Login(_) => "LOGIN",
        Name::Option(_) => "OPTION",
    }
}

fn format(f: Option<&Format>) -> (&'static str, String) {
    match f {
        None => ("NONE", String::new()),
        Some(Format::Pattern(p)) => ("PATTERN", p.clone()),
        Some(Format::Rfc3339) => ("RFC3339", String::new()),
        Some(Format::EpochSeconds) => ("EPOCH_S", String::new()),
        Some(Format::EpochMillis) => ("EPOCH_MS", String::new()),
    }
}

fn pred(spec: &Spec, p: &Pred) -> String {
    let conds: Vec<String> = p.conds.iter().map(|c| cond(spec, c, false)).collect();
    format!("engine::Pred{{{}}}", conds.join(", "))
}

/// A row's conditions, each path as written.
fn pred_row(spec: &Spec, p: &Pred) -> String {
    let conds: Vec<String> = p.conds.iter().map(|c| cond(spec, c, true)).collect();
    format!("engine::Pred{{{}}}", conds.join(", "))
}

/// `row`: a row's field, its path as written.
fn cond(spec: &Spec, c: &Cond, row: bool) -> String {
    let e = &spec.envelope;
    let status = c.key == "status" && !row;
    let path = match c.key.as_str() {
        other if row => other.to_string(),
        "status" | "body" => String::new(),
        "code" => e
            .code
            .as_ref()
            .map_or("code", |(p, _)| p.split(' ').next().unwrap_or(p))
            .to_string(),
        "message" => e.message.as_ref().map_or("message".to_string(), |(p, _)| p.clone()),
        other => other.to_string(),
    };
    let lits: Vec<String> = c
        .lits
        .iter()
        .map(|(env, l)| {
            let env = lit(env.unwrap_or(""));
            match l {
                Lit::Status(low, high) => format!("engine::status({env}, {low}, {high})"),
                Lit::Text(text) => format!("engine::equals({env}, {})", lit(text)),
                Lit::Json(text) => format!("engine::typed({env}, {})", lit(text)),
                Lit::Is(kind) => format!("engine::is({})", lit(kind)),
            }
        })
        .collect();
    let code = !row && c.key == "code";
    format!(
        "engine::Cond{{{status}, {}, {{{}}}, {code}}}",
        lit(&path),
        lits.join(", ")
    )
}
