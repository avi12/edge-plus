# msedge.dll reverse-engineering helpers

One Rust crate, `edge-re`, with a subcommand per question. Run it from the checkout:

```bash
RE="cargo run --release --manifest-path tools/re/Cargo.toml --"
$RE --help                 # every subcommand; `$RE <subcommand> --help` for its options
```

Target: the installed `C:\Program Files (x86)\Microsoft\Edge\Application\<version>\msedge.dll`
(the highest version; `MSEDGE_DLL` overrides it; image base `0x180000000`). Built `-fno-rtti`, stripped — but
Microsoft serves a **public PDB** for it, which is the whole game. The image is read once
per run; scans run in parallel (rayon) and decode with iced-x86. PDB access goes through
the system's `dbghelp.dll`.

## One-time: fetch the PDB into a symbol cache

The CodeView GUID+age comes from `$RE get-pdb-key [--dll <msedge.dll>]` (for 155.0.4283.62 it is
`29CB6181921D73B44C4C44205044422E1`; the `.45` build's was `EE0411C70C6A36F64C4C44205044422E1`).

```bash
CACHE="<somewhere>/symbols/msedge.dll.pdb/<GUID+age>"
mkdir -p "$CACHE"
curl -sL -A "Microsoft-Symbol-Server/10.0" -o "$CACHE/msedge.dll.pdb" \
  "https://msdl.microsoft.com/download/symbols/msedge.dll.pdb/<GUID+age>/msedge.dll.pdb"
```

(If Edge updates, re-read the GUID with `get-pdb-key` and refetch; every finding in
`docs/re` is pinned to the build it names.)

## Enumerate symbols, types and functions

```bash
$RE get-symbols "$CACHE" "*SplitTab*" "*MultiContents*"   # -> "<rva>\t<undecorated name>"
$RE get-types "$CACHE" "views::View"                       # struct layouts, when the PDB has types
$RE show-disassembly "$CACHE" "MultiContentsView::GetViewSizes"   # call/lea targets named
$RE export-symbols --pdb <pdb> --out <pdb>.tsv             # every symbol: rva, size, name
```

## Without a PDB

```bash
$RE show-rva 105687d0 --dll <msedge.dll>        # disassemble raw RVAs
$RE find-references 105687d0 --kind call        # callers (or --kind rip: data readers)
$RE find-bytes "41 83 f8 02 ?? ??"              # byte pattern, ?? = any byte
```

## After an Edge update: port `offsets.h`

Run this **before** the old Edge is gone if you can, but it needs only the two PDBs
(the old build's PDB stays on the symbol server). Fetch both PDBs as above, then:

```bash
$RE port-offsets --old-pdb <old>/msedge.dll.pdb --new-pdb <new>/msedge.dll.pdb \
  --new-dll "<...>\<new version>\msedge.dll" --table docs/re/port-<build>.md
```

It dumps each PDB once (cached as `<pdb>.tsv`), then for every
RVA of `offsets.h` finds the symbol(s) at the old RVA, looks the name up in the new
PDB, and reports `high` (unique name, equal size), `medium`/`low` (resolved by rank,
a changed size, or a patch site inside a function) or UNRESOLVED. `--old-dll`, when
the old image is still there, adds a check that the first instructions of each
function match. Re-run with `--apply` (and `--override NAME=0xRVA:why` for what the
PDB cannot place, e.g. a patch site in symbol-less cold code) to rewrite
`offsets.h`; then clang-format it, bump `kVersionRevision` (the panel reads its
pinned build from the same header), and fix the old RVAs quoted in comments (the
tool lists them).

What the PDB cannot port, and so must be checked by hand each time:

- **String resource ids** (`COPILOT_*`, `ControlButtons_more_string_id`): they shift
  with the resource table. Find each at its call site in the new image
  (`show-disassembly`, or `l10n` calls with `mov edx/r8d, <id>`).
- **Patch sites** in code with no symbol; `verify.h` refuses the whole DLL when
  one does not hold the instruction it was reversed from.
- **Struct offsets**: the public PDB has no types, so none can be diffed. Equal
  function sizes are the evidence; then run the live test in `docs/re/port-4283-62.md`.

### When there is no PDB for one side

`--old-dll` / `--new-dll` default to the installed 159.0.4402.55 and 159.0.4402.72 builds.

```bash
$RE match-functions --queries q.tsv --out m.tsv [--anchors pairs.tsv]   # MinHash look-alikes
$RE propagate-anchors --pairs pairs.tsv --out more.tsv     # grow pairs through calls and data
$RE map-sites --queries sites.tsv --anchors pairs.tsv --out s.tsv       # sites inside functions
$RE resolve-by-callers --queries q.tsv --anchors pairs.tsv --out r.tsv  # by where callers moved
$RE compare-function 105687d0 1036dc30                     # instruction diff of one pair
```

## The signature table: finding `offsets.h` in another build

```bash
$RE new-signature-table           # -> app/dll/src/edge/resolve/signatures/signatures.g.h
$RE new-signature-table --check   # exit 1 when the table lists other entries than offsets.h
```

It signs the pinned build's `msedge.dll` (`kVersion*` of `offsets.h`; `--dll`, `--offsets`,
`--key-offsets`, `--version`, `--out` override) and writes one row per `rva` entry in the
shape of `app/dll/src/edge/resolve/signatures/signature_table.h`, whose `kFeatureBit*` it reads. A signature
is a function's opening bytes with only what a rebuild moves wildcarded (rel32 branch
targets and RIP-relative displacements; the tolerant mask also every displacement and
32/64-bit immediate), grown until nothing else in `.text` matches, never past the
function's end in `.pdata`. Each entry gets up to four probes (strict and tolerant, the
opening and a window further in) and is a `kFunction`, `kSite`, `kCallee` (found through
a caller's `call`), `kInside` (a fixed distance into a signed function) or `kData` (the
RIP displacement of a signed function that addresses it, or a neighbour `dataDelta`
away). Which banner or name of `offsets.h` belongs to which feature is
`src/signatures/source/`'s; the byte work is `src/signatures/code/`. About 4 s per run.

