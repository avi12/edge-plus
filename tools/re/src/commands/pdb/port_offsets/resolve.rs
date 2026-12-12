//! Where an old RVA is in the new build: by symbol, or by its place inside a function,
//! each vote with a confidence.

use std::fmt::Write as _;

use crate::binary::image::PeImage;
use crate::disasm::instructions::instructions;
use crate::pdb::symbol_table::{NamedSize, SymbolTable};
use crate::text::limit_text;

const SHAPE_BYTES: usize = 96;
const SHAPE_LENGTH: usize = 12;
const SYMBOL_LABEL_LIMIT: usize = 60;
const OWNER_LABEL_LIMIT: usize = 50;
const INSTRUCTION_SLACK: usize = 16;

/// How an RVA was placed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Method {
    Symbol,
    SymbolSize,
    SymbolRank,
    FunctionDisplacement,
    Manual,
    None,
    Unresolved,
}

impl Method {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Symbol => "symbol",
            Self::SymbolSize => "symbol+size",
            Self::SymbolRank => "symbol+rank",
            Self::FunctionDisplacement => "func+disp",
            Self::Manual => "manual",
            Self::None => "none",
            Self::Unresolved => "unresolved",
        }
    }
}

/// How sure a placement is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Confidence {
    High,
    Medium,
    Low,
    None,
    Verified,
}

impl Confidence {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::None => "none",
            Self::Verified => "verified",
        }
    }
}

/// Where an entry goes in the new build, if anywhere, and why.
#[derive(Clone, Debug)]
pub(crate) struct Placed {
    pub(crate) rva: Option<u64>,
    pub(crate) method: Method,
    pub(crate) confidence: Confidence,
    pub(crate) note: String,
}

impl Placed {
    fn new(rva: Option<u64>, method: Method, confidence: Confidence, note: String) -> Self {
        Self {
            rva,
            method,
            confidence,
            note,
        }
    }
}

/// One name's vote for where the old RVA moved to.
struct Vote {
    candidate: u64,
    kind: Method,
    is_same_size: bool,
    count: usize,
}

/// `0x...` lower case.
pub(crate) fn format_rva(rva: u64) -> String {
    format!("0x{rva:x}")
}

/// Both builds' symbols and, when present, their images.
pub(crate) struct Resolver<'port> {
    pub(crate) old: &'port SymbolTable,
    pub(crate) new: &'port SymbolTable,
    pub(crate) new_image: &'port PeImage,
    pub(crate) old_image: Option<&'port PeImage>,
}

fn rva32(rva: u64) -> u32 {
    u32::try_from(rva).unwrap_or(u32::MAX)
}

/// The mnemonics of the first instructions at `start`.
fn shape(image: &PeImage, start: u64) -> String {
    let listing = instructions(image, rva32(start), SHAPE_BYTES);
    let mnemonics: Vec<&str> = listing
        .iter()
        .take(SHAPE_LENGTH)
        .map(|instruction| instruction.mnemonic.as_str())
        .collect();
    mnemonics.join(" ")
}

fn lands_on_instruction(image: &PeImage, start: u64, displacement: u64) -> bool {
    let length = usize::try_from(displacement).unwrap_or(0) + INSTRUCTION_SLACK;
    instructions(image, rva32(start), length)
        .iter()
        .any(|instruction| u64::from(instruction.rva) == start + displacement)
}

