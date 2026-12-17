//! `measure-signatures`: how much of offsets.h do signatures carry from one
//! msedge.dll build to another?
//!
//! For every ordered pair (source, target) of the builds, every `rva` entry of the
//! source's offsets.h that is a function start, and then every patch site, gets a
//! signature from the source image; the target image is scanned for it and the hit is
//! compared with the entry's value in the target's own offsets.h, which was verified
//! live. Each entry ends up in exactly one bucket:
//!
//! ```text
//! correct    one hit, the right one
//! wrong      one hit, not the right one (a signature that would corrupt Edge)
//! guarded    one hit the DLL's own checks refuse (right or wrong)
//! ambiguous  several hits
//! missing    no hit
//! unsigned   no unique signature even in the source image
//! ```
//!
//! per level (relocation-aware, tolerant), "layered" (tolerant only where strict is
//! not correct) and "vote" (every window and level pooled, as the DLL resolves).

use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;

use crate::binary::image::PeImage;
use crate::commands::signatures::verdict::{layered, verdict, vote, Verdict};
use crate::error::{Error, Result};
use crate::json::Json;
use crate::signatures::code::masked::SignatureLevel;
use crate::signatures::code::scanner::{Located, PlacedProbe};
use crate::signatures::probes::{Signer, DEFAULT_MAXIMUM_LENGTH, SITE_MAXIMUM_LENGTH};
use crate::signatures::source::offsets::offset_entries;
use crate::signatures::EntryKind;
use crate::text::{read_source_text, write_text};

/// One build: its image and the entries its own offsets.h verified.
pub(crate) struct MeasuredBuild {
    pub(crate) label: String,
    pub(crate) image: PeImage,
    pub(crate) entries: Vec<(String, u32)>,
}

impl MeasuredBuild {
    /// "label=<msedge.dll>,<offsets.h of that build>".
    fn read(specification: &str) -> Result<Self> {
        let malformed = || Error::new(format!("{specification}: want label=<dll>,<offsets.h>"));
        let (label, paths) = specification.split_once('=').ok_or_else(malformed)?;
        let (dll, offsets) = paths.split_once(',').ok_or_else(malformed)?;
        let entries = offset_entries(&read_source_text(Path::new(offsets))?)?
            .into_iter()
            .map(|entry| (entry.name, entry.rva))
            .collect();
        Ok(Self {
            label: label.to_owned(),
            image: PeImage::open(Path::new(dll))?,
            entries,
        })
    }

    pub(crate) fn truth(&self, name: &str) -> Option<u32> {
        self.entries
            .iter()
            .rev()
            .find(|(entry, _)| entry == name)
            .map(|(_, rva)| *rva)
    }
}

/// The signatures of one source build's entries of one kind, per level.
pub(crate) struct SignedKind {
    pub(crate) kind: EntryKind,
    pub(crate) names: Vec<String>,
    /// Per level (`SignatureLevel::ALL` order), per name.
    pub(crate) first: [Vec<Option<Located>>; 2],
    pub(crate) second: [Vec<Option<PlacedProbe>>; 2],
}

fn sign_kind(source: &MeasuredBuild, kind: EntryKind) -> SignedKind {
    let signer = Signer::new(&source.image);
    let chosen: Vec<&(String, u32)> = source
        .entries
        .iter()
        .filter(|(_, rva)| EntryKind::classify(&source.image, *rva) == kind)
        .collect();
    let maximum = if kind == EntryKind::Function {
        DEFAULT_MAXIMUM_LENGTH
    } else {
        SITE_MAXIMUM_LENGTH
    };
    let per_level = SignatureLevel::ALL.map(|level| {
        chosen
            .par_iter()
            .map(|(_, rva)| {
                let first = signer.find_signature(*rva, level, maximum);
                let is_function = kind == EntryKind::Function;
                let second = is_function
                    .then(|| {
                        let length = first.as_ref().map_or(0, |located| located.signature.len());
                        signer.find_second_window(*rva, level, length)
                    })
                    .flatten();
                (first, second)
            })
            .collect::<Vec<_>>()
    });
    let [strict, tolerant] = per_level;
    let split = |pairs: Vec<(Option<Located>, Option<PlacedProbe>)>| -> (Vec<_>, Vec<_>) {
        pairs.into_iter().unzip()
    };
    let (strict_first, strict_second) = split(strict);
    let (tolerant_first, tolerant_second) = split(tolerant);
    SignedKind {
        kind,
        names: chosen.iter().map(|(name, _)| name.clone()).collect(),
        first: [strict_first, tolerant_first],
        second: [strict_second, tolerant_second],
    }
}

/// The builds to measure against each other, and the report to write.
#[derive(clap::Args)]
pub(crate) struct MeasureSignatures {
    /// "label=<msedge.dll>,<offsets.h>", two or more.
    #[arg(long = "build", value_name = "BUILD", required = true, num_args = 2..)]
    builds: Vec<String>,
    /// The JSON report to write.
    #[arg(long)]
    out: PathBuf,
}

impl MeasureSignatures {
    /// Measures every ordered pair of builds and writes the JSON report.
    pub(crate) fn run(self) -> Result<()> {
        measure(&self.builds, &self.out)
    }
}

