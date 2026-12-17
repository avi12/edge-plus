//! The command line: one subcommand per question. Each subcommand's arguments are a
//! `clap::Args` struct in its own module under `commands/`, next to the code it runs.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::commands::inspect::compare_function::CompareFunction;
use crate::commands::inspect::find_bytes::FindBytes;
use crate::commands::inspect::find_references::FindReferences;
use crate::commands::inspect::show_disassembly::ShowDisassembly;
use crate::commands::inspect::show_rva::ShowRva;
use crate::commands::pdb::port_offsets::PortOffsets;
use crate::commands::pdb::symbols::{ExportSymbols, GetPdbKey, GetSymbols, GetTypes};
use crate::commands::port::map_sites::MapSites;
use crate::commands::port::match_functions::MatchFunctions;
use crate::commands::port::propagate_anchors::PropagateAnchors;
use crate::commands::port::resolve_by_callers::ResolveByCallers;
use crate::commands::signatures::measure::MeasureSignatures;
use crate::commands::signatures::new_signature_table::NewSignatureTable;
use crate::error::Result;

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
    CompareFunction(CompareFunction),
    /// Disassemble raw RVAs of a build with no PDB.
    ShowRva(ShowRva),
    /// Disassemble named functions, naming call and lea targets from the PDB.
    ShowDisassembly(ShowDisassembly),
    /// Who calls an RVA, or reads a datum at it.
    FindReferences(FindReferences),
    /// Find a byte pattern with ?? wildcards: "41 83 f8 02 ?? ??".
    FindBytes(FindBytes),
    /// For old-build functions, the most similar functions of the new build.
    MatchFunctions(MatchFunctions),
    /// Grow known old -> new pairs through the calls and references inside them.
    PropagateAnchors(PropagateAnchors),
    /// Move patch sites inside functions to the new build.
    MapSites(MapSites),
    /// Find old functions in the new build from where their callers moved.
    ResolveByCallers(ResolveByCallers),
    /// Port offsets.h between two builds from their public PDBs.
    PortOffsets(PortOffsets),
    /// Write signatures.g.h, the table the DLL falls back on.
    NewSignatureTable(NewSignatureTable),
    /// Measure how many entries each build's signatures find in the others.
    MeasureSignatures(MeasureSignatures),
    /// The PDB name and symbol-server key of a PE.
    GetPdbKey(GetPdbKey),
    /// "0xRVA<TAB>name" of the PDB symbols matching each mask.
    GetSymbols(GetSymbols),
    /// Dump every PDB symbol as "rva<TAB>size<TAB>decorated name".
    ExportSymbols(ExportSymbols),
    /// Struct layouts from the PDB's type information.
    GetTypes(GetTypes),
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
