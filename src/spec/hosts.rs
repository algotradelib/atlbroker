//! `[market]`, `[login]`, `[options]` and `[hosts]`.

use super::{Reader, is_name};
use crate::diag::{Code, Span};
use crate::toml::{Entry, Kind, Node};

/// Where the account trades, in the names pyatl's `Market` takes.
#[derive(Clone, Debug, Default)]
pub struct Market {
    pub country: String,
    pub venue: String,
    pub currency: String,
    pub open: String,
    pub close: String,
    pub utc_offset: String,
    /// `America/New_York`, `Asia/Seoul` or `UTC`, in place of `utc_offset`.
    pub time_zone: Option<String>,
    pub intervals: Vec<String>,
    /// `symbol = { prefix, suffix, characters, length }`.
    pub symbol: Option<Shape>,
    /// A lot and a price rule an instrument reply does not state.
    pub lot: Option<String>,
    pub price_rule: Option<PriceRule>,
    /// `countries = { KRW = "KR" }`: a row's country by its currency, where it reads no country.
    pub countries: Vec<(String, String)>,
}

/// A symbol: its prefix and suffix, and between them `low` to `high` of `characters` (ranges spelled out).
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub prefix: String,
    pub suffix: String,
    pub characters: String,
    pub low: i64,
    pub high: i64,
}

#[derive(Clone, Debug)]
pub enum PriceRule {
    Krx,
    UsEquity,
    /// Each band's lowest price and its tick.
    Bands(Vec<(String, String)>),
}

/// Whether a text is a plain decimal, such as `0.00000001`.
pub fn decimal(text: &str) -> bool {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    !whole.is_empty() && !part.is_empty() && (whole.bytes().chain(part.bytes())).all(|b| b.is_ascii_digit())
}

/// The time zones a market may name, with the offset of their standard time.
pub const TIME_ZONES: &[(&str, &str)] = &[
    ("America/New_York", "-05:00"),
    ("Asia/Seoul", "+09:00"),
    ("UTC", "+00:00"),
];

pub const COUNTRIES: &[&str] = &["KR", "US"];
pub const VENUES: &[&str] = &["KRX", "NXT", "COMBINED", "unspecified"];
/// How an interval is written, for messages.
pub const INTERVAL_FORM: &str = "a number and one of s, m, h, d, w, mo and y, such as 45m";

/// An interval's number and its `atl::BarUnit`; the generated header does not compile for a number out of
/// the library's range.
pub fn interval(word: &str) -> Option<(u32, &'static str)> {
    let digits = word.bytes().take_while(u8::is_ascii_digit).count();
    let (count, unit) = word.split_at(digits);
    if count.starts_with('0') {
        return None;
    }
    let unit = match unit {
        "s" => "SECOND",
        "m" => "MINUTE",
        "h" => "HOUR",
        "d" => "DAY",
        "w" => "WEEK",
        "mo" => "MONTH",
        "y" => "YEAR",
        _ => return None,
    };
    Some((count.parse().ok()?, unit))
}

#[derive(Clone, Debug)]
pub struct LoginField {
    pub name: String,
    pub span: Span,
    pub secret: bool,
    pub optional: bool,
    pub default: Option<String>,
    pub prompt: Option<String>,
    /// `digits = N`: the value is N decimal digits.
    pub digits: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptType {
    String,
    Integer,
    Number,
    Boolean,
}

impl OptType {
    pub fn as_str(self) -> &'static str {
        match self {
            OptType::String => "string",
            OptType::Integer => "integer",
            OptType::Number => "number",
            OptType::Boolean => "boolean",
        }
    }
}

#[derive(Clone, Debug)]
pub struct OptionDecl {
    pub name: String,
    pub span: Span,
    pub ty: OptType,
    pub required: bool,
    /// The default as written in TOML, kept as JSON text for `info`.
    pub default: Option<String>,
    pub choices: Vec<String>,
}

