//! What a single letter sounds like, whatever the language.

use super::{Sound, east_asian};
use Sound::{
    Aah, Ach, Arr, Bee, Dee, Eee, Eff, Ehh, Ell, Emm, Enn, Ess, Gee, Hah, Kay, Ohh, Ooh, Pea, Shh,
    Tea, The, Unknown, Unwritten, Vee, Way, Yeh, Zed,
};

/// What a letter says.
pub(super) enum Letter {
    /// These sounds.
    Sounds(&'static [Sound]),
    /// A consonant of a script that leaves out vowels: one may follow it.
    Consonant(&'static [Sound]),
    /// The vowel of the consonant before it.
    VowelSign(Sound),
    /// The consonant before it has no vowel.
    NoVowel,
    /// No sound of its own.
    Silent,
}

/// A letter in lower case.
pub(super) fn read(letter: char) -> Letter {
    let said = latin(letter)
        .or_else(|| cyrillic(letter))
        .or_else(|| greek(letter))
        .or_else(|| east_asian::sounds_of_kana(letter));
    if let Some(said) = said {
        return Letter::Sounds(said);
    }
    if let Some(letter) = hebrew(letter)
        .or_else(|| arabic(letter))
        .or_else(|| devanagari(letter))
    {
        return letter;
    }
    if letter.is_numeric() {
        return Letter::Sounds(&[Unknown; 4]);
    }
    if letter.is_alphabetic() && letter != 'ー' {
        return Letter::Sounds(&[Unknown; 2]);
    }
    Letter::Silent
}

/// With the accents of Europe, Turkey and Vietnam.
fn latin(letter: char) -> Option<&'static [Sound]> {
    Some(match letter {
        'a' | 'à'..='å' | 'ā' | 'ă' | 'ą' | 'ạ'..='ặ' => &[Aah],
        'e' | 'æ' | 'œ' | 'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ'..='ệ' => {
            &[Ehh]
        }
        'i' | 'ì'..='ï' | 'ĩ' | 'ī' | 'į' | 'ı' | 'ỉ' | 'ị' | 'y' | 'ý' | 'ÿ' | 'ỳ'..='ỹ' => {
            &[Eee]
        }
        'o' | 'ò'..='ö' | 'ø' | 'ō' | 'ő' | 'ơ' | 'ọ'..='ợ' => &[Ohh],
        'u' | 'ù'..='ü' | 'ũ' | 'ū' | 'ů' | 'ű' | 'ų' | 'ư' | 'ụ'..='ự' => &[Ooh],
        'b' => &[Bee],
        'c' | 'k' | 'q' | 'ķ' => &[Kay],
        'd' | 'đ' | 'ď' => &[Dee],
        'f' => &[Eff],
        'g' | 'ğ' | 'ģ' => &[Gee],
        'h' => &[Hah],
        'j' | 'š' | 'ş' | 'ș' | 'ś' | 'č' | 'ć' | 'ž' | 'ż' | 'ź' => &[Shh],
        'l' | 'ĺ' | 'ļ' | 'ľ' => &[Ell],
        'm' => &[Emm],
        'n' | 'ñ' | 'ń' | 'ņ' | 'ň' => &[Enn],
        'p' => &[Pea],
        'r' | 'ŕ' | 'ř' => &[Arr],
        's' | 'ß' | 'ç' => &[Ess],
        't' | 'ţ' | 'ț' | 'ť' => &[Tea],
        'ð' | 'þ' => &[The],
        'v' => &[Vee],
        'w' | 'ł' => &[Way],
        'x' => &[Kay, Ess],
        'z' => &[Zed],
        _ => return None,
    })
}

fn cyrillic(letter: char) -> Option<&'static [Sound]> {
    Some(match letter {
        'а' => &[Aah],
        'б' => &[Bee],
        'в' => &[Vee],
        'г' | 'ґ' => &[Gee],
        'д' => &[Dee],
        'е' | 'э' | 'є' => &[Ehh],
        'ё' | 'о' => &[Ohh],
        'ж' | 'ч' | 'ш' | 'щ' | 'ђ' | 'ћ' | 'џ' => &[Shh],
        'з' | 'ѕ' => &[Zed],
        'и' | 'ы' | 'і' | 'ї' => &[Eee],
        'й' | 'ј' => &[Yeh],
        'к' | 'ќ' => &[Kay],
        'л' | 'љ' => &[Ell],
        'м' => &[Emm],
        'н' | 'њ' => &[Enn],
        'п' => &[Pea],
        'р' => &[Arr],
        'с' => &[Ess],
        'т' => &[Tea],
        'у' | 'ў' => &[Ooh],
        'ф' => &[Eff],
        'х' => &[Ach],
        'ц' => &[Tea, Ess],
        'ю' => &[Yeh, Ooh],
        'я' => &[Yeh, Aah],
        _ => return None,
    })
}

fn greek(letter: char) -> Option<&'static [Sound]> {
    Some(match letter {
        'α' | 'ά' => &[Aah],
        'β' => &[Vee],
        'γ' => &[Gee],
        'δ' | 'θ' => &[The],
        'ε' | 'έ' => &[Ehh],
        'ζ' => &[Zed],
        'η' | 'ή' | 'ι' | 'ί' | 'ϊ' | 'ΐ' | 'υ' | 'ύ' | 'ϋ' | 'ΰ' => &[Eee],
        'κ' => &[Kay],
        'λ' => &[Ell],
        'μ' => &[Emm],
        'ν' => &[Enn],
        'ξ' => &[Kay, Ess],
        'ο' | 'ό' | 'ω' | 'ώ' => &[Ohh],
        'π' => &[Pea],
        'ρ' => &[Arr],
        'σ' | 'ς' => &[Ess],
        'τ' => &[Tea],
        'φ' => &[Eff],
        'χ' => &[Ach],
        'ψ' => &[Pea, Ess],
        _ => return None,
    })
}

