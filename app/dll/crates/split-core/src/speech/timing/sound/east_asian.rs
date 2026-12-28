//! Kana and Hangul, whose signs are syllables.

use super::Sound;
use Sound::{
    Aah, Bee, Dee, Eee, Eff, Ehh, Emm, Enn, Ess, Gee, Hah, Kay, Ohh, Ooh, Pea, Shh, Tea, Vee, Way,
    Yeh, Zed,
};

/// From a katakana to the hiragana of the same syllable.
const KATAKANA_TO_HIRAGANA: u32 = 0x60;

/// The sounds of a hiragana or katakana; none for another character.
pub(super) fn sounds_of_kana(kana: char) -> Option<&'static [Sound]> {
    let hiragana = match kana {
        'ァ'..='ヶ' => char::from_u32(u32::from(kana).wrapping_sub(KATAKANA_TO_HIRAGANA))?,
        _ => kana,
    };
    Some(match hiragana {
        'あ' | 'ぁ' | 'ゃ' => &[Aah],
        'い' | 'ぃ' => &[Eee],
        'う' | 'ぅ' | 'ゅ' => &[Ooh],
        'え' | 'ぇ' => &[Ehh],
        'お' | 'ぉ' | 'ょ' | 'を' => &[Ohh],
        'か' | 'ゕ' => &[Kay, Aah],
        'き' => &[Kay, Eee],
        'く' => &[Kay, Ooh],
        'け' | 'ゖ' => &[Kay, Ehh],
        'こ' => &[Kay, Ohh],
        'が' => &[Gee, Aah],
        'ぎ' => &[Gee, Eee],
        'ぐ' => &[Gee, Ooh],
        'げ' => &[Gee, Ehh],
        'ご' => &[Gee, Ohh],
        'さ' => &[Ess, Aah],
        'し' | 'ち' | 'じ' => &[Shh, Eee],
        'す' => &[Ess, Ooh],
        'せ' => &[Ess, Ehh],
        'そ' => &[Ess, Ohh],
        'ざ' => &[Zed, Aah],
        'ず' => &[Zed, Ooh],
        'ぜ' => &[Zed, Ehh],
        'ぞ' => &[Zed, Ohh],
        'た' => &[Tea, Aah],
        'つ' => &[Tea, Ess, Ooh],
        'て' => &[Tea, Ehh],
        'と' => &[Tea, Ohh],
        'だ' => &[Dee, Aah],
        'ぢ' => &[Dee, Eee],
        'づ' => &[Dee, Ooh],
        'で' => &[Dee, Ehh],
        'ど' => &[Dee, Ohh],
        'な' => &[Enn, Aah],
        'に' => &[Enn, Eee],
        'ぬ' => &[Enn, Ooh],
        'ね' => &[Enn, Ehh],
        'の' => &[Enn, Ohh],
        'は' => &[Hah, Aah],
        'ひ' => &[Hah, Eee],
        'ふ' => &[Eff, Ooh],
        'へ' => &[Hah, Ehh],
        'ほ' => &[Hah, Ohh],
        'ば' => &[Bee, Aah],
        'び' => &[Bee, Eee],
        'ぶ' => &[Bee, Ooh],
        'べ' => &[Bee, Ehh],
        'ぼ' => &[Bee, Ohh],
        'ぱ' => &[Pea, Aah],
        'ぴ' => &[Pea, Eee],
        'ぷ' => &[Pea, Ooh],
        'ぺ' => &[Pea, Ehh],
        'ぽ' => &[Pea, Ohh],
        'ま' => &[Emm, Aah],
        'み' => &[Emm, Eee],
        'む' => &[Emm, Ooh],
        'め' => &[Emm, Ehh],
        'も' => &[Emm, Ohh],
        'や' => &[Yeh, Aah],
        'ゆ' => &[Yeh, Ooh],
        'よ' => &[Yeh, Ohh],
        'ら' => &[Sound::Arr, Aah],
        'り' => &[Sound::Arr, Eee],
        'る' => &[Sound::Arr, Ooh],
        'れ' => &[Sound::Arr, Ehh],
        'ろ' => &[Sound::Arr, Ohh],
        'わ' | 'ゎ' => &[Way, Aah],
        'ん' => &[Enn],
        // A held consonant: a short silence, like that of a t.
        'っ' => &[Tea],
        'ゔ' => &[Vee, Ooh],
        _ => return None,
    })
}

const FIRST_HANGUL: u32 = 0xAC00;
const LAST_HANGUL: u32 = 0xD7A3;
const VOWEL_COUNT: u32 = 21;
/// None is one of them.
const LAST_CONSONANT_COUNT: u32 = 28;

/// The sounds of a Korean syllable; none for another character. Its number in Unicode is made of
/// those of its first consonant, its vowel and its last consonant.
pub(super) fn sounds_of_hangul(syllable: char) -> Option<impl Iterator<Item = Sound>> {
    let number = u32::from(syllable);
    if !(FIRST_HANGUL..=LAST_HANGUL).contains(&number) {
        return None;
    }
    let number = number.wrapping_sub(FIRST_HANGUL);
    let first = match number / (VOWEL_COUNT * LAST_CONSONANT_COUNT) {
        0 | 1 | 15 => Some(Kay),
        2 => Some(Enn),
        3 | 4 | 16 => Some(Tea),
        5 => Some(Sound::Arr),
        6 => Some(Emm),
        7 | 8 | 17 => Some(Pea),
        9 | 10 => Some(Ess),
        11 => None,
        12..=14 => Some(Shh),
        _ => Some(Hah),
    };
    let vowel = match number / LAST_CONSONANT_COUNT % VOWEL_COUNT {
        0 | 2 => Aah,
        1 | 3 | 5 | 7 => Ehh,
        4 | 6 | 8 | 12 => Ohh,
        9 | 10 | 14..=16 => Way,
        11 | 19 | 20 => Eee,
        _ => Ooh,
    };
    let last = (!number.is_multiple_of(LAST_CONSONANT_COUNT)).then_some(Enn);
    Some(first.into_iter().chain([vowel]).chain(last))
}
