//! One row of the signature table: how a function, a site or a datum of offsets.h is
//! found again, and the body it stands on.

use std::collections::{HashMap, HashSet};

use crate::signatures::body::{body, containing_body, Body};
use crate::signatures::code::decoder::{opening_length, INSTRUCTION_SLACK};
use crate::signatures::code::references::RipReference;
use crate::signatures::probes::{
    target_pattern, Host, Signer, DEFAULT_MAXIMUM_LENGTH, SITE_MAXIMUM_LENGTH,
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

/// What a kind's signing produced: the written row, and the body it stands on.
struct Outcome {
    line: String,
    row_kind: RowKind,
    is_signed: bool,
    body: Option<Body>,
}

impl Outcome {
    /// Writes the row on its body. A row is signed when it has probes.
    fn new(row: &Row<'_>, body: Option<Body>) -> Self {
        let row = Row {
            body: body.as_ref(),
            ..*row
        };
        Self {
            line: format_entry(&row),
            row_kind: row.kind,
            is_signed: !row.probes.is_empty(),
            body,
        }
    }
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
        is_by_caller: signed.row_kind == RowKind::Callee,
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
        if probes.is_empty() {
            if let Some(host) = self.signer().find_callee_host(&self.context.callers, rva) {
                return self.callee(&host, size, body);
            }
        }
        let row = Row {
            size,
            probes: &probes,
            ..self.row(RowKind::Function)
        };
        Outcome::new(&row, body)
    }

    /// A target with no signature of its own, found through a call to it in `host`.
    fn callee(&self, host: &Host, target_size: u32, body: Option<Body>) -> Outcome {
        let pattern = target_pattern(self.signer().image, self.entry.rva);
        let row = Row {
            size: host.size,
            operand_offset: host.operand_offset,
            probes: &host.probes,
            target_size,
            target_pattern: &pattern,
            ..self.row(RowKind::Callee)
        };
        Outcome::new(&row, body)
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
            let row = Row {
                probes: &probes,
                ..self.row(RowKind::Site)
            };
            return Outcome::new(&row, body);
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
            return self.callee(&host, 0, body);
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
            return Outcome::new(&self.row(RowKind::Site), body);
        };
        let row = Row {
            size: image.function_end(rva).map_or(0, |end| end - start),
            operand_offset: rva - start,
            probes: &inside,
            ..self.row(RowKind::Inside)
        };
        Outcome::new(&row, body)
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
            return Outcome::new(&self.row(RowKind::Data), None);
        };
        let body = body(self.signer().image, host.start, host.size, 0, true);
        let row = Row {
            size: host.size,
            operand_offset: host.operand_offset,
            operand_extra: host.operand_extra,
            probes: &host.probes,
            data_delta: delta,
            ..self.row(RowKind::Data)
        };
        Outcome::new(&row, body)
    }
}
