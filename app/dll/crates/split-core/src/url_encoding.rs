//! Texts inside an address or a form.

/// How many characters a byte may take.
const LONGEST_ESCAPE: usize = 3;

/// Room for `text` whatever is in it, so that adding it moves nothing to another place in memory.
pub(crate) const fn room_for(text: &str) -> usize {
    text.len() * LONGEST_ESCAPE
}

fn hex_digit(value: u8) -> char {
    const FIRST_LETTER: u8 = 10;
    char::from(match value {
        ..FIRST_LETTER => b'0' + value,
        _ => b'A' + (value - FIRST_LETTER),
    })
}

/// Adds `text` to `target`, every byte of it escaped that can mean something else there.
pub(crate) fn push_percent_encoded(target: &mut String, text: &str) {
    const HEX_DIGIT_BITS: u32 = 4;
    const LOW_DIGIT_MASK: u8 = 0x0F;
    for byte in text.bytes() {
        let is_plain = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.');
        if is_plain {
            target.push(char::from(byte));
            continue;
        }
        target.push('%');
        target.push(hex_digit(byte >> HEX_DIGIT_BITS));
        target.push(hex_digit(byte & LOW_DIGIT_MASK));
    }
}

/// `text` as [`push_percent_encoded`] writes it.
pub(crate) fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    push_percent_encoded(&mut encoded, text);
    encoded
}

/// The names and values as a query or a form has them. It is written in one place in memory.
pub(crate) fn form_of(parameters: &[(&str, &str)]) -> String {
    let room = parameters
        .iter()
        .map(|(name, value)| room_for(name) + room_for(value) + "&=".len())
        .sum();
    let mut form = String::with_capacity(room);
    for (name, value) in parameters {
        if !form.is_empty() {
            form.push('&');
        }
        push_percent_encoded(&mut form, name);
        form.push('=');
        push_percent_encoded(&mut form, value);
    }
    form
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_can_not_leave_its_place() {
        let form = form_of(&[("f.req", "[[\"a&b=\u{e9}\"]]"), ("at", "x:1 +")]);
        assert_eq!(
            form,
            "f.req=%5B%5B%22a%26b%3D%C3%A9%22%5D%5D&at=x%3A1%20%2B"
        );
        assert_eq!(form_of(&[]), "");
    }
}
