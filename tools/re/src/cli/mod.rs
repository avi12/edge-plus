//! The command line: one subcommand per question, each with the options its
//! PowerShell predecessor had. Each subcommand's arguments live with the code that
//! runs them, grouped like `commands/`.

mod inspect;
mod pdb;
mod port;
mod signatures;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::binary::edge_dll::edge_dll;
use crate::binary::image::PeImage;
use crate::error::Result;
use crate::text::parse_hex_rva;

/// offsets.h, from the checkout root.
const OFFSETS: &str = "app/dll/src/edge/offsets.h";

/// msedge.dll analysis for Edge+.
#[derive(Parser)]
#[command(name = "edge-re", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Diff one function between two builds, instruction by instruction.
    CompareFunction(inspect::CompareFunction),
    /// Disassemble raw RVAs of a build with no PDB.
    ShowRva(inspect::ShowRva),
    /// Disassemble named functions, naming call and lea targets from the PDB.
    ShowDisassembly(inspect::ShowDisassembly),
    /// Who calls an RVA, or reads a datum at it.
    FindReferences(inspect::FindReferences),
    /// Find a byte pattern with ?? wildcards: "41 83 f8 02 ?? ??".
    FindBytes(inspect::FindBytes),
    /// For old-build functions, the most similar functions of the new build.
    MatchFunctions(port::MatchFunctions),
    /// Grow known old -> new pairs through the calls and references inside them.
    PropagateAnchors(port::PropagateAnchors),
    /// Move patch sites inside functions to the new build.
    MapSites(port::MapSites),
    /// Find old functions in the new build from where their callers moved.
    ResolveByCallers(port::ResolveByCallers),
    /// Port offsets.h between two builds from their public PDBs.
    PortOffsets(pdb::PortOffsets),
    /// Write signatures.g.h, the table the DLL falls back on.
    NewSignatureTable(signatures::NewSignatureTable),
    /// Measure how many entries each build's signatures find in the others.
    MeasureSignatures(signatures::MeasureSignatures),
    /// The PDB name and symbol-server key of a PE.
    GetPdbKey(pdb::GetPdbKey),
    /// "0xRVA<TAB>name" of the PDB symbols matching each mask.
    GetSymbols(pdb::GetSymbols),
    /// Dump every PDB symbol as "rva<TAB>size<TAB>decorated name".
    ExportSymbols(pdb::ExportSymbols),
    /// Struct layouts from the PDB's type information.
    GetTypes(pdb::GetTypes),
}

/// Parses the command line and runs the subcommand.
pub(crate) fn run() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::CompareFunction(arguments) => arguments.run()?,
        Command::ShowRva(arguments) => arguments.run()?,
        Command::ShowDisassembly(arguments) => arguments.run()?,
        Command::FindReferences(arguments) => arguments.run()?,
        Command::FindBytes(arguments) => arguments.run()?,
        Command::MatchFunctions(arguments) => arguments.run()?,
        Command::PropagateAnchors(arguments) => arguments.run()?,
        Command::MapSites(arguments) => arguments.run()?,
        Command::ResolveByCallers(arguments) => arguments.run()?,
        Command::PortOffsets(arguments) => arguments.run()?,
        Command::NewSignatureTable(arguments) => return arguments.run(),
        Command::MeasureSignatures(arguments) => arguments.run()?,
        Command::GetPdbKey(arguments) => arguments.run()?,
        Command::GetSymbols(arguments) => arguments.run()?,
        Command::ExportSymbols(arguments) => arguments.run()?,
        Command::GetTypes(arguments) => arguments.run()?,
    }
    Ok(ExitCode::SUCCESS)
}

/// The checkout this tool lives in (tools/re is two folders down).
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The given dll, else the highest installed one (`MSEDGE_DLL` overrides).
fn image_or_default(dll: Option<&PathBuf>) -> Result<PeImage> {
    match dll {
        Some(dll) => PeImage::open(dll),
        None => PeImage::open(&edge_dll()?),
    }
}

fn parse_rvas(texts: &[String]) -> Result<Vec<u32>> {
    texts.iter().map(|text| parse_hex_rva(text)).collect()
}
