//! `edge-re`: the msedge.dll analysis tooling of Edge+ (tools/re). One subcommand per
//! question: listings and diffs of a build with no PDB, cross-build function matching
//! for an offsets.h port, the PDB-based port, and the signature table the DLL falls
//! back on.

mod binary;
mod checkout;
mod cli;
mod commands;
mod disasm;
mod error;
mod json;
mod matching;
mod pdb;
mod signatures;
mod text;

use std::process::ExitCode;

fn main() -> ExitCode {
    match cli::run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("edge-re: {error}");
            ExitCode::FAILURE
        }
    }
}
