//! Bytes as base64 text and back.

const PADDING: u8 = b'=';
const DIGIT_BITS: u32 = 6;
const DIGIT_MASK: u32 = 0x3F;
// Three bytes are four digits.
const GROUP_BYTES: usize = 3;
const GROUP_DIGITS: usize = 4;
const MAX_PADDING: usize = 2;

// The digits' values: the capitals, the small letters, the numbers, then two signs.
const FIRST_SMALL: u8 = 26;
const FIRST_NUMBER: u8 = 52;
const PLUS: u8 = 62;
const SLASH: u8 = 63;

fn digit_of(value: u8) -> u8 {
    match value {
        ..FIRST_SMALL => b'A' + value,
        FIRST_SMALL..FIRST_NUMBER => b'a' + (value - FIRST_SMALL),
        FIRST_NUMBER..PLUS => b'0' + (value - FIRST_NUMBER),
        PLUS => b'+',
        _ => b'/',
    }
}

fn value_of(digit: u8) -> Option<u8> {
    match digit {
        b'A'..=b'Z' => Some(digit - b'A'),
        b'a'..=b'z' => Some(digit - b'a' + FIRST_SMALL),
        b'0'..=b'9' => Some(digit - b'0' + FIRST_NUMBER),
        b'+' => Some(PLUS),
        b'/' => Some(SLASH),
        _ => None,
    }
}

fn low_byte(value: u32) -> u8 {
    let [low, ..] = value.to_le_bytes();
    low
}

/// `bytes` as base64, padded to whole groups.
pub(super) fn encode_base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(GROUP_BYTES) * GROUP_DIGITS);
    let mut pending = 0_u32;
    let mut pending_bits = 0;
    for byte in bytes {
        pending = (pending << u8::BITS) | u32::from(*byte);
        pending_bits += u8::BITS;
        while pending_bits >= DIGIT_BITS {
            pending_bits -= DIGIT_BITS;
            let value = low_byte((pending >> pending_bits) & DIGIT_MASK);
            text.push(char::from(digit_of(value)));
        }
    }
    if pending_bits > 0 {
        let value = low_byte((pending << (DIGIT_BITS - pending_bits)) & DIGIT_MASK);
        text.push(char::from(digit_of(value)));
    }
    while !text.len().is_multiple_of(GROUP_DIGITS) {
        text.push(char::from(PADDING));
    }
    text
}

/// Nothing when `text` is not base64.
pub(crate) fn decode_base64(text: &[u8]) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(GROUP_DIGITS) {
        return None;
    }
    let mut digits = text;
    while let Some(rest) = digits.strip_suffix(&[PADDING]) {
        digits = rest;
    }
    let is_overpadded = text.len() - digits.len() > MAX_PADDING;
    if is_overpadded {
        return None;
    }

    let mut bytes = Vec::with_capacity(text.len() / GROUP_DIGITS * GROUP_BYTES);
    let mut pending = 0_u32;
    let mut pending_bits = 0;
    for digit in digits {
        pending = (pending << DIGIT_BITS) | u32::from(value_of(*digit)?);
        pending_bits += DIGIT_BITS;
        let is_byte_whole = pending_bits >= u8::BITS;
        if is_byte_whole {
            pending_bits -= u8::BITS;
            bytes.push(low_byte(pending >> pending_bits));
        }
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of RFC 4648.
    const EXAMPLES: [(&str, &str); 7] = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];

    #[test]
    fn follows_the_examples() {
        for (text, encoded) in EXAMPLES {
            assert_eq!(encode_base64(text.as_bytes()), encoded);
            assert_eq!(
                decode_base64(encoded.as_bytes()).as_deref(),
                Some(text.as_bytes())
            );
        }
    }

    #[test]
    fn every_byte_comes_back() {
        let bytes: Vec<u8> = (0..=u8::MAX).collect();
        let encoded = encode_base64(&bytes);
        assert!(encoded.contains('+') && encoded.contains('/'));
        assert_eq!(decode_base64(encoded.as_bytes()), Some(bytes));
    }

    #[test]
    fn rejects_malformed_text() {
        let malformed: [(&[u8], &str); 5] = [
            (b"close", "not whole groups of four"),
            (b"Zg=a", "padding inside"),
            (b"Z===", "too much padding"),
            (b"Zm9\xFF", "a byte that is no digit"),
            (b"Zm 9", "a space"),
        ];
        for (text, what) in malformed {
            assert_eq!(decode_base64(text), None, "{what}");
        }
    }
}
