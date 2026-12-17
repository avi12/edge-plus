//! JSON as Windows writes it: Edge's own files, a manifest saved by a Windows
//! editor and a settings file saved by PowerShell 5 may start with a UTF-8
//! byte-order mark, which `serde_json` refuses. The one place that mark is
//! skipped; it reads no files and decides no defaults.

use serde::de::DeserializeOwned;

const BYTE_ORDER_MARK: char = '\u{feff}';
const UTF8_BYTE_ORDER_MARK: &[u8] = &[0xef, 0xbb, 0xbf];

/// `text` as JSON, past a leading byte-order mark.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> serde_json::Result<T> {
    serde_json::from_str(text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text))
}

/// `bytes` past a leading UTF-8 byte-order mark, for a reader that takes bytes.
pub(crate) fn without_byte_order_mark(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(UTF8_BYTE_ORDER_MARK).unwrap_or(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_a_leading_byte_order_mark() {
        let value: serde_json::Value = parse("\u{feff}{\"on\":true}").unwrap();
        assert_eq!(value["on"], true);
        assert_eq!(without_byte_order_mark("\u{feff}{}".as_bytes()), b"{}");
        assert_eq!(without_byte_order_mark(b"{}"), b"{}");
    }
}
