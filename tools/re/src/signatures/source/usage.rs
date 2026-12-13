//! Which features each offsets.h entry belongs to by use: what each feature's own
//! source files reach, directly or through edge/api's helpers, and what hooks.h
//! installs for it. Names are keyed case-insensitively, as the generator always has.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::error::Result;
use crate::signatures::source::features::{FeatureBits, FILE_FEATURES};
use crate::text::{read_source_text, OFFSETS_PARTS_FOLDER};

const RVA_USE_PATTERN: &str = r"rva::(\w+)";
const CALL_PATTERN: &str = r"\b([A-Z]\w+)\(";
/// hooks.h's `Install(Feature::kX, edge155::rva::Name, reinterpret_cast<void*>(detour)`.
const TAGGED_INSTALL_PATTERN: &str = r"(?s)Install\(\s*Feature::k(\w+),\s*edge155::rva::(\w+),\s*reinterpret_cast<void\*>\(\s*(?:\w+::)*(\w+)\)";
/// A top-level `inline` function of a binding header, up to its closing brace at the
/// start of a line.
const TOP_LEVEL_FUNCTION_PATTERN: &str = r"(?ms)^(?:template\s*<[^>]*>\s*)?(?:\[\[nodiscard\]\]\s*)?inline\s+[^;{]*?\b(\w+)\s*\([^;{]*?\)\s*(?:const\s*)?(?:noexcept\s*)?\{.*?^\}";
const SKIPPED_FILES: [&str; 2] = ["offsets.h", "signatures.g.h"];
const SOURCE_EXTENSIONS: [&str; 2] = ["h", "cpp"];
const HEADER_EXTENSION: &str = "h";

struct Patterns {
    rva_use: Regex,
    call: Regex,
}

/// edge/api's helpers: name -> (entries it names, helpers it calls).
struct Helpers {
    entries: HashMap<String, Vec<String>>,
    calls: HashMap<String, Vec<String>>,
}

/// `{entry base name (lower case): feature bits}` of what each feature's code reaches.
pub(crate) fn usage_features(root: &Path, bits: &FeatureBits) -> Result<HashMap<String, u32>> {
    let patterns = Patterns {
        rva_use: Regex::new(RVA_USE_PATTERN)?,
        call: Regex::new(CALL_PATTERN)?,
    };
    let function = Regex::new(TOP_LEVEL_FUNCTION_PATTERN)?;
    let helpers = read_helpers(root, &patterns, &function)?;
    let mut usage: HashMap<String, u32> = HashMap::new();
    let hooks_text = read_source_text(&root.join("edge").join("hooks.h"))?;
    let detours_text = joined_text(&sorted_by_name(headers_in(
        &root.join("edge").join("detours"),
        false,
    )?))?;
    let mut detours = HashMap::new();
    for found in function.captures_iter(&detours_text) {
        if let (Some(whole), Some(name)) = (found.get(0), found.get(1)) {
            detours.insert(name.as_str().to_lowercase(), whole.as_str().to_owned());
        }
    }
    for install in Regex::new(TAGGED_INSTALL_PATTERN)?.captures_iter(&hooks_text) {
        let (Some(feature), Some(entry), Some(detour)) =
            (install.get(1), install.get(2), install.get(3))
        else {
            continue;
        };
        let feature_bits = bits.bit(feature.as_str());
        *usage.entry(entry.as_str().to_lowercase()).or_default() |= feature_bits;
        if let Some(body) = detours.get(&detour.as_str().to_lowercase()) {
            add_reach(&mut usage, body, feature_bits, &patterns, &helpers);
        }
    }
    for file in source_files(root)? {
        let relative = file
            .strip_prefix(root)
            .map_or_default(|path| path.to_string_lossy().replace('\\', "/"));
        let Some(rule) = FILE_FEATURES
            .iter()
            .find(|rule| relative.starts_with(rule.matches))
        else {
            continue;
        };
        let feature_bits = bits.sum(rule.features);
        add_reach(
            &mut usage,
            &read_source_text(&file)?,
            feature_bits,
            &patterns,
            &helpers,
        );
    }
    Ok(usage)
}

