//! Hands Google's key, which `tools/Export-GoogleKey.ps1` wrote, to `google/api_key.rs`, and writes
//! the C++ side of `boundary`.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

mod cpp_header;

/// Ignored by git, so a fresh checkout is without it; the key is then read from Gemini's page.
const KEY_SOURCE: &str = "generated/api_key.txt";
const KEY_FILE: &str = "api_key.txt";
const CPP_HEADER: &str = "../../src/voices/edge/engine/speech_engine.g.h";

fn main() -> io::Result<()> {
    // The header is generated from split-core's voice tables and boundary types, so a change there
    // must regenerate it; without this, editing a voice silently leaves the C++ side stale.
    for source in ["build", KEY_SOURCE, CPP_HEADER, "../split-core/src"] {
        println!("cargo::rerun-if-changed={source}");
    }
    let out_folder = env::var_os("OUT_DIR").map(PathBuf::from);
    let out_folder = out_folder.ok_or_else(|| io::Error::other("cargo set no OUT_DIR"))?;
    let key = fs::read_to_string(KEY_SOURCE).unwrap_or_default();
    fs::write(out_folder.join(KEY_FILE), key.trim())?;
    write_if_changed(Path::new(CPP_HEADER), &cpp_header::header()?)
}

/// A header that is as it was keeps its time, so that no C++ is compiled again for it.
fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    let is_current = fs::read_to_string(path).is_ok_and(|current| current == text);
    if is_current {
        return Ok(());
    }
    fs::write(path, text)
}
