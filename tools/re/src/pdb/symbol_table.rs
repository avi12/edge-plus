//! The symbols of one msedge.dll build, read from the "rva size name" listing that
//! `export-symbols` writes, indexed by name and by address. `port-offsets` asks it
//! where a name moved and which function owns an address.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

/// A symbol-less region (cold code) would otherwise be "owned" by whatever symbol
/// precedes it, megabytes away: no owner.
const MAXIMUM_OWNER_EXTENT: u64 = 0x10_0000;

/// One symbol of a name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    pub(crate) rva: u64,
    pub(crate) size: u64,
}

/// One symbol at an address.
#[derive(Clone, Debug)]
pub(crate) struct NamedSize {
    pub(crate) size: u64,
    pub(crate) name: String,
}

/// The symbol whose extent covers an address.
pub(crate) struct Owner {
    pub(crate) start: u64,
}

/// One build's symbols.
pub(crate) struct SymbolTable {
    by_name: HashMap<String, Vec<Placement>>,
    by_address: HashMap<u64, Vec<NamedSize>>,
    starts: Vec<u64>,
}

impl SymbolTable {
    pub(crate) fn read(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .map_err(|error| Error::new(format!("{}: {error}", path.display())))?;
        let mut by_name: HashMap<String, Vec<Placement>> = HashMap::new();
        let mut by_address: HashMap<u64, Vec<NamedSize>> = HashMap::new();
        let mut distinct = BTreeSet::new();
        for line in text.lines() {
            let mut fields = line.splitn(3, '\t');
            let (Some(rva), Some(size), Some(name)) = (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let rva = u64::from_str_radix(rva, 16)?;
            let size: u64 = size.parse()?;
            by_name
                .entry(name.to_owned())
                .or_default()
                .push(Placement { rva, size });
            by_address.entry(rva).or_default().push(NamedSize {
                size,
                name: name.to_owned(),
            });
            distinct.insert(rva);
        }
        for group in by_name.values_mut() {
            group.sort_by_key(|placement| (placement.rva, placement.size));
        }
        Ok(Self {
            by_name,
            by_address,
            starts: distinct.into_iter().collect(),
        })
    }

    /// Every symbol of that name, by address; empty when the build has none.
    pub(crate) fn with_name(&self, name: &str) -> &[Placement] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }

    /// Every symbol starting at the address; empty when none does.
    pub(crate) fn starting_at(&self, rva: u64) -> &[NamedSize] {
        self.by_address.get(&rva).map_or(&[], Vec::as_slice)
    }

    fn largest_size_at(&self, rva: u64) -> u64 {
        self.starting_at(rva)
            .iter()
            .map(|symbol| symbol.size)
            .max()
            .unwrap_or(0)
    }

    /// The size recorded for a function, else the gap to the next symbol.
    pub(crate) fn extent(&self, start: u64) -> u64 {
        let size = self.largest_size_at(start);
        if size != 0 {
            return size;
        }
        let Ok(position) = self.starts.binary_search(&start) else {
            return 0;
        };
        self.starts.get(position + 1).map_or(0, |next| next - start)
    }

    /// The nearest symbol start at or below the address whose extent covers it.
    pub(crate) fn owner_of(&self, rva: u64) -> Option<Owner> {
        let position = self
            .starts
            .partition_point(|&start| start <= rva)
            .checked_sub(1)?;
        let start = *self.starts.get(position)?;
        let size = self.largest_size_at(start);
        let end = if size != 0 {
            start + size
        } else {
            self.starts.get(position + 1).copied().unwrap_or(start + 1)
        };
        let is_owned = rva < end && end - start <= MAXIMUM_OWNER_EXTENT;
        is_owned.then_some(Owner { start })
    }

    pub(crate) fn has_symbol_at(&self, rva: u64) -> bool {
        self.by_address.contains_key(&rva)
    }
}
