//! An instruction's shape: its text with absolute targets blanked, so two builds of
//! one function compare equal where only addresses moved. Listings are compared as
//! interned shape ids, so the alignment compares integers.

use std::collections::HashMap;

use regex::Regex;

use crate::disasm::instructions::Decoded;
use crate::error::Result;

const FULL_ADDRESS_PATTERN: &str = "[0-9A-Fa-f]{16}h";
const IMAGE_ADDRESS_PATTERN: &str = "1[0-9A-Fa-f]{8}h";
const BLANK: &str = "T";

/// Blanks targets, and gives each distinct shape a small id.
pub(crate) struct Shaper {
    full_address: Regex,
    image_address: Regex,
    ids: HashMap<String, u32>,
}

impl Shaper {
    pub(crate) fn new() -> Result<Self> {
        Ok(Self {
            full_address: Regex::new(FULL_ADDRESS_PATTERN)?,
            image_address: Regex::new(IMAGE_ADDRESS_PATTERN)?,
            ids: HashMap::new(),
        })
    }

    /// The instruction text with call, jump and RIP targets blanked.
    pub(crate) fn shape(&self, text: &str) -> String {
        let blanked = self.full_address.replace_all(text, BLANK);
        self.image_address.replace_all(&blanked, BLANK).into_owned()
    }

    /// The shape ids of a listing.
    pub(crate) fn shape_ids(&mut self, listing: &[Decoded]) -> Vec<u32> {
        listing
            .iter()
            .map(|instruction| {
                let shape = self.shape(&instruction.text);
                let next = u32::try_from(self.ids.len()).unwrap_or(u32::MAX);
                *self.ids.entry(shape).or_insert(next)
            })
            .collect()
    }
}