fn read_helpers(root: &Path, patterns: &Patterns, function: &Regex) -> Result<Helpers> {
    let binding_text = joined_text(&sorted_by_name(headers_in(
        &root.join("edge").join("api"),
        true,
    )?))?;
    let mut helpers = Helpers {
        entries: HashMap::new(),
        calls: HashMap::new(),
    };
    for found in function.captures_iter(&binding_text) {
        let (Some(whole), Some(name)) = (found.get(0), found.get(1)) else {
            continue;
        };
        let name = name.as_str();
        let body = whole.as_str();
        let entries = captured(&patterns.rva_use, body)
            .map(str::to_owned)
            .collect();
        let mut seen = HashSet::new();
        let calls = captured(&patterns.call, body)
            .filter(|callee| !callee.eq_ignore_ascii_case(name))
            .filter(|callee| seen.insert(callee.to_lowercase()))
            .map(str::to_owned)
            .collect();
        helpers.entries.insert(name.to_lowercase(), entries);
        helpers.calls.insert(name.to_lowercase(), calls);
    }
    Ok(helpers)
}

fn captured<'text>(pattern: &'text Regex, text: &'text str) -> impl Iterator<Item = &'text str> {
    pattern
        .captures_iter(text)
        .filter_map(|found| found.get(1).map(|group| group.as_str()))
}

/// Reach every entry `text` names, directly or through edge/api's helpers.
fn add_reach(
    usage: &mut HashMap<String, u32>,
    text: &str,
    feature_bits: u32,
    patterns: &Patterns,
    helpers: &Helpers,
) {
    let mut reached: HashSet<String> = captured(&patterns.rva_use, text)
        .map(str::to_lowercase)
        .collect();
    let mut pending: VecDeque<String> = captured(&patterns.call, text)
        .map(str::to_lowercase)
        .collect();
    let mut visited = HashSet::new();
    while let Some(helper) = pending.pop_front() {
        let Some(entries) = helpers.entries.get(&helper) else {
            continue;
        };
        if !visited.insert(helper.clone()) {
            continue;
        }
        reached.extend(entries.iter().map(|entry| entry.to_lowercase()));
        if let Some(callees) = helpers.calls.get(&helper) {
            pending.extend(callees.iter().map(|callee| callee.to_lowercase()));
        }
    }
    for entry in reached {
        *usage.entry(entry).or_default() |= feature_bits;
    }
}

/// The headers of a folder, recursively or not.
fn headers_in(folder: &Path, is_recursive: bool) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect_files(folder, is_recursive, &[HEADER_EXTENSION], &mut found)?;
    Ok(found)
}

/// Every .h and .cpp under the source root but offsets.h and signatures.g.h.
fn source_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    collect_files(root, true, &SOURCE_EXTENSIONS, &mut found)?;
    found.retain(|path| {
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().to_lowercase());
        let is_offsets_part = path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder == OFFSETS_PARTS_FOLDER);
        !SKIPPED_FILES.contains(&name.as_str()) && !is_offsets_part
    });
    Ok(found)
}

fn collect_files(
    folder: &Path,
    is_recursive: bool,
    extensions: &[&str],
    found: &mut Vec<PathBuf>,
) -> Result<()> {
    for item in fs::read_dir(folder)? {
        let path = item?.path();
        if path.is_dir() {
            if is_recursive {
                collect_files(&path, is_recursive, extensions, found)?;
            }
            continue;
        }
        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase());
        let is_wanted = extension.is_some_and(|extension| extensions.contains(&extension.as_str()));
        if is_wanted {
            found.push(path);
        }
    }
    Ok(())
}

/// Files in the order PowerShell's `Sort-Object Name` gives (file name only, the
/// culture's order: case folded, `_` before `-` before `.`, before letters and digits).
fn sorted_by_name(mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    let key = |path: &PathBuf| -> String {
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        name.chars()
            .map(|character| match character {
                '_' => '\u{1}',
                '-' => '\u{2}',
                '.' => '\u{3}',
                other => other.to_ascii_lowercase(),
            })
            .collect()
    };
    files.sort_by_cached_key(key);
    files
}

fn joined_text(files: &[PathBuf]) -> Result<String> {
    let texts = files
        .iter()
        .map(|file| read_source_text(file))
        .collect::<Result<Vec<_>>>()?;
    Ok(texts.join("\n"))
}