/// A host by name, with its URL for each environment, or one URL for all.
#[derive(Clone, Debug)]
pub struct Host {
    pub name: String,
    pub span: Span,
    pub urls: Vec<(Option<&'static str>, String)>,
    /// `budget = { per_second, burst, reserve }`.
    pub budget: Option<[i64; 3]>,
}

pub const ENVIRONMENTS: &[&str] = &["real", "demo"];

impl Reader<'_> {
    pub(super) fn market(&mut self, entry: Option<&Entry>, anchor: Span) -> Market {
        let mut m = Market {
            open: "00:00".into(),
            close: "24:00".into(),
            utc_offset: "+00:00".into(),
            ..Market::default()
        };
        let Some(entry) = entry else {
            self.error(Code::MissingKey, "a spec needs [market]", anchor, "in this spec");
            return m;
        };
        const KEYS: &[&str] = &[
            "country",
            "venue",
            "currency",
            "open",
            "close",
            "utc_offset",
            "time_zone",
            "intervals",
            "symbol",
            "lot",
            "price_rule",
            "countries",
        ];
        let Some(entries) = self.table(&entry.value, "market", KEYS) else {
            return m;
        };
        for key in ["country", "venue", "currency", "intervals"] {
            if !entries.iter().any(|e| e.key == key) {
                self.error(
                    Code::MissingKey,
                    format!("[market] needs `{key}`"),
                    entry.key_span,
                    "this table",
                );
            }
        }
        for e in entries {
            let what = format!("`market.{}`", e.key);
            if e.key == "intervals" {
                m.intervals = self.intervals(&e.value);
                continue;
            }
            if e.key == "symbol" {
                m.symbol = self.shape(&e.value);
                continue;
            }
            if e.key == "price_rule" {
                m.price_rule = self.price_rule(&e.value);
                continue;
            }
            if e.key == "countries" {
                for c in self.any_table(&e.value, &what).unwrap_or_default() {
                    let at = format!("{what}.{}", c.key);
                    match self.str_of(&c.value, &at) {
                        Some(country) if COUNTRIES.contains(&country) => {
                            m.countries.push((c.key.clone(), country.to_string()))
                        }
                        Some(country) => self.error(
                            Code::UnknownValue,
                            format!("{at} is one of {}, not `{country}`", COUNTRIES.join(", ")),
                            c.value.span,
                            "here",
                        ),
                        None => {}
                    }
                }
                continue;
            }
            let Some(text) = self.str_of(&e.value, &what) else {
                continue;
            };
            if e.key == "time_zone" {
                match TIME_ZONES.iter().find(|(z, _)| *z == text) {
                    Some((zone, offset)) if !entries.iter().any(|o| o.key == "utc_offset") => {
                        m.time_zone = Some(zone.to_string());
                        m.utc_offset = offset.to_string();
                    }
                    found => {
                        let names: Vec<&str> = TIME_ZONES.iter().map(|(z, _)| *z).collect();
                        let why = if found.is_some() {
                            "give `time_zone` or `utc_offset`, not both".to_string()
                        } else {
                            format!("{what} is one of {}, not `{text}`", names.join(", "))
                        };
                        self.error(Code::BadValue, why, e.value.span, "here");
                    }
                }
                continue;
            }
            let choices = match e.key.as_str() {
                "country" => COUNTRIES,
                "venue" => VENUES,
                _ => &[],
            };
            if !choices.is_empty() && !choices.contains(&text) {
                self.error(
                    Code::UnknownValue,
                    format!("{what} is one of {}, not `{text}`", choices.join(", ")),
                    e.value.span,
                    "here",
                );
            }
            let valid = match e.key.as_str() {
                "currency" => {
                    !text.is_empty()
                        && text.len() <= 8
                        && text.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                }
                "open" | "close" => minutes(text, false).is_some(),
                "lot" => decimal(text),
                "utc_offset" => minutes(text, true).is_some(),
                _ => true,
            };
            if !valid {
                let form = match e.key.as_str() {
                    "currency" => "a code in capitals, such as \"USD\"",
                    "lot" => "a decimal, such as \"1\" or \"0.001\"",
                    "utc_offset" => "\"+HH:MM\" or \"-HH:MM\"",
                    _ => "\"HH:MM\", at most \"24:00\"",
                };
                self.error(
                    Code::BadValue,
                    format!("{what} is {form}, not `{text}`"),
                    e.value.span,
                    "here",
                );
            }
            let text = text.to_string();
            match e.key.as_str() {
                "country" => m.country = text,
                "venue" => m.venue = text,
                "currency" => m.currency = text,
                "open" => m.open = text,
                "close" => m.close = text,
                "lot" => m.lot = Some(text),
                _ => m.utc_offset = text,
            }
        }
        if let (Some(open), Some(close)) = (minutes(&m.open, false), minutes(&m.close, false))
            && close <= open
        {
            let span = entries
                .iter()
                .find(|e| e.key == "close")
                .map_or(entry.key_span, |e| e.value.span);
            self.error(Code::BadValue, "[market] closes before it opens", span, "here");
        }
        m
    }

