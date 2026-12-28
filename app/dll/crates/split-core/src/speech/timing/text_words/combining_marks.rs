//! The signs written on or under a letter: accents, tones, vowels and vowel killers.
//!
//! The std counts only some of them as alphabetic, and a word goes on after the others too.

use std::cmp::Ordering;
use std::ops::RangeInclusive;

/// Unicode's nonspacing and spacing marks (Mn and Mc) of the scripts people read, in order. Marks
/// with only letters, digits and free places between them share a range: whoever asks has asked
/// `char::is_alphanumeric` before. Made from Unicode's character database; the variation selectors
/// and the signs for symbols are left out, since they follow emoji and not letters.
const MARKS: [RangeInclusive<char>; 75] = [
    '\u{300}'..='\u{36F}',
    '\u{483}'..='\u{487}',
    '\u{591}'..='\u{5BD}',
    '\u{5BF}'..='\u{5BF}',
    '\u{5C1}'..='\u{5C2}',
    '\u{5C4}'..='\u{5C5}',
    '\u{5C7}'..='\u{5C7}',
    '\u{610}'..='\u{61A}',
    '\u{64B}'..='\u{65F}',
    '\u{670}'..='\u{670}',
    '\u{6D6}'..='\u{6DC}',
    '\u{6DF}'..='\u{6E8}',
    '\u{6EA}'..='\u{6ED}',
    '\u{711}'..='\u{7F3}',
    '\u{7FD}'..='\u{7FD}',
    '\u{816}'..='\u{82D}',
    '\u{859}'..='\u{85B}',
    '\u{898}'..='\u{8E1}',
    '\u{8E3}'..='\u{963}',
    '\u{981}'..='\u{9E3}',
    '\u{9FE}'..='\u{A75}',
    '\u{A81}'..='\u{AE3}',
    '\u{AFA}'..='\u{B63}',
    '\u{B82}'..='\u{BD7}',
    '\u{C00}'..='\u{C63}',
    '\u{C81}'..='\u{C83}',
    '\u{CBC}'..='\u{D4D}',
    '\u{D57}'..='\u{D63}',
    '\u{D81}'..='\u{DF3}',
    '\u{E31}'..='\u{E3A}',
    '\u{E47}'..='\u{E4E}',
    '\u{EB1}'..='\u{ECE}',
    '\u{F18}'..='\u{F19}',
    '\u{F35}'..='\u{F35}',
    '\u{F37}'..='\u{F37}',
    '\u{F39}'..='\u{F39}',
    '\u{F3E}'..='\u{F84}',
    '\u{F86}'..='\u{FBC}',
    '\u{FC6}'..='\u{FC6}',
    '\u{102B}'..='\u{103E}',
    '\u{1056}'..='\u{109D}',
    '\u{135D}'..='\u{135F}',
    '\u{1712}'..='\u{1734}',
    '\u{1752}'..='\u{17D3}',
    '\u{17DD}'..='\u{17DD}',
    '\u{180B}'..='\u{180D}',
    '\u{180F}'..='\u{18A9}',
    '\u{1920}'..='\u{193B}',
    '\u{1A17}'..='\u{1A1B}',
    '\u{1A55}'..='\u{1A7F}',
    '\u{1AB0}'..='\u{1ABD}',
    '\u{1ABF}'..='\u{1ACE}',
    '\u{1B00}'..='\u{1B44}',
    '\u{1B6B}'..='\u{1B73}',
    '\u{1B80}'..='\u{1BF3}',
    '\u{1C24}'..='\u{1C37}',
    '\u{1CD0}'..='\u{1CD2}',
    '\u{1CD4}'..='\u{1CF9}',
    '\u{1DC0}'..='\u{1DFF}',
    '\u{302A}'..='\u{302F}',
    '\u{3099}'..='\u{309A}',
    '\u{A802}'..='\u{A827}',
    '\u{A82C}'..='\u{A82C}',
    '\u{A880}'..='\u{A8C5}',
    '\u{A8E0}'..='\u{A8F1}',
    '\u{A8FF}'..='\u{A92D}',
    '\u{A947}'..='\u{A953}',
    '\u{A980}'..='\u{A9C0}',
    '\u{A9E5}'..='\u{AA4D}',
    '\u{AA7B}'..='\u{AAC1}',
    '\u{AAEB}'..='\u{AAEF}',
    '\u{AAF5}'..='\u{AAF6}',
    '\u{ABE3}'..='\u{ABEA}',
    '\u{ABEC}'..='\u{ABED}',
    '\u{FE20}'..='\u{FE2F}',
];

/// Whether `character` is such a sign, `character` not being a letter or a digit.
pub(super) fn is_combining_mark(character: char) -> bool {
    MARKS
        .binary_search_by(|marks| {
            if *marks.end() < character {
                Ordering::Less
            } else if *marks.start() > character {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ranges_are_in_order() {
        assert!(MARKS.iter().all(|marks| marks.start() <= marks.end()));
        assert!(MARKS.is_sorted_by(|marks, next| marks.end() < next.start()));
    }

    #[test]
    fn tells_marks_from_punctuation() {
        for mark in [
            '\u{301}', '\u{E48}', '\u{9CD}', '\u{BCD}', '\u{94D}', '\u{64B}',
        ] {
            assert!(is_combining_mark(mark), "{mark:?}");
        }
        for other in [
            ' ', '.', '\u{5BE}', '\u{964}', '\u{E4F}', '\u{61F}', '\u{FE0F}',
        ] {
            assert!(!is_combining_mark(other), "{other:?}");
        }
    }
}
