//! Diagnostics with spans in the user's file, rendered as rustc does or as one JSON object per line.
//! Every diagnostic has a stable code, listed in `docs/reference/diagnostics.md`.

/// A byte range of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
}

impl From<std::ops::Range<usize>> for Span {
    fn from(r: std::ops::Range<usize>) -> Self {
        Span::new(r.start, r.end)
    }
}

macro_rules! codes {
    ($($variant:ident = $text:literal,)*) => {
        /// A diagnostic's stable code.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Code {
            $($variant,)*
        }

        impl Code {
            /// Every code, in the order of `docs/reference/diagnostics.md`.
            pub const ALL: &'static [Code] = &[$(Code::$variant,)*];

            /// The code as written in messages and in the JSON form.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Code::$variant => $text,)*
                }
            }
        }
    };
}

codes! {
    // The file.
    TomlSyntax = "toml-syntax",
    ApiArray = "api-array",
    WrongType = "wrong-type",
    UnknownKey = "unknown-key",
    MissingKey = "missing-key",
    UnknownValue = "unknown-value",
    BadValue = "bad-value",
    UnknownName = "unknown-name",
    NoDailyBars = "no-daily-bars",
    // Templates.
    BadPlaceholder = "bad-placeholder",
    UnknownPlaceholder = "unknown-placeholder",
    UnboundPlaceholder = "unbound-placeholder",
    AbsentValue = "absent-value",
    UnknownFormat = "unknown-format",
    // Calls.
    MissingOperation = "missing-operation",
    UnsafeMethod = "unsafe-method",
    MissingBinding = "missing-binding",
    NoSide = "no-side",
    TwoTables = "two-tables",
    // Replies.
    UnknownWord = "unknown-word",
    MissingWord = "missing-word",
    MissingFormat = "missing-format",
    Wildcard = "wildcard",
    OverlappingOutcomes = "overlapping-outcomes",
    MisplacedRefusal = "misplaced-refusal",
    NoNextPage = "no-next-page",
}

#[derive(Clone, Debug)]
pub struct Diag {
    pub code: Code,
    pub message: String,
    pub span: Span,
    pub label: String,
    pub notes: Vec<String>,
}

impl Diag {
    pub fn new(code: Code, message: impl Into<String>, span: Span, label: impl Into<String>) -> Self {
        Diag {
            code,
            message: message.into(),
            span,
            label: label.into(),
            notes: vec![],
        }
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

/// (line from 1, column from 1 in characters, line start, line end)
fn line_col(source: &str, offset: usize) -> (usize, usize, usize, usize) {
    let offset = boundary(source, offset);
    let start = source[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let end = source[offset..].find('\n').map(|i| offset + i).unwrap_or(source.len());
    let line = source[..start].matches('\n').count() + 1;
    let col = source[start..offset].chars().count() + 1;
    (line, col, start, end)
}

/// The largest character boundary at or below `i`.
fn boundary(source: &str, i: usize) -> usize {
    let mut i = i.min(source.len());
    while !source.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// A span made valid for `source`: inside it, on character boundaries, and not reversed.
pub fn clamp(span: Span, source: &str) -> Span {
    let start = boundary(source, span.start);
    Span::new(start, boundary(source, span.end).max(start))
}

/// Renders one diagnostic against `source`, naming `file`: `error[code]: message`, the line, a caret under the span.
pub fn render(d: &Diag, file: &str, source: &str) -> String {
    let span = clamp(d.span, source);
    let (line, col, start, end) = line_col(source, span.start);
    let pad = " ".repeat(line.to_string().len());
    let to = boundary(source, span.end.min(end).max(span.start));
    let marks = source[span.start..to].chars().count().max(1);
    let mut out = format!(
        "error[{}]: {}\n{pad}--> {}:{}:{}\n{pad} |\n{} | {}\n{pad} | {}{} {}\n",
        d.code.as_str(),
        d.message,
        file,
        line,
        col,
        line,
        &source[start..end],
        " ".repeat(col - 1),
        "^".repeat(marks),
        d.label
    );
    for n in &d.notes {
        out.push_str(&format!("{pad} = {n}\n"));
    }
    out
}

/// A string as a JSON string literal.
pub fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One diagnostic as a single-line JSON object; lines and columns count from 1, columns in characters, and `end` is
/// the position just past the span.
pub fn to_json(d: &Diag, file: &str, source: &str) -> String {
    let span = clamp(d.span, source);
    let (l1, c1, _, _) = line_col(source, span.start);
    let (l2, c2, _, _) = line_col(source, span.end);
    let notes: Vec<String> = d.notes.iter().map(|n| json_string(n)).collect();
    format!(
        "{{\"severity\":\"error\",\"code\":{},\"message\":{},\"file\":{},\"span\":{{\"start\":{{\"line\":{l1},\"column\":{c1}}},\"end\":{{\"line\":{l2},\"column\":{c2}}},\"byte_start\":{},\"byte_end\":{}}},\"label\":{},\"secondary\":[],\"notes\":[{}]}}",
        json_string(d.code.as_str()),
        json_string(&d.message),
        json_string(file),
        span.start,
        span.end,
        json_string(&d.label),
        notes.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_kebab_case() {
        let mut seen = std::collections::HashSet::new();
        for c in Code::ALL {
            let s = c.as_str();
            assert!(seen.insert(s), "{s} twice");
            assert!(s.chars().all(|ch| ch.is_ascii_lowercase() || ch == '-'), "{s}");
            assert!(!s.starts_with('-') && !s.ends_with('-') && !s.contains("--"), "{s}");
        }
    }

    #[test]
    fn render_points_at_the_span() {
        let source = "[place]\nmethod = \"GET\"\n";
        let d = Diag::new(Code::UnsafeMethod, "m", Span::new(17, 22), "here").note("a note");
        assert_eq!(
            render(&d, "api.toml", source),
            "error[unsafe-method]: m\n --> api.toml:2:10\n  |\n2 | method = \"GET\"\n  |          ^^^^^ here\n  = a note\n"
        );
    }

    #[test]
    fn json_counts_characters_and_clamps() {
        let source = "# \u{d55c}\nname = 1";
        let d = Diag::new(Code::WrongType, "say \"x\"", Span::new(13, 14), "l\tab");
        assert_eq!(
            to_json(&d, "a b.toml", source),
            "{\"severity\":\"error\",\"code\":\"wrong-type\",\"message\":\"say \\\"x\\\"\",\"file\":\"a b.toml\",\"span\":{\"start\":{\"line\":2,\"column\":8},\"end\":{\"line\":2,\"column\":9},\"byte_start\":13,\"byte_end\":14},\"label\":\"l\\tab\",\"secondary\":[],\"notes\":[]}"
        );
        assert_eq!(clamp(Span::new(3, 99), source), Span::new(2, source.len()));
        assert!(render(&d, "f", "").contains("--> f:1:1"));
    }
}