    fn shape(&mut self, node: &Node) -> Option<Shape> {
        let entries = self.table(node, "market.symbol", &["prefix", "suffix", "characters", "length"])?;
        let mut shape = Shape {
            low: 1,
            high: 64,
            ..Shape::default()
        };
        for e in entries {
            let what = format!("`market.symbol.{}`", e.key);
            if e.key == "length" {
                match &e.value.kind {
                    Kind::Array(items) if items.len() == 2 => {
                        let low = self.int_of(&items[0], &what);
                        let high = self.int_of(&items[1], &what);
                        match (low, high) {
                            (Some(low), Some(high)) if 1 <= low && low <= high => (shape.low, shape.high) = (low, high),
                            _ => self.error(
                                Code::BadValue,
                                format!("{what} is [least, most], from 1"),
                                e.value.span,
                                "here",
                            ),
                        }
                    }
                    _ => self.error(Code::BadValue, format!("{what} is [least, most]"), e.value.span, "here"),
                }
                continue;
            }
            let Some(text) = self.str_of(&e.value, &what) else {
                continue;
            };
            match e.key.as_str() {
                "prefix" => shape.prefix = text.to_string(),
                "suffix" => shape.suffix = text.to_string(),
                _ => match characters(text) {
                    Some(set) => shape.characters = set,
                    None => self.error(
                        Code::BadValue,
                        format!("{what} lists characters and ranges, such as \"A-Z0-9.\""),
                        e.value.span,
                        "here",
                    ),
                },
            }
        }
        Some(shape)
    }

    fn price_rule(&mut self, node: &Node) -> Option<PriceRule> {
        let bad = |r: &mut Self| {
            r.error(
                Code::BadValue,
                "`market.price_rule` is \"krx\", \"us equity\" or bands, [[\"0\", \"1\"], [\"2000\", \"5\"]]",
                node.span,
                "here",
            );
            None
        };
        match &node.kind {
            Kind::Str(s) if s == "krx" => Some(PriceRule::Krx),
            Kind::Str(s) if s == "us equity" => Some(PriceRule::UsEquity),
            Kind::Array(items) if !items.is_empty() => {
                let mut bands = vec![];
                for item in items {
                    let Kind::Array(pair) = &item.kind else {
                        return bad(self);
                    };
                    let texts: Vec<&str> = pair
                        .iter()
                        .filter_map(|n| match &n.kind {
                            Kind::Str(t) if decimal(t) => Some(t.as_str()),
                            _ => None,
                        })
                        .collect();
                    let [from, tick] = texts.as_slice() else {
                        return bad(self);
                    };
                    bands.push((from.to_string(), tick.to_string()));
                }
                Some(PriceRule::Bands(bands))
            }
            _ => bad(self),
        }
    }

    fn intervals(&mut self, node: &Node) -> Vec<String> {
        let Kind::Array(items) = &node.kind else {
            self.error(
                Code::WrongType,
                format!("`market.intervals` is an array, not {}", node.type_name()),
                node.span,
                "here",
            );
            return vec![];
        };
        let mut out: Vec<String> = vec![];
        for item in items {
            let Some(text) = self.str_of(item, "an interval") else {
                continue;
            };
            if interval(text).is_none() {
                self.error(
                    Code::UnknownValue,
                    format!("an interval is {INTERVAL_FORM}, not `{text}`"),
                    item.span,
                    "here",
                );
            } else if out.iter().any(|i| i == text) {
                self.error(Code::BadValue, format!("`{text}` is listed twice"), item.span, "again");
            }
            out.push(text.to_string());
        }
        if !out.iter().any(|i| i == "1d") {
            self.error(
                Code::NoDailyBars,
                "`market.intervals` needs \"1d\": a run proves the market day by its daily bar",
                node.span,
                "no \"1d\"",
            );
        }
        out
    }

