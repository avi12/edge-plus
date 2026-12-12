//! One row of the signature table: how a function, a site or a datum of offsets.h is
//! found again, and the body it stands on.

use std::collections::{HashMap, HashSet};

use crate::signatures::body::{body, containing_body, Body};
use crate::signatures::code::decoder::{opening_length, INSTRUCTION_SLACK};
use crate::signatures::code::references::RipReference;
use crate::signatures::probes::{
    target_pattern, Signer, DEFAULT_MAXIMUM_LENGTH, SITE_MAXIMUM_LENGTH,
};
use crate::signatures::source::features::FeatureBits;
use crate::signatures::source::format::{format_body_mask, format_entry, Row, RowKind};
use crate::signatures::source::offsets::{BaseName, OffsetEntry};
use crate::signatures::EntryKind;

/// How far a leaf thunk's body is read for its opening (it ends at its jump).
const THUNK_BODY_LIMIT: usize = 32;

/// What every row reads: the image, the references into the entries, and the rules.
pub(crate) struct TableContext<'context> {
    pub(crate) signer: Signer<'context>,
    pub(crate) references: HashMap<u32, Vec<RipReference>>,
    pub(crate) callers: HashMap<u32, Vec<u32>>,
    pub(crate) rules: Rules<'context>,
    pub(crate) neighbour_steps: Vec<i64>,
    pub(crate) base_name: BaseName,
}

/// What decides a row's key and features.
pub(crate) struct Rules<'rules> {
    /// The pinned value of each entry, by lower-case name.
    pub(crate) keys: &'rules HashMap<String, u32>,
    pub(crate) bits: &'rules FeatureBits,
    /// What each feature's code reaches, by lower-case base name.
    pub(crate) usage: &'rules HashMap<String, u32>,
    /// The entries a port left unplaced.
    pub(crate) unplaced: &'rules HashSet<String>,
}

/// One signed row and what the summary counts of it.
pub(crate) struct SignedEntry {
    pub(crate) line: String,
    pub(crate) mask_line: Option<String>,
    pub(crate) kind: EntryKind,
    pub(crate) row_kind: RowKind,
    pub(crate) features: u32,
    pub(crate) is_signed: bool,
    pub(crate) is_by_caller: bool,
    pub(crate) is_unplaced: bool,
}

/// What a kind's signing produced, before it is written as a row.
struct Outcome {
    line: String,
    row_kind: RowKind,
    body: Option<Body>,
    is_signed: bool,
    is_by_caller: bool,
}

/// The row of the `index`-th entry.
pub(crate) fn sign_entry(
    context: &TableContext<'_>,
    index: usize,
    entry: &OffsetEntry,
    kind: EntryKind,
) -> SignedEntry {
    let base = context.base_name.strip(&entry.name).to_lowercase();
    let usage = context.rules.usage.get(&base).copied().unwrap_or(0);
    let features = context.rules.bits.entry_features(
        &context.base_name.strip(&entry.name),
        entry.section.as_deref(),
    ) | usage;
    let pinned = context
        .rules
        .keys
        .get(&entry.name.to_lowercase())
        .copied()
        .unwrap_or(entry.rva);
    let mask_name = format!("kBodyMask{index}");
    let request = Request {
        context,
        entry,
        pinned,
        features,
        mask_name: &mask_name,
    };
    if context.rules.unplaced.contains(&entry.name) {
        let line = format_entry(&Row::bare(pinned, RowKind::Data, features, &entry.name));
        return SignedEntry {
            line,
            mask_line: None,
            kind,
            row_kind: RowKind::Data,
            features,
            is_signed: false,
            is_by_caller: false,
            is_unplaced: true,
        };
    }
    let signed = match kind {
        EntryKind::Function => request.function(),
        EntryKind::Site => request.site(),
        EntryKind::Data => request.data(),
    };
    SignedEntry {
        mask_line: format_body_mask(signed.body.as_ref(), &mask_name),
        line: signed.line,
        kind,
        row_kind: signed.row_kind,
        features,
        is_signed: signed.is_signed,
        is_by_caller: signed.is_by_caller,
        is_unplaced: false,
    }
}

/// One entry being signed.
struct Request<'request> {
    context: &'request TableContext<'request>,
    entry: &'request OffsetEntry,
    pinned: u32,
    features: u32,
    mask_name: &'request str,
}

