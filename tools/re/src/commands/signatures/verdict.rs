//! What one signature (or every signature of an entry, pooled) finds in a target
//! build, judged against the entry's verified value there.

use std::collections::BTreeMap;

use crate::commands::signatures::measure::SignedKind;
use crate::signatures::code::scanner::Located;
use crate::signatures::probes::{Signer, MAXIMUM_TIES};
use crate::signatures::EntryKind;

const SIZE_TOLERANCE_PERCENT: i64 = 25;
const SIZE_SLACK: i64 = 16;
const PERCENT: i64 = 100;
const SECOND_WINDOW_HITS: usize = 2;

/// A bucket name and the address the signature picked, if it picked one.
pub(crate) struct Verdict {
    pub(crate) name: String,
    pub(crate) hit: Option<u32>,
}

impl Verdict {
    fn new(name: &str, hit: Option<u32>) -> Self {
        Self {
            name: name.to_owned(),
            hit,
        }
    }
}

/// What the DLL can check about a hit without knowing the right answer: a function is
/// entered at a start the exception table lists, and is about as long as the function
/// the signature was made from.
fn is_guarded_hit(target: &Signer<'_>, kind: EntryKind, located: &Located, hit: u32) -> bool {
    let image = target.image;
    if kind == EntryKind::Site {
        return image.is_code(hit);
    }
    if !image.function_start_set.contains(&hit) {
        return false;
    }
    let size = image
        .function_end(hit)
        .map_or(0, |end| i64::from(end) - i64::from(hit));
    let expected = i64::from(located.function_size);
    let allowed = SIZE_TOLERANCE_PERCENT * expected / PERCENT + SIZE_SLACK;
    (size - expected).abs() <= allowed
}

/// One signature's verdict.
pub(crate) fn verdict(
    located: Option<&Located>,
    kind: EntryKind,
    target: &Signer<'_>,
    truth: u32,
) -> Verdict {
    let Some(located) = located else {
        return Verdict::new("unsigned", None);
    };
    let hits = target
        .scanner
        .find_all(&located.signature, MAXIMUM_TIES + 1);
    if hits.is_empty() {
        return Verdict::new("missing", None);
    }
    let Some(hit) = located.pick(&hits) else {
        return Verdict::new("ambiguous", None);
    };
    if !is_guarded_hit(target, kind, located, hit) {
        return Verdict::new("guarded", Some(hit));
    }
    let name = if hit == truth { "correct" } else { "wrong" };
    Verdict::new(name, Some(hit))
}

/// The strict signature's verdict, or the tolerant one's where strict is not correct.
pub(crate) fn layered(
    signed: &SignedKind,
    index: usize,
    target: &Signer<'_>,
    truth: u32,
) -> Verdict {
    let at_level = |level: usize| {
        signed
            .first
            .get(level)
            .and_then(|row| row.get(index))
            .and_then(Option::as_ref)
    };
    let strict = verdict(at_level(0), signed.kind, target, truth);
    if strict.name == "correct" {
        return strict;
    }
    verdict(at_level(1), signed.kind, target, truth)
}

/// Which windows (first, second) named an address.
#[derive(Default)]
struct Witnesses {
    is_first: bool,
    is_second: bool,
}

/// Pool what every signature of an entry found in the target: strong = both windows
/// name the same address, weak = one window names it and nothing contradicts it.
pub(crate) fn vote(signed: &SignedKind, index: usize, target: &Signer<'_>, truth: u32) -> Verdict {
    let mut candidates: BTreeMap<u32, Witnesses> = BTreeMap::new();
    let mut is_any_signed = false;
    for level in 0..signed.first.len() {
        let first = signed
            .first
            .get(level)
            .and_then(|row| row.get(index))
            .and_then(Option::as_ref);
        let second = signed
            .second
            .get(level)
            .and_then(|row| row.get(index))
            .and_then(Option::as_ref);
        let mut hits = Vec::new();
        if let Some(first) = first {
            is_any_signed = true;
            hits = target.scanner.find_all(&first.signature, MAXIMUM_TIES + 1);
            let pick = first
                .pick(&hits)
                .filter(|&pick| is_guarded_hit(target, signed.kind, first, pick));
            if let Some(pick) = pick {
                candidates.entry(pick).or_default().is_first = true;
            }
        }
        let Some(second) = second else {
            continue;
        };
        let second_hits = target
            .scanner
            .find_all(&second.located.signature, SECOND_WINDOW_HITS);
        let [only] = second_hits.as_slice() else {
            continue;
        };
        let Some(candidate) = u32::try_from(second.offset)
            .ok()
            .and_then(|offset| only.checked_sub(offset))
        else {
            continue;
        };
        let is_guarded_candidate =
            first.is_some_and(|first| is_guarded_hit(target, signed.kind, first, candidate));
        if is_guarded_candidate {
            let witnesses = candidates.entry(candidate).or_default();
            witnesses.is_second = true;
            if hits.contains(&candidate) {
                witnesses.is_first = true;
            }
        }
    }
    if !is_any_signed {
        return Verdict::new("unsigned", None);
    }
    let mut chosen = candidates.iter();
    let (Some((&hit, witnesses)), None) = (chosen.next(), chosen.next()) else {
        let name = if candidates.is_empty() {
            "missing"
        } else {
            "conflict"
        };
        return Verdict::new(name, None);
    };
    let is_strong = witnesses.is_first && witnesses.is_second;
    let strength = if is_strong { "strong" } else { "weak" };
    let outcome = if hit == truth { "correct" } else { "wrong" };
    let name = if is_strong && hit == truth {
        "correct".to_owned()
    } else {
        format!("{strength}-{outcome}")
    };
    Verdict {
        name,
        hit: Some(hit),
    }
}
