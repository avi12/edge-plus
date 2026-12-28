//! A text as the service is asked for it. Every place in it stays the same.

use super::words::code_points::character_of;

const SPACE: u16 = 0x20;

/// `text` with a space for each quotation mark. The service counts the marks as words of their own
/// when it tells what is being said, and so leaves out as many words of the sentence.
pub fn spoken_text_of(text: &[u16]) -> Vec<u16> {
    let blank_unsaid_mark = |(index, unit): (usize, &u16)| {
        let is_unsaid = character_of(*unit).is_some_and(is_quotation_mark)
            && !is_quotation_mark_said(text, index);
        if is_unsaid { SPACE } else { *unit }
    };
    text.iter().enumerate().map(blank_unsaid_mark).collect()
}

fn is_quotation_mark(character: char) -> bool {
    matches!(
        character,
        '"' | '\u{201C}'..='\u{201F}' | '\u{AB}' | '\u{BB}' | '\u{300C}'..='\u{300F}'
    )
}

/// Whether `mark` makes a Hebrew abbreviation of the letters around it, and so is part of the word.
pub(crate) fn is_abbreviation_mark(before: char, mark: char, after: char) -> bool {
    is_quotation_mark(mark) && is_hebrew_letter(before) && is_hebrew_letter(after)
}

/// Whether the mark at `index` is part of what is said: it makes a Hebrew abbreviation of the
/// letters around it, or inches of the number before it.
fn is_quotation_mark_said(text: &[u16], index: usize) -> bool {
    let character_at = |index: usize| text.get(index).copied().and_then(character_of);
    let Some(before) = index.checked_sub(1).and_then(character_at) else {
        return false;
    };
    let Some(mark) = character_at(index) else {
        return false;
    };
    let is_inches = mark == '"' && before.is_ascii_digit();
    let is_in_abbreviation =
        character_at(index + 1).is_some_and(|after| is_abbreviation_mark(before, mark, after));
    is_inches || is_in_abbreviation
}

fn is_hebrew_letter(character: char) -> bool {
    ('\u{5D0}'..='\u{5EA}').contains(&character)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spoken(text: &str) -> String {
        let text: Vec<u16> = text.encode_utf16().collect();
        let spoken = spoken_text_of(&text);
        assert_eq!(spoken.len(), text.len(), "every place stays the same");
        String::from_utf16(&spoken).unwrap()
    }

    #[test]
    fn blanks_quotes() {
        assert_eq!(
            spoken("\u{201C}Yes,\u{201D} he said, \"no.\""),
            " Yes,  he said,  no. "
        );
        assert_eq!(spoken("\u{AB}Oui\u{BB} \u{201E}Ja\u{201C}"), " Oui   Ja ");
        assert_eq!(
            spoken("\u{5F7C}\u{300C}\u{4ECA}\u{300D}\u{3068}"),
            "\u{5F7C} \u{4ECA} \u{3068}"
        );
        assert_eq!(spoken("\"\""), "  ");
    }

    #[test]
    fn keeps_what_is_said() {
        for text in [
            "",
            "it's \u{2018}so\u{2019}",
            "a 5\" pipe",
            "\u{5E6}\u{5D4}\"\u{5DC}",
        ] {
            assert_eq!(spoken(text), text);
        }
        assert_eq!(
            spoken("\"\u{5E6}\u{5D4}\u{201D}\u{5DC}\""),
            " \u{5E6}\u{5D4}\u{201D}\u{5DC} ",
            "an abbreviation with a curly mark, in quotes"
        );
    }
}
