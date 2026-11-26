//! 32 characters of a..p: the first 16 bytes of the SHA-256 of the extension's
//! public key, each nibble spelled as a letter.

use sha2::{Digest, Sha256};

pub(crate) const LENGTH: usize = 32;
const HASH_BYTES: usize = LENGTH / 2;
const ALPHABET: &[u8; 16] = b"abcdefghijklmnop";
const NIBBLE_BITS: u32 = 4;
const NIBBLE_MASK: u8 = 0xf;

#[must_use]
pub(crate) fn is_valid(value: &str) -> bool {
    let (Some(&first), Some(&last)) = (ALPHABET.first(), ALPHABET.last()) else {
        return false;
    };
    let (first, last) = (char::from(first), char::from(last));
    value.len() == LENGTH && value.chars().all(|letter| (first..=last).contains(&letter))
}

#[must_use]
pub(crate) fn from_public_key(public_key: &[u8]) -> String {
    let hash = Sha256::digest(public_key);
    let mut id = String::with_capacity(LENGTH);
    for &byte in hash.iter().take(HASH_BYTES) {
        id.extend(letter(byte >> NIBBLE_BITS));
        id.extend(letter(byte & NIBBLE_MASK));
    }
    id
}

fn letter(nibble: u8) -> Option<char> {
    ALPHABET
        .get(usize::from(nibble))
        .map(|&byte| char::from(byte))
}

#[cfg(test)]
mod tests {
    use crate::themes::package::extension_id::*;

    const PUBLIC_KEY: [u8; 3] = [1, 2, 3];

    const THEME_ID: &str = "aaaabbbbccccddddeeeeffffgggghhhh";

    #[test]
    fn extension_ids_are_thirty_two_letters_a_to_p() {
        assert!(is_valid(THEME_ID), "a..p, 32 long");
        assert!(!is_valid(&THEME_ID[..31]), "31 is too short");
        assert!(
            !is_valid(&format!("{}q", &THEME_ID[..31])),
            "q is not in the alphabet"
        );
        let from_key = from_public_key(&PUBLIC_KEY);
        assert!(is_valid(&from_key), "an id from a key is an id");
        assert_eq!(
            from_key,
            from_public_key(&PUBLIC_KEY),
            "the same key, the same id"
        );
    }
}