impl Resolver<'_> {
    pub(crate) fn resolve(&self, old_rva: u64) -> Placed {
        let names = self.old.starting_at(old_rva);
        let mut notes = Vec::new();
        let votes = self.symbol_votes(names, old_rva, &mut notes);
        if !votes.is_empty() {
            return self.resolve_by_symbol(&votes, names, old_rva, notes);
        }
        if names.is_empty() {
            if let Some(owner) = self.old.owner_of(old_rva) {
                return self.resolve_inside_owner(old_rva, owner.start);
            }
        }
        let why = if notes.is_empty() {
            "no symbol".to_owned()
        } else {
            notes.join("; ")
        };
        Placed::new(None, Method::None, Confidence::None, why)
    }

    fn symbol_vote(
        &self,
        symbol: &NamedSize,
        old_rva: u64,
        notes: &mut Vec<String>,
    ) -> Option<(u64, Method, bool)> {
        let size = symbol.size;
        let label = limit_text(&symbol.name, SYMBOL_LABEL_LIMIT);
        let old_group = self.old.with_name(&symbol.name);
        let new_group = self.new.with_name(&symbol.name);
        let Some(first_new) = new_group.first() else {
            notes.push(format!("{label}: gone"));
            return None;
        };
        let is_unique = old_group.len() == 1 && new_group.len() == 1;
        if is_unique {
            return Some((first_new.rva, Method::Symbol, size == first_new.size));
        }
        let same_size_old: Vec<_> = old_group
            .iter()
            .filter(|placement| placement.size == size)
            .collect();
        let same_size_new: Vec<_> = new_group
            .iter()
            .filter(|placement| placement.size == size)
            .collect();
        // An overloaded or folded name: its size picks the same function.
        let is_picked_by_size = same_size_old.len() == 1 && same_size_new.len() == 1 && size != 0;
        if let (true, Some(picked)) = (is_picked_by_size, same_size_new.first()) {
            return Some((picked.rva, Method::SymbolSize, true));
        }
        if old_group.len() != new_group.len() {
            notes.push(format!(
                "{label}: {} before, {} now",
                old_group.len(),
                new_group.len()
            ));
            return None;
        }
        let rank = old_group
            .iter()
            .rposition(|placement| placement.rva == old_rva && placement.size == size)
            .unwrap_or(0);
        let ranked = new_group.get(rank)?;
        Some((ranked.rva, Method::SymbolRank, size == ranked.size))
    }

    fn symbol_votes(
        &self,
        names: &[NamedSize],
        old_rva: u64,
        notes: &mut Vec<String>,
    ) -> Vec<Vote> {
        let mut votes: Vec<Vote> = Vec::new();
        for symbol in names {
            let Some((candidate, kind, is_same_size)) = self.symbol_vote(symbol, old_rva, notes)
            else {
                continue;
            };
            let known = votes.iter_mut().find(|vote| {
                vote.candidate == candidate
                    && vote.kind == kind
                    && vote.is_same_size == is_same_size
            });
            match known {
                Some(vote) => vote.count += 1,
                None => votes.push(Vote {
                    candidate,
                    kind,
                    is_same_size,
                    count: 1,
                }),
            }
        }
        votes
    }

    /// The name still exists but the body grew or shrank, or its opening instructions
    /// changed: the code a hook or a struct offset was reversed from has changed.
    fn resolve_by_symbol(
        &self,
        votes: &[Vote],
        names: &[NamedSize],
        old_rva: u64,
        mut notes: Vec<String>,
    ) -> Placed {
        let mut ranked: Vec<&Vote> = votes.iter().collect();
        ranked.sort_by_key(|vote| std::cmp::Reverse(vote.count));
        let Some(best) = ranked.first() else {
            return Placed::new(None, Method::None, Confidence::None, String::new());
        };
        let mut candidates: Vec<u64> = votes.iter().map(|vote| vote.candidate).collect();
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.len() != 1 {
            let shown: Vec<String> = candidates
                .iter()
                .map(|&candidate| format_rva(candidate))
                .collect();
            return Placed::new(
                None,
                best.kind,
                Confidence::None,
                format!("names disagree: {}", shown.join(", ")),
            );
        }
        let mut confidence = vote_confidence(best, &mut notes);
        let old_extent = names.iter().map(|symbol| symbol.size).max().unwrap_or(0);
        let new_extent = self.new.extent(best.candidate);
        let has_changed_extent = old_extent != 0 && new_extent != 0 && old_extent != new_extent;
        if has_changed_extent {
            confidence = Confidence::Low;
            notes.push(format!("size {old_extent}->{new_extent}"));
        }
        let is_sized = names.first().is_some_and(|symbol| symbol.size != 0);
        let has_changed_shape = match (self.old_image, is_sized) {
            (Some(old_image), true) => {
                shape(old_image, old_rva) != shape(self.new_image, best.candidate)
            }
            _ => false,
        };
        if has_changed_shape {
            confidence = Confidence::Low;
            notes.push("opening instructions differ".to_owned());
        }
        Placed::new(
            Some(best.candidate),
            best.kind,
            confidence,
            notes.join("; "),
        )
    }

    /// A patch site inside a function: place the owning function, then carry the
    /// displacement over.
    fn resolve_inside_owner(&self, old_rva: u64, owner: u64) -> Placed {
        let displacement = old_rva - owner;
        let owner_name = self
            .old
            .starting_at(owner)
            .first()
            .map_or("", |symbol| symbol.name.as_str());
        let owner_label = limit_text(owner_name, OWNER_LABEL_LIMIT);
        let placed = self.resolve(owner);
        let Some(placed_rva) = placed.rva else {
            let note = format!("owner {owner_label}: {}", placed.note);
            return Placed::new(None, Method::FunctionDisplacement, Confidence::None, note);
        };
        let mut confidence = placed.confidence;
        let mut note = placed.note;
        let new_size = self.new.extent(placed_rva);
        let old_size = self.old.extent(owner);
        if old_size != new_size {
            confidence = Confidence::Low;
            let _ = write!(note, "; owner size {old_size}->{new_size}");
        } else if confidence == Confidence::High {
            confidence = Confidence::Medium;
        }
        // A patched immediate or displacement byte is legitimate, but only the DLL's own
        // byte check can vouch for it.
        if !lands_on_instruction(self.new_image, placed_rva, displacement) {
            note.push_str("; inside an instruction (patched operand)");
            confidence = Confidence::Low;
        }
        let note = format!("in {owner_label} +0x{displacement:x} {note}");
        Placed::new(
            Some(placed_rva + displacement),
            Method::FunctionDisplacement,
            confidence,
            note,
        )
    }
}

fn vote_confidence(best: &Vote, notes: &mut Vec<String>) -> Confidence {
    let is_exact_symbol = best.kind == Method::Symbol || best.kind == Method::SymbolSize;
    if is_exact_symbol && best.is_same_size {
        return Confidence::High;
    }
    if best.kind == Method::Symbol {
        notes.push("size changed".to_owned());
        return Confidence::Medium;
    }
    if best.is_same_size {
        return Confidence::Medium;
    }
    Confidence::Low
}

/// A hand-verified placement: "NAME=0xNEW:why".
pub(crate) fn read_override(specification: &str) -> Option<(String, Placed)> {
    let (name, placement) = specification.split_once('=')?;
    let (rva, why) = placement.split_once(':').unwrap_or((placement, ""));
    let rva = u64::from_str_radix(rva.get(2..)?, 16).ok()?;
    Some((
        name.to_owned(),
        Placed::new(
            Some(rva),
            Method::Manual,
            Confidence::Verified,
            why.to_owned(),
        ),
    ))
}