fn hebrew(letter: char) -> Option<Letter> {
    // Letters that mostly stand for a vowel leave no room for another.
    Some(match letter {
        'ו' => Letter::Sounds(&[Vee]),
        'י' => Letter::Sounds(&[Eee]),
        'א' | 'ע' => Letter::Sounds(&[Unwritten]),
        'ב' => Letter::Consonant(&[Vee]),
        'ג' => Letter::Consonant(&[Gee]),
        'ד' => Letter::Consonant(&[Dee]),
        'ה' => Letter::Consonant(&[Hah]),
        'ז' => Letter::Consonant(&[Zed]),
        'ח' | 'ך' => Letter::Consonant(&[Ach]),
        'ט' | 'ת' => Letter::Consonant(&[Tea]),
        'ל' => Letter::Consonant(&[Ell]),
        'מ' | 'ם' => Letter::Consonant(&[Emm]),
        'נ' | 'ן' => Letter::Consonant(&[Enn]),
        'ס' => Letter::Consonant(&[Ess]),
        'פ' | 'ף' => Letter::Consonant(&[Pea]),
        'צ' | 'ץ' => Letter::Consonant(&[Tea, Ess]),
        'כ' | 'ק' => Letter::Consonant(&[Kay]),
        'ר' => Letter::Consonant(&[Arr]),
        'ש' => Letter::Consonant(&[Shh]),
        // Vowel points say what the letters above leave open.
        '\u{591}'..='\u{5C7}' => Letter::Silent,
        _ => return None,
    })
}

fn arabic(letter: char) -> Option<Letter> {
    Some(match letter {
        'ا' | 'أ' | 'آ' | 'ٱ' | 'ى' | 'ة' => Letter::Sounds(&[Aah]),
        'إ' | 'ي' | 'ی' => Letter::Sounds(&[Eee]),
        'و' | 'ؤ' => Letter::Sounds(&[Ooh]),
        'ع' => Letter::Consonant(&[Aah]),
        'ئ' => Letter::Consonant(&[Eee]),
        'ب' => Letter::Consonant(&[Bee]),
        'ت' | 'ط' => Letter::Consonant(&[Tea]),
        'ث' => Letter::Consonant(&[The]),
        'ج' | 'ش' | 'چ' => Letter::Consonant(&[Shh]),
        'ح' | 'ه' => Letter::Consonant(&[Hah]),
        'خ' => Letter::Consonant(&[Ach]),
        'د' | 'ض' => Letter::Consonant(&[Dee]),
        'ذ' | 'ز' | 'ظ' => Letter::Consonant(&[Zed]),
        'ر' => Letter::Consonant(&[Arr]),
        'س' | 'ص' => Letter::Consonant(&[Ess]),
        'غ' | 'گ' => Letter::Consonant(&[Gee]),
        'ف' => Letter::Consonant(&[Eff]),
        'ق' | 'ك' | 'ک' => Letter::Consonant(&[Kay]),
        'ل' => Letter::Consonant(&[Ell]),
        'م' => Letter::Consonant(&[Emm]),
        'ن' => Letter::Consonant(&[Enn]),
        'پ' => Letter::Consonant(&[Pea]),
        'ء' | '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | 'ـ' => Letter::Silent,
        _ => return None,
    })
}

fn devanagari(letter: char) -> Option<Letter> {
    Some(match letter {
        'अ' | 'आ' => Letter::Sounds(&[Aah]),
        'इ' | 'ई' | 'ऋ' => Letter::Sounds(&[Eee]),
        'उ' | 'ऊ' => Letter::Sounds(&[Ooh]),
        'ए' | 'ऐ' => Letter::Sounds(&[Ehh]),
        'ओ' | 'औ' => Letter::Sounds(&[Ohh]),
        'क' | 'ख' => Letter::Consonant(&[Kay]),
        'ग' | 'घ' => Letter::Consonant(&[Gee]),
        'ङ' | 'ञ' | 'ण' | 'न' => Letter::Consonant(&[Enn]),
        'च' | 'छ' | 'ज' | 'झ' | 'श' | 'ष' => Letter::Consonant(&[Shh]),
        'ट' | 'ठ' | 'त' | 'थ' => Letter::Consonant(&[Tea]),
        'ड' | 'ढ' | 'द' | 'ध' => Letter::Consonant(&[Dee]),
        'प' => Letter::Consonant(&[Pea]),
        'फ' => Letter::Consonant(&[Eff]),
        'ब' | 'भ' => Letter::Consonant(&[Bee]),
        'म' => Letter::Consonant(&[Emm]),
        'य' => Letter::Consonant(&[Yeh]),
        'र' => Letter::Consonant(&[Arr]),
        'ल' => Letter::Consonant(&[Ell]),
        'व' => Letter::Consonant(&[Vee]),
        'स' => Letter::Consonant(&[Ess]),
        'ह' => Letter::Consonant(&[Hah]),
        'ा' => Letter::VowelSign(Aah),
        'ि' | 'ी' | 'ृ' => Letter::VowelSign(Eee),
        'ु' | 'ू' => Letter::VowelSign(Ooh),
        'े' | 'ै' => Letter::VowelSign(Ehh),
        'ो' | 'ौ' => Letter::VowelSign(Ohh),
        '्' => Letter::NoVowel,
        '\u{93C}' | 'ं' | 'ँ' | 'ः' => Letter::Silent,
        _ => return None,
    })
}