    pub(super) fn login(&mut self, node: &Node) -> Vec<LoginField> {
        let mut out = vec![];
        let Some(entries) = self.any_table(node, "login") else {
            return out;
        };
        for e in entries {
            self.check_name(e, "a login field");
            let mut f = LoginField {
                name: e.key.clone(),
                span: e.key_span,
                secret: false,
                optional: false,
                default: None,
                prompt: None,
                digits: None,
            };
            let path = format!("login.{}", e.key);
            if let Some(items) = self.table(&e.value, &path, &["secret", "optional", "default", "prompt", "digits"]) {
                for i in items {
                    let what = format!("`{path}.{}`", i.key);
                    match i.key.as_str() {
                        "secret" => f.secret = self.bool_of(&i.value, &what).unwrap_or(false),
                        "optional" => f.optional = self.bool_of(&i.value, &what).unwrap_or(false),
                        "default" => f.default = self.str_of(&i.value, &what).map(String::from),
                        "prompt" => f.prompt = self.str_of(&i.value, &what).map(String::from),
                        "digits" => match self.int_of(&i.value, &what) {
                            Some(n) if n >= 1 => f.digits = Some(n),
                            Some(_) => {
                                self.error(Code::BadValue, format!("{what} is at least 1"), i.value.span, "here")
                            }
                            None => {}
                        },
                        _ => {}
                    }
                }
            }
            out.push(f);
        }
        out
    }

