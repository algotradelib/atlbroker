//! A TOML document as a tree with spans, keys in source order.

use crate::diag::{Code, Diag, Span};
use ::toml::Spanned;
use ::toml::de::{DeTable, DeValue};

#[derive(Debug, Clone)]
pub enum Kind {
    Str(String),
    Int(i64),
    Float,
    Bool(bool),
    Array(Vec<Node>),
    Table(Vec<Entry>),
    Datetime,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub key: String,
    pub key_span: Span,
    pub value: Node,
}

#[derive(Debug, Clone)]
pub struct Node {
    pub span: Span,
    pub kind: Kind,
}

impl Node {
    pub fn type_name(&self) -> &'static str {
        match self.kind {
            Kind::Str(_) => "a string",
            Kind::Int(_) => "an integer",
            Kind::Float => "a float",
            Kind::Bool(_) => "a boolean",
            Kind::Array(_) => "an array",
            Kind::Table(_) => "a table",
            Kind::Datetime => "a date-time",
        }
    }

    pub fn entries(&self) -> Option<&[Entry]> {
        match &self.kind {
            Kind::Table(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.entries()?.iter().find(|e| e.key == key)
    }
}

/// Parses a document; its root is a table.
pub fn parse(source: &str) -> Result<Node, Diag> {
    match DeTable::parse(source) {
        Ok(table) => Ok(convert_table(table)),
        Err(error) => {
            let span = error.span().map(Span::from).unwrap_or_default();
            Err(Diag::new(Code::TomlSyntax, error.message().to_string(), span, "here"))
        }
    }
}

fn convert_table(table: Spanned<DeTable<'_>>) -> Node {
    let span = table.span().into();
    let entries = table
        .into_inner()
        .into_iter()
        .map(|(key, value)| Entry {
            key_span: key.span().into(),
            key: key.into_inner().into_owned(),
            value: convert(value),
        })
        .collect();
    Node {
        span,
        kind: Kind::Table(entries),
    }
}

fn convert(value: Spanned<DeValue<'_>>) -> Node {
    let range = value.span();
    let kind = match value.into_inner() {
        DeValue::String(s) => Kind::Str(s.into_owned()),
        DeValue::Integer(i) => {
            let text = i.as_str().replace('_', "");
            Kind::Int(i64::from_str_radix(&text, i.radix()).unwrap_or(i64::MAX))
        }
        DeValue::Float(_) => Kind::Float,
        DeValue::Boolean(b) => Kind::Bool(b),
        DeValue::Datetime(_) => Kind::Datetime,
        DeValue::Array(array) => Kind::Array(array.iter().cloned().map(convert).collect()),
        DeValue::Table(table) => return convert_table(Spanned::new(range, table)),
    };
    Node {
        span: range.into(),
        kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_their_order_and_spans() {
        let source = "b = 1\n[a]\nx = \"s\"\n";
        let root = parse(source).unwrap();
        let keys: Vec<&str> = root.entries().unwrap().iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["b", "a"]);
        let x = root.get("a").unwrap().value.get("x").unwrap();
        assert_eq!(&source[x.key_span.start..x.key_span.end], "x");
        assert_eq!(&source[x.value.span.start..x.value.span.end], "\"s\"");
    }

    #[test]
    fn a_syntax_error_has_a_span() {
        let d = parse("a = \n").unwrap_err();
        assert_eq!(d.code, Code::TomlSyntax);
        assert!(d.span.start <= 5);
    }
}