`$RE measure-signatures --out report.json --build 'a=<dll>,<offsets.h>' 'b=...'` measures
how many entries the signatures of each build find correctly in the others.

## File map

Each module's `//!` says what it owns; a command's flags are the `clap::Args` struct at
the top of its own file.

| path | owns |
|---|---|
| `src/cli.rs` | the subcommand list |
| `src/checkout.rs` | the checkout paths read and written by default (offsets.h, signatures.g.h) |
| `src/commands/inspect/` | one build, no PDB: `show-rva`, `show-disassembly`, `find-references`, `find-bytes`, `compare-function` |
| `src/commands/port/` | old build to new with no PDB: `match-functions`, `propagate-anchors`, `map-sites`, `resolve-by-callers`; the default old and new builds |
| `src/commands/pdb/` | the public PDB: `port-offsets`, `get-pdb-key`, `get-symbols`, `export-symbols`, `get-types` |
| `src/commands/signatures/` | `new-signature-table`, `measure-signatures` |
| `src/binary/` | the PE image, the installed dll and its PDB key |
| `src/disasm/`, `src/matching/` | decoding, instruction shapes and alignment; `MinHash` fingerprints and anchors |
| `src/pdb/` | dbghelp (the crate's only `unsafe`) and the `export-symbols` table |
| `src/signatures/source/` | what offsets.h and the DLL's sources say (the one offsets.h reader) |
| `src/signatures/code/` | the byte work: masks, scans, references |
| `src/text.rs`, `src/json.rs`, `src/error.rs` | hex parsing and text files, the JSON report, the error type |

## Linting

`cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cargo deny check` and
`cargo test`, with the lint configuration of winui-svelte's `launcher/`.
