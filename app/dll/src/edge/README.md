# edge/ — the DLL's only door into msedge.dll

Everything that knows Edge's ABI lives here. The rest of `src/` calls named
functions (`edge::McvCount(mcv)`) and never writes an RVA, an offset or a
vtable slot. An Edge port is a data change in `offsets/` plus an `edge-re` run,
never a code hunt.

## File map

- `offsets.h` + `offsets/` — every RVA (`rva::`) and struct offset (`off::`) of
  the pinned build, named after the reversed symbol so it greps against the PDB
  and `docs/re/`. The only place an ABI number is written.
- `api/binding.h` — the base address, `At` / `Callable` / `Field` /
  `VirtualFunction`, hook switches and code patches. Under every api header.
- `api/memory.h`, `api/strings.h` — Edge's heap and libc++ strings.
- `api/<area>/` — one header per area of Edge (`split/`, `tabs/`, `ui/`,
  `page/`, `window/`, `find_bar/`, `speech/`): the only code that calls into msedge.dll or
  reads an Edge field.
- `detours/` — the `h_` / `o_` hook pairs for the split view, pane input,
  theming and colours (other features keep theirs in their own folders).
- `hooks.h` — installs every hook, each tagged with the feature it serves, and
  applies the 2-pane safety patches; removes them all on unload.
- `resolve/` — on a build other than the pinned one, finds each entry again
  from `signatures.g.h` (generated; never edit) and stands down any feature
  with an entry it cannot place.
- `geom.h` — `Rect` / `Point` / `Size` laid out as gfx's.

## Adding to it

- **A call or field**: add the RVA or offset to the matching `offsets/` file,
  named after the symbol, with a comment saying how it was verified; wrap it in
  the api header of its area (`Callable<Fn>(rva::X)`, `Field<T>(object, off::Y)`).
- **A hook**: declare `o_name` / `h_name` next to the feature, add one
  `Install(Feature::kX, rva::Y, ...)` line to `hooks.h` (`edge-re` reads the
  tag), and gate the detour so stock behaviour runs the original untouched.
- Then run `cargo run --release --manifest-path tools\re\Cargo.toml --
  new-signature-table`; `--check` must pass before a commit.

## Porting to a new Edge build

`tools/re/README.md`: `edge-re port-offsets` rewrites `offsets/` from the two
PDBs, `new-signature-table` re-signs it, and `unplaced.h` lists what is left.
Until then `resolve/` keeps every feature whose entries it can place.

## Tests

`app/dll/test/run.cmd`: `test/edge/` covers `geom.h`, `resolve/body.h`,
`resolve/resolution.h` and `resolve/signature.h`. The api and detours need a
live Edge: drive a throwaway one through the control channel (`CLAUDE.md`).