impl Request<'_> {
    fn row(&self, kind: RowKind) -> Row<'_> {
        let mut row = Row::bare(self.pinned, kind, self.features, &self.entry.name);
        row.body_mask_name = self.mask_name;
        row
    }

    fn signer(&self) -> &Signer<'_> {
        &self.context.signer
    }

    fn function(&self) -> Outcome {
        let rva = self.entry.rva;
        let image = self.signer().image;
        let probes = self.signer().probes(rva, DEFAULT_MAXIMUM_LENGTH);
        let size = image.function_end(rva).map_or(0, |end| end - rva);
        let body = body(image, rva, size, 0, true);
        if !probes.is_empty() {
            let mut row = self.row(RowKind::Function);
            row.size = size;
            row.probes = &probes;
            row.body = body.as_ref();
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Function,
                body,
                is_signed: true,
                is_by_caller: false,
            };
        }
        let Some(host) = self.signer().find_callee_host(&self.context.callers, rva) else {
            let mut row = self.row(RowKind::Function);
            row.size = size;
            row.body = body.as_ref();
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Function,
                body,
                is_signed: false,
                is_by_caller: false,
            };
        };
        let pattern = target_pattern(image, rva);
        let mut row = self.row(RowKind::Callee);
        row.size = host.size;
        row.operand_offset = host.operand_offset;
        row.probes = &host.probes;
        row.target_size = size;
        row.target_pattern = &pattern;
        row.body = body.as_ref();
        Outcome {
            line: format_entry(&row),
            row_kind: RowKind::Callee,
            body,
            is_signed: true,
            is_by_caller: true,
        }
    }

    fn site(&self) -> Outcome {
        let rva = self.entry.rva;
        let image = self.signer().image;
        let mut body = containing_body(image, rva);
        let probes: Vec<_> = self
            .signer()
            .probes(rva, SITE_MAXIMUM_LENGTH)
            .into_iter()
            .filter(|probe| probe.offset == 0)
            .collect();
        if !probes.is_empty() {
            let mut row = self.row(RowKind::Site);
            row.probes = &probes;
            row.body = body.as_ref();
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Site,
                body,
                is_signed: true,
                is_by_caller: false,
            };
        }
        // A leaf thunk has no unwind entry, so it reads as a site; it can still be the
        // target of a call. Its body is its opening, up to its jump.
        if let Some(host) = self.signer().find_callee_host(&self.context.callers, rva) {
            if body.is_none() {
                let opening = image.read(rva, THUNK_BODY_LIMIT + INSTRUCTION_SLACK);
                let thunk_length =
                    u32::try_from(opening_length(opening, THUNK_BODY_LIMIT)).unwrap_or(0);
                body = crate::signatures::body::body(image, rva, thunk_length, 0, false);
            }
            let pattern = target_pattern(image, rva);
            let mut row = self.row(RowKind::Callee);
            row.size = host.size;
            row.operand_offset = host.operand_offset;
            row.probes = &host.probes;
            row.target_pattern = &pattern;
            row.body = body.as_ref();
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Callee,
                body,
                is_signed: true,
                is_by_caller: true,
            };
        }
        self.inside(body)
    }

    /// Cold code and return addresses: a fixed distance into the function that holds
    /// them, when that function has a signature.
    fn inside(&self, body: Option<Body>) -> Outcome {
        let rva = self.entry.rva;
        let image = self.signer().image;
        let start = image.function_start(rva);
        let inside =
            start.map_or_default(|start| self.signer().probes(start, DEFAULT_MAXIMUM_LENGTH));
        let (Some(start), false) = (start, inside.is_empty()) else {
            let mut row = self.row(RowKind::Site);
            row.body = body.as_ref();
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Site,
                body,
                is_signed: false,
                is_by_caller: false,
            };
        };
        let mut row = self.row(RowKind::Inside);
        row.size = image.function_end(rva).map_or(0, |end| end - start);
        row.operand_offset = rva - start;
        row.probes = &inside;
        row.body = body.as_ref();
        Outcome {
            line: format_entry(&row),
            row_kind: RowKind::Inside,
            body,
            is_signed: true,
            is_by_caller: false,
        }
    }

    fn data(&self) -> Outcome {
        let rva = self.entry.rva;
        let found = self.context.neighbour_steps.iter().find_map(|step| {
            let neighbour = u32::try_from(i64::from(rva) + step).ok()?;
            let host = self
                .signer()
                .find_data_host(&self.context.references, neighbour)?;
            Some((host, -step))
        });
        let Some((host, delta)) = found else {
            let row = Row::bare(self.pinned, RowKind::Data, self.features, &self.entry.name);
            return Outcome {
                line: format_entry(&row),
                row_kind: RowKind::Data,
                body: None,
                is_signed: false,
                is_by_caller: false,
            };
        };
        let body = body(self.signer().image, host.start, host.size, 0, true);
        let mut row = self.row(RowKind::Data);
        row.size = host.size;
        row.operand_offset = host.operand_offset;
        row.operand_extra = host.operand_extra;
        row.probes = &host.probes;
        row.data_delta = delta;
        row.body = body.as_ref();
        Outcome {
            line: format_entry(&row),
            row_kind: RowKind::Data,
            body,
            is_signed: true,
            is_by_caller: false,
        }
    }
}
