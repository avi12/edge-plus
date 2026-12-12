//! A small JSON value for the measurement report, written the way PowerShell's
//! `ConvertTo-Json` lays it out (two-space indent, keys in insertion order).

use std::fmt::Write as _;

const INDENT: &str = "  ";

/// A JSON value whose objects keep their keys in order.
pub(crate) enum Json {
    Null,
    Integer(u64),
    Number(f64),
    Text(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn text(value: &str) -> Self {
        Self::Text(value.to_owned())
    }

    pub(crate) fn count(value: usize) -> Self {
        Self::Integer(u64::try_from(value).unwrap_or(u64::MAX))
    }

    pub(crate) fn optional(value: Option<String>) -> Self {
        value.map_or(Self::Null, Self::Text)
    }

    pub(crate) fn object<const COUNT: usize>(fields: [(&str, Self); COUNT]) -> Self {
        Self::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    /// The value as indented text.
    pub(crate) fn pretty(&self) -> String {
        let mut text = String::new();
        self.write(&mut text, 0);
        text.push('\n');
        text
    }

    fn write(&self, text: &mut String, depth: usize) {
        match self {
            Self::Null => text.push_str("null"),
            Self::Integer(value) => {
                let _ = write!(text, "{value}");
            }
            Self::Number(value) => {
                let _ = write!(text, "{value}");
            }
            Self::Text(value) => write_string(text, value),
            Self::Array(items) => {
                write_block(
                    text,
                    depth,
                    ('[', ']'),
                    items.iter().map(|item| (None, item)),
                );
            }
            Self::Object(fields) => {
                let fields = fields
                    .iter()
                    .map(|(key, value)| (Some(key.as_str()), value));
                write_block(text, depth, ('{', '}'), fields);
            }
        }
    }
}

fn write_block<'item>(
    text: &mut String,
    depth: usize,
    brackets: (char, char),
    items: impl ExactSizeIterator<Item = (Option<&'item str>, &'item Json)>,
) {
    if items.len() == 0 {
        text.push(brackets.0);
        text.push(brackets.1);
        return;
    }
    text.push(brackets.0);
    for (index, (key, value)) in items.enumerate() {
        if index > 0 {
            text.push(',');
        }
        text.push('\n');
        text.push_str(&INDENT.repeat(depth + 1));
        if let Some(key) = key {
            write_string(text, key);
            text.push_str(": ");
        }
        value.write(text, depth + 1);
    }
    text.push('\n');
    text.push_str(&INDENT.repeat(depth));
    text.push(brackets.1);
}

fn write_string(text: &mut String, value: &str) {
    text.push('"');
    for character in value.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                let _ = write!(text, "\\u{:04x}", u32::from(control));
            }
            other => text.push(other),
        }
    }
    text.push('"');
}
