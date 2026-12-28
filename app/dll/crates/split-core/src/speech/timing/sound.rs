//! The sounds a word is made of, guessed from its letters. Rough on purpose: enough to tell a
//! vowel from an s or a silence, in any script, without knowing the language.

mod east_asian;
mod letters;

use letters::Letter;

/// A kind of sound, called after the letter it is mostly written with.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Sound {
    Aah,
    Ehh,
    Eee,
    Ohh,
    Ooh,
    Emm,
    Enn,
    Ell,
    Arr,
    Bee,
    Dee,
    Gee,
    Pea,
    Tea,
    Kay,
    Ess,
    Shh,
    Zed,
    Eff,
    Vee,
    The,
    Hah,
    Way,
    Yeh,
    Ach,
    /// Some sound: of a digit, a Chinese character, a script without a table.
    Unknown,
    /// A vowel that Hebrew, Arabic and Hindi don't write.
    Unwritten,
}

impl Sound {
    pub(super) fn is_vowel(self) -> bool {
        matches!(
            self,
            Self::Aah
                | Self::Ehh
                | Self::Eee
                | Self::Ohh
                | Self::Ooh
                | Self::Unknown
                | Self::Unwritten
        )
    }
}

/// Two letters that are one sound, or another one than alone.
fn sounds_of_pair(first: char, second: char) -> Option<&'static [Sound]> {
    Some(match (first, second) {
        ('s' | 'c', 'h') => &[Sound::Shh],
        ('t', 'h') => &[Sound::The],
        ('p', 'h') => &[Sound::Eff],
        ('c', 'k') => &[Sound::Kay],
        ('q', 'u') => &[Sound::Kay, Sound::Way],
        ('o', 'u' | 'o') => &[Sound::Ooh],
        ('e', 'e') => &[Sound::Eee],
        ('n', 'g') => &[Sound::Enn],
        _ => return None,
    })
}

/// The sounds of a word in UTF-16, at least one.
pub(super) fn sounds_of(word: &[u16]) -> Vec<Sound> {
    let mut letters = char::decode_utf16(word.iter().copied())
        .map(|letter| letter.unwrap_or(char::REPLACEMENT_CHARACTER))
        .flat_map(char::to_lowercase)
        .peekable();
    let mut sounds: Vec<Sound> = Vec::with_capacity(word.len().saturating_mul(2));
    // Whether a vowel may follow that isn't written.
    let mut is_vowel_open = false;
    while let Some(letter) = letters.next() {
        let pair = letters
            .peek()
            .and_then(|second| sounds_of_pair(letter, *second));
        if let Some(pair) = pair {
            letters.next();
            sounds.extend(pair);
            is_vowel_open = false;
            continue;
        }
        if let Some(syllable) = east_asian::sounds_of_hangul(letter) {
            sounds.extend(syllable);
            is_vowel_open = false;
            continue;
        }
        match letters::read(letter) {
            Letter::Sounds(said) => {
                sounds.extend(said);
                is_vowel_open = false;
            }
            Letter::Consonant(said) => {
                if is_vowel_open {
                    sounds.push(Sound::Unwritten);
                }
                sounds.extend(said);
                is_vowel_open = true;
            }
            Letter::VowelSign(vowel) => {
                sounds.push(vowel);
                is_vowel_open = false;
            }
            Letter::NoVowel => is_vowel_open = false,
            Letter::Silent => {}
        }
    }
    // Letters that are written twice are one sound.
    sounds.dedup_by(|next, sound| next == sound && *sound != Sound::Unknown);
    if sounds.is_empty() {
        sounds.push(Sound::Unknown);
    }
    sounds
}

#[cfg(test)]
mod tests {
    use super::*;
    use Sound::{
        Aah, Arr, Eee, Ehh, Enn, Ess, Hah, Kay, Ohh, Ooh, Shh, Tea, Unknown, Unwritten, Vee, Way,
    };

    fn sounds(word: &str) -> Vec<Sound> {
        sounds_of(&word.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn letters_pairs_and_doubles() {
        assert_eq!(sounds("Chess"), [Shh, Ehh, Ess]);
        assert_eq!(sounds("queen"), [Kay, Way, Eee, Enn]);
        assert_eq!(sounds("été"), [Ehh, Tea, Ehh]);
    }

    #[test]
    fn other_scripts() {
        assert_eq!(sounds("нет"), [Enn, Ehh, Tea]);
        assert_eq!(sounds("ναι"), [Enn, Aah, Eee]);
        assert_eq!(sounds("さかな"), [Ess, Aah, Kay, Aah, Enn, Aah]);
        assert_eq!(sounds("サカナ"), sounds("さかな"));
        assert_eq!(sounds("きょう"), [Kay, Eee, Ohh, Ooh]);
        assert_eq!(sounds("한"), [Hah, Aah, Enn]);
    }

    #[test]
    fn vowels_that_are_not_written() {
        assert_eq!(sounds("כתר"), [Kay, Unwritten, Tea, Unwritten, Arr]);
        assert_eq!(sounds("शहर"), [Shh, Unwritten, Hah, Unwritten, Arr]);
        assert_eq!(sounds("ती"), [Tea, Eee]);
        assert_eq!(sounds("स्त"), [Ess, Tea]);
        assert_eq!(sounds("יש"), [Eee, Shh]);
    }

    #[test]
    fn anything_has_a_sound() {
        assert_eq!(sounds("家"), [Unknown, Unknown]);
        assert_eq!(sounds("7"), [Unknown; 4]);
        assert_eq!(sounds("…"), [Unknown]);
        assert_eq!(sounds("\u{1F600}"), [Unknown]);
        assert_eq!(sounds_of(&[0xD800]), [Unknown]);
        assert_eq!(sounds("ve"), [Vee, Ehh]);
    }
}