fn measure(build_specifications: &[String], out: &Path) -> Result<()> {
    let builds = build_specifications
        .iter()
        .map(|spec| MeasuredBuild::read(spec))
        .collect::<Result<Vec<_>>>()?;
    let mut pairs = Vec::new();
    for kind in MEASURED_KINDS {
        for (source_index, source) in builds.iter().enumerate() {
            let stopwatch = Instant::now();
            let signed = sign_kind(source, kind);
            let strict: Vec<&Located> = signed.first[0].iter().flatten().collect();
            let unique = strict.iter().filter(|located| located.is_unique()).count();
            println!(
                "{} from {}: {}/{} signed, {unique} unique ({:.0}s)",
                kind.label(),
                source.label,
                strict.len(),
                signed.names.len(),
                stopwatch.elapsed().as_secs_f64()
            );
            for (target_index, target) in builds.iter().enumerate() {
                if target_index == source_index {
                    continue;
                }
                pairs.push(measure_pair(&signed, source, target, &strict));
            }
        }
    }
    let report = Json::object([
        (
            "builds",
            Json::Array(
                builds
                    .iter()
                    .map(|build| Json::text(&build.label))
                    .collect(),
            ),
        ),
        ("pairs", Json::Array(pairs)),
    ]);
    write_text(out, &report.pretty())?;
    println!("wrote {}", out.display());
    Ok(())
}

/// The kinds measured, in report order.
const MEASURED_KINDS: [EntryKind; 2] = [EntryKind::Function, EntryKind::Site];
const LEVEL_NAMES: [&str; 4] = ["relocation-aware", "tolerant", "layered", "vote"];
const NO_GROUND_TRUTH: &str = "no ground truth";
const CORRECT: &str = "correct";

fn measure_pair(
    signed: &SignedKind,
    source: &MeasuredBuild,
    target: &MeasuredBuild,
    strict: &[&Located],
) -> Json {
    let target_signer = Signer::new(&target.image);
    let mut results = Vec::new();
    for (level_index, level_name) in LEVEL_NAMES.iter().enumerate() {
        let verdicts: Vec<Option<Verdict>> = (0..signed.names.len())
            .into_par_iter()
            .map(|index| {
                let name = signed.names.get(index)?;
                let truth = target.truth(name)?;
                Some(match level_index {
                    0 | 1 => verdict(
                        signed.first.get(level_index)?.get(index)?.as_ref(),
                        signed.kind,
                        &target_signer,
                        truth,
                    ),
                    2 => layered(signed, index, &target_signer, truth),
                    _ => vote(signed, index, &target_signer, truth),
                })
            })
            .collect();
        let mut buckets: Vec<(String, u64)> = Vec::new();
        let mut details = Vec::new();
        for (name, found) in signed.names.iter().zip(verdicts) {
            let bucket = found
                .as_ref()
                .map_or(NO_GROUND_TRUTH, |found| found.name.as_str());
            add_to_bucket(&mut buckets, bucket);
            let Some(found) = found.filter(|found| found.name != CORRECT) else {
                continue;
            };
            let truth = target.truth(name).map(hex);
            details.push((
                name.clone(),
                Json::Array(vec![
                    Json::text(&found.name),
                    Json::optional(found.hit.map(hex)),
                    Json::optional(truth),
                ]),
            ));
        }
        let shown: Vec<String> = buckets
            .iter()
            .map(|(bucket, count)| format!("{bucket} {count}"))
            .collect();
        println!("  -> {} {level_name}: {}", target.label, shown.join(", "));
        results.push((
            (*level_name).to_owned(),
            Json::Object(vec![
                (
                    "buckets".to_owned(),
                    Json::Object(
                        buckets
                            .into_iter()
                            .map(|(bucket, count)| (bucket, Json::Integer(count)))
                            .collect(),
                    ),
                ),
                ("not_correct".to_owned(), Json::Object(details)),
            ]),
        ));
    }
    let lengths: Vec<usize> = strict
        .iter()
        .map(|located| located.signature.len())
        .collect();
    let average = if lengths.is_empty() {
        0.0
    } else {
        to_f64(lengths.iter().sum::<usize>()) / to_f64(lengths.len())
    };
    Json::Object(vec![
        ("kind".to_owned(), Json::text(signed.kind.label())),
        ("source".to_owned(), Json::text(&source.label)),
        ("target".to_owned(), Json::text(&target.label)),
        ("entries".to_owned(), Json::count(signed.names.len())),
        ("average_length".to_owned(), Json::Number(average)),
        (
            "ordinal_signed".to_owned(),
            Json::count(strict.iter().filter(|located| !located.is_unique()).count()),
        ),
        ("results".to_owned(), Json::Object(results)),
    ])
}

fn add_to_bucket(buckets: &mut Vec<(String, u64)>, bucket: &str) {
    match buckets.iter_mut().find(|(name, _)| name == bucket) {
        Some((_, count)) => *count += 1,
        None => buckets.push((bucket.to_owned(), 1)),
    }
}

fn hex(value: u32) -> String {
    format!("0x{value:x}")
}

/// A count as a float; counts here stay far below 2^32.
fn to_f64(count: usize) -> f64 {
    u32::try_from(count).map_or(f64::MAX, f64::from)
}
