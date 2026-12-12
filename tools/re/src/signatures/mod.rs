//! The signature table: finding offsets.h's entries in another build of msedge.dll.

pub(crate) mod body;
pub(crate) mod code;
pub(crate) mod probes;
pub(crate) mod source;

use crate::binary::image::PeImage;

/// What an offsets.h entry is, per the image's own exception table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryKind {
    /// The exact start of a function the exception table lists.
    Function,
    /// Inside code: a patch site or a cold-code address.
    Site,
    /// Outside code: a vtable, a global, a table.
    Data,
}

impl EntryKind {
    pub(crate) const ALL: [Self; 3] = [Self::Function, Self::Site, Self::Data];

    pub(crate) fn classify(image: &PeImage, rva: u32) -> Self {
        if image.function_start_set.contains(&rva) {
            return Self::Function;
        }
        if image.is_code(rva) {
            return Self::Site;
        }
        Self::Data
    }

    /// Lower case, as the summaries and reports write it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Site => "site",
            Self::Data => "data",
        }
    }
}
