//! The tab-separated inputs of the matching commands: queries (`name<TAB>hexRva`) and
//! anchors (known `oldRva<TAB>newRva` function pairs) that bound where a match may be.

use std::path::Path;

use crate::error::Result;
use crate::text::{parse_hex_rva, read_lines};

/// One query: a name and an RVA in the old build, as written.
pub(crate) struct Query {
    pub(crate) name: String,
    pub(crate) rva_text: String,
    pub(crate) rva: u32,
}

/// Every row with a name and an RVA; others are skipped.
pub(crate) fn read_queries(path: &Path) -> Result<Vec<Query>> {
    let mut queries = Vec::new();
    for row in read_lines(path)? {
        let mut cells = row.split('\t');
        let (Some(name), Some(rva_text)) = (cells.next(), cells.next()) else {
            continue;
        };
        queries.push(Query {
            name: name.to_owned(),
            rva_text: rva_text.to_owned(),
            rva: parse_hex_rva(rva_text)?,
        });
    }
    Ok(queries)
}

/// Every `old<TAB>new` pair of a file, in file order.
pub(crate) fn read_pairs(path: &Path) -> Result<Vec<(u32, u32)>> {
    let mut pairs = Vec::new();
    for row in read_lines(path)? {
        let mut cells = row.trim().split('\t');
        let (Some(old), Some(new)) = (cells.next(), cells.next()) else {
            continue;
        };
        pairs.push((parse_hex_rva(old)?, parse_hex_rva(new)?));
    }
    Ok(pairs)
}

/// Known old -> new function pairs, sorted by old RVA.
pub(crate) struct Anchors(Vec<(u32, u32)>);

impl Anchors {
    pub(crate) fn read(path: Option<&Path>) -> Result<Self> {
        let mut pairs = match path {
            Some(path) => read_pairs(path)?,
            None => Vec::new(),
        };
        pairs.sort_by_key(|(old, _)| *old);
        Ok(Self(pairs))
    }

    /// The new-build range a function at old `start` must lie in: from the new RVA of
    /// the nearest anchor at or below it to that of the first anchor above it.
    pub(crate) fn bounds(&self, start: u32) -> (u32, u32) {
        let mut low = 0;
        let mut high = u32::MAX;
        for &(old, new) in &self.0 {
            if old <= start {
                low = new;
            }
            let is_first_above = old > start && high == u32::MAX;
            if is_first_above {
                high = new;
            }
        }
        (low, high)
    }
}