    pub(super) fn options(&mut self, node: &Node) -> Vec<OptionDecl> {
        let mut out = vec![];
        let Some(entries) = self.any_table(node, "options") else {
            return out;
        };
        for e in entries {
            self.check_name(e, "an option");
            let path = format!("options.{}", e.key);
            let mut o = OptionDecl {
                name: e.key.clone(),
                span: e.key_span,
                ty: OptType::String,
                required: false,
                default: None,
                choices: vec![],
            };
            let Some(items) = self.table(&e.value, &path, &["type", "required", "default", "choices"]) else {
                continue;
            };
            match items.iter().find(|i| i.key == "type") {
                None => self.error(
                    Code::MissingKey,
                    format!("{} needs `type`", self.section(&path)),
                    e.key_span,
                    "this option",
                ),
                Some(t) => {
                    if let Some(text) = self.str_of(&t.value, "`type`") {
                        o.ty = match text {
                            "string" => OptType::String,
                            "integer" => OptType::Integer,
                            "number" => OptType::Number,
                            "boolean" => OptType::Boolean,
                            _ => {
                                self.error(
                                    Code::UnknownValue,
                                    format!("an option's type is string, integer, number or boolean, not `{text}`"),
                                    t.value.span,
                                    "here",
                                );
                                OptType::String
                            }
                        }
                    }
                }
            }
            for i in items {
                let what = format!("`{path}.{}`", i.key);
                match i.key.as_str() {
                    "required" => o.required = self.bool_of(&i.value, &what).unwrap_or(false),
                    "default" => o.default = self.option_value(&i.value, o.ty, &what),
                    "choices" => {
                        let Kind::Array(list) = &i.value.kind else {
                            self.error(
                                Code::WrongType,
                                format!("{what} is an array of strings"),
                                i.value.span,
                                "here",
                            );
                            continue;
                        };
                        if o.ty != OptType::String {
                            self.error(Code::BadValue, "only a string option has choices", i.key_span, "here");
                        }
                        for c in list {
                            if let Some(text) = self.str_of(c, "a choice") {
                                o.choices.push(text.to_string());
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let (Some(d), false) = (&o.default, o.choices.is_empty())
                && !o.choices.iter().any(|c| crate::diag::json_string(c) == *d)
            {
                let span = items
                    .iter()
                    .find(|i| i.key == "default")
                    .map_or(e.key_span, |i| i.value.span);
                self.error(Code::BadValue, "the default is not one of the choices", span, "here");
            }
            out.push(o);
        }
        out
    }

    /// A default of the option's type, as JSON text; a number is finite.
    fn option_value(&mut self, node: &Node, ty: OptType, what: &str) -> Option<String> {
        let text = match (&node.kind, ty) {
            (Kind::Str(s), OptType::String) => crate::diag::json_string(s),
            (Kind::Int(i), OptType::Integer | OptType::Number) => i.to_string(),
            (Kind::Float, OptType::Number) => {
                let text = self.source[node.span.start..node.span.end].replace('_', "");
                match text.parse::<f64>() {
                    Ok(n) if n.is_finite() => n.to_string(),
                    _ => {
                        self.error(
                            Code::BadValue,
                            format!("{what} is a finite number, not `{text}`"),
                            node.span,
                            "here",
                        );
                        return None;
                    }
                }
            }
            (Kind::Bool(b), OptType::Boolean) => b.to_string(),
            _ => {
                self.error(
                    Code::WrongType,
                    format!("{what} is {}, not {}", ty.as_str(), node.type_name()),
                    node.span,
                    "here",
                );
                return None;
            }
        };
        Some(text)
    }

    fn check_name(&mut self, e: &Entry, what: &str) {
        if !is_name(&e.key) {
            self.error(
                Code::BadValue,
                format!("{what} is named by a lowercase letter, then lowercase letters, digits and `_`"),
                e.key_span,
                "here",
            );
        }
    }

    /// A host's request budget: each a whole number, the rate and the burst at least 1, the reserve below the burst.
    fn budget(&mut self, node: &Node) -> Option<[i64; 3]> {
        let entries = self.table(node, "a host's budget", &["per_second", "burst", "reserve"])?;
        let mut out = [0, 0, 0];
        for e in entries {
            let at = ["per_second", "burst", "reserve"].iter().position(|k| *k == e.key)?;
            match e.value.kind {
                Kind::Int(n) if n >= 0 => out[at] = n,
                _ => self.error(
                    Code::BadValue,
                    "a budget's values are whole numbers",
                    e.value.span,
                    "here",
                ),
            }
        }
        if out[0] < 1 || out[1] < 1 || out[2] >= out[1] {
            self.error(
                Code::BadValue,
                "a budget has per_second and burst of at least 1, and a reserve below the burst",
                node.span,
                "here",
            );
            return None;
        }
        Some(out)
    }

    pub(super) fn hosts(&mut self, entry: Option<&Entry>, anchor: Span) -> (Vec<Host>, Vec<&'static str>) {
        let mut hosts = vec![];
        let Some(entry) = entry else {
            self.error(Code::MissingKey, "a spec needs [hosts]", anchor, "in this spec");
            return (hosts, vec!["real"]);
        };
        let Some(entries) = self.any_table(&entry.value, "hosts") else {
            return (hosts, vec!["real"]);
        };
        for e in entries {
            self.check_name(e, "a host");
            let mut host = Host {
                name: e.key.clone(),
                span: e.key_span,
                urls: vec![],
                budget: None,
            };
            match &e.value.kind {
                Kind::Str(url) => {
                    self.url(url, e.value.span);
                    host.urls.push((None, url.clone()));
                }
                Kind::Table(by_env) => {
                    for env in by_env {
                        if env.key == "budget" {
                            host.budget = self.budget(&env.value);
                            continue;
                        }
                        let Some(name) = ENVIRONMENTS.iter().find(|n| **n == env.key) else {
                            self.error(
                                Code::UnknownKey,
                                format!("a host's URLs are by environment, real or demo, not `{}`", env.key),
                                env.key_span,
                                "here",
                            );
                            continue;
                        };
                        if let Some(url) = self.str_of(&env.value, "a URL") {
                            self.url(url, env.value.span);
                            host.urls.push((Some(*name), url.to_string()));
                        }
                    }
                }
                _ => self.error(
                    Code::WrongType,
                    format!(
                        "a host is a URL or a table of URLs by environment, not {}",
                        e.value.type_name()
                    ),
                    e.value.span,
                    "here",
                ),
            }
            hosts.push(host);
        }
        let mut environments: Vec<&'static str> = ENVIRONMENTS
            .iter()
            .copied()
            .filter(|env| hosts.iter().any(|h| h.urls.iter().any(|(e, _)| *e == Some(*env))))
            .collect();
        if environments.is_empty() {
            environments.push("real");
        }
        for h in &hosts {
            for env in &environments {
                if !h.urls.iter().any(|(e, _)| e.is_none() || *e == Some(*env)) {
                    self.error(
                        Code::MissingKey,
                        format!("host `{}` has no URL for `{env}`", h.name),
                        h.span,
                        "this host",
                    );
                }
            }
        }
        (hosts, environments)
    }

    /// `https://`, or `http://` to this machine.
    fn url(&mut self, url: &str, span: Span) {
        let local = ["http://localhost", "http://127.0.0.1"].iter().any(|p| {
            url.strip_prefix(p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/']))
        });
        let host = url.strip_prefix("https://").unwrap_or("");
        if !(local || (!host.is_empty() && !host.starts_with('/'))) {
            self.error(
                Code::BadValue,
                format!("a host is an `https://` URL, or `http://` to localhost, not `{url}`"),
                span,
                "here",
            );
        }
    }
}

/// "HH:MM" as minutes from midnight, or with a sign as an offset from UTC.
pub fn minutes(text: &str, offset: bool) -> Option<i32> {
    let (sign, rest) = match (offset, text.as_bytes().first()) {
        (true, Some(b'+')) => (1, &text[1..]),
        (true, Some(b'-')) => (-1, &text[1..]),
        (true, _) => return None,
        (false, _) => (1, text),
    };
    let b = rest.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
        return None;
    }
    let hours: i32 = rest[..2].parse().ok()?;
    let mins: i32 = rest[3..].parse().ok()?;
    if mins > 59 || hours * 60 + mins > 24 * 60 {
        return None;
    }
    Some(sign * (hours * 60 + mins))
}

/// A character set spelled out from its characters and `A-Z` ranges.
fn characters(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if i + 2 < chars.len() && chars[i + 1] == '-' {
            if chars[i] > chars[i + 2] {
                return None;
            }
            out.extend(chars[i]..=chars[i + 2]);
            i += 3;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (!out.is_empty() && out.is_ascii()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{interval, minutes};
    use crate::diag::Code;
    use crate::spec::tests::{codes, sample_with};

    #[test]
    fn times_read_as_pyatl_reads_them() {
        assert_eq!(minutes("09:30", false), Some(570));
        assert_eq!(minutes("24:00", false), Some(1440));
        assert_eq!(minutes("-05:00", true), Some(-300));
        for bad in ["9:30", "24:01", "09:60", "0930"] {
            assert_eq!(minutes(bad, false), None, "{bad}");
        }
        assert_eq!(minutes("09:00", true), None);
    }

    #[test]
    fn an_interval_is_a_number_and_a_unit() {
        assert_eq!(interval("45m"), Some((45, "MINUTE")));
        assert_eq!(interval("3d"), Some((3, "DAY")));
        assert_eq!(interval("1mo"), Some((1, "MONTH")));
        for bad in ["", "m", "0m", "05m", "+5m", "5", "5M", "5분"] {
            assert_eq!(interval(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_market_is_checked() {
        let codes_of = |from: &str, to: &str| codes(&sample_with(from, to));
        assert_eq!(codes_of("country = \"US\"", "country = \"UK\""), [Code::UnknownValue]);
        assert_eq!(codes_of("close = \"16:00\"", "close = \"09:00\""), [Code::BadValue]);
        assert_eq!(codes_of("currency = \"USD\"", "currency = \"usd\""), [Code::BadValue]);
        assert_eq!(
            codes_of("intervals = [\"1m\", \"1d\"]", "intervals = [\"1m\"]"),
            [Code::NoDailyBars]
        );
        assert_eq!(
            codes_of("intervals = [\"1m\", \"1d\"]", "intervals = [\"1d\", \"2x\"]"),
            [Code::UnknownValue]
        );
    }

    #[test]
    fn hosts_are_https_for_every_environment() {
        let real = "rest = { real = \"https://api.sample.test\", demo = \"https://paper.sample.test\" }";
        assert_eq!(
            codes(&sample_with(
                real,
                "rest = { real = \"http://api.sample.test\", demo = \"https://p\" }"
            )),
            [Code::BadValue]
        );
        let data = "data = \"https://data.sample.test\"";
        assert_eq!(
            codes(&sample_with(data, "data = { real = \"https://data.sample.test\" }")),
            [Code::MissingKey]
        );
        assert!(codes(&sample_with(data, "data = \"http://localhost:5000\"")).is_empty());
    }

    #[test]
    fn options_have_a_type() {
        let opt = "account = { type = \"string\", required = true }";
        assert_eq!(
            codes(&sample_with(opt, "account = { required = true }")),
            [Code::MissingKey]
        );
        assert_eq!(
            codes(&sample_with(opt, "account = { type = \"map\" }")),
            [Code::UnknownValue]
        );
        assert_eq!(
            codes(&sample_with(opt, "account = { type = \"integer\", default = \"1\" }")),
            [Code::WrongType]
        );
        for bad in ["inf", "-inf", "nan"] {
            let text = sample_with("default = +1.5", &format!("default = {bad}"));
            assert_eq!(codes(&text), [Code::BadValue], "{bad}");
        }
        assert!(
            codes(&sample_with(
                opt,
                "account = { type = \"string\", choices = [\"a\"], default = \"a\" }"
            ))
            .is_empty()
        );
        assert_eq!(
            codes(&sample_with(
                opt,
                "account = { type = \"string\", choices = [\"a\"], default = \"b\" }"
            )),
            [Code::BadValue]
        );
    }
}
