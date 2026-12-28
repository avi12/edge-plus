//! The whole characters of UTF-16 text, in which one outside the basic plane (an emoji) takes two
//! units.

use std::ops::RangeInclusive;

const LEADING_SURROGATES: RangeInclusive<u16> = 0xD800..=0xDBFF;
const TRAILING_SURROGATES: RangeInclusive<u16> = 0xDC00..=0xDFFF;

/// A character of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodePoint {
    /// Its number in Unicode.
    pub value: u32,
    /// In UTF-16 units.
    pub length: usize,
}

/// Whether `index` stands between the two units of one character.
pub fn is_inside_character(text: &[u16], index: usize) -> bool {
    let before = index.checked_sub(1).and_then(|before| text.get(before));
    let (Some(before), Some(after)) = (before, text.get(index)) else {
        return false;
    };
    LEADING_SURROGATES.contains(before) && TRAILING_SURROGATES.contains(after)
}

/// The characters of `text` in order. Half a surrogate pair stands for itself.
pub fn code_points(text: &[u16]) -> impl Iterator<Item = CodePoint> + '_ {
    char::decode_utf16(text.iter().copied()).map(|decoded| match decoded {
        Ok(character) => CodePoint {
            value: u32::from(character),
            length: character.len_utf16(),
        },
        Err(half) => CodePoint {
            value: u32::from(half.unpaired_surrogate()),
            length: 1,
        },
    })
}

/// The character `unit` is by itself; none for half a surrogate pair.
pub(crate) fn character_of(unit: u16) -> Option<char> {
    char::from_u32(u32::from(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_characters_and_halves() {
        let text: Vec<u16> = "a\u{1F600}".encode_utf16().collect();
        let letter = CodePoint {
            value: u32::from('a'),
            length: 1,
        };
        let face = CodePoint {
            value: 0x1F600,
            length: 2,
        };
        let half = CodePoint {
            value: 0xD83D,
            length: 1,
        };
        assert_eq!(code_points(&text).collect::<Vec<_>>(), [letter, face]);
        assert_eq!(code_points(&text[..2]).collect::<Vec<_>>(), [letter, half]);
    }

    #[test]
    fn between_the_halves_of_a_face() {
        let text: Vec<u16> = "a\u{1F600}".encode_utf16().collect();
        let inside: Vec<bool> = (0..=4).map(|i| is_inside_character(&text, i)).collect();
        assert_eq!(inside, [false, false, true, false, false]);
    }
}
