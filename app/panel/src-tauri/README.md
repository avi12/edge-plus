# Edge+ core

The panel's Rust core: one process per user that keeps Edge in line with the
user's switches (injects the split DLL, writes its config, watches Edge and the
themes, updates itself) and starts the WinUI window (`../ui/`) on demand. Each
module's `//!` says what it owns; read it before editing the module.

## Crates

- `src/` (`edgeplus`): the core. Forbids `unsafe`.
- `edge-native/`: every Win32 / WinRT call and Win32 constant the core uses, and
  the only `unsafe`. Add a call here, export it from `lib.rs`, never call
  `windows-sys` from the core.
- `launcher/`: the stable exe in the install root; starts the newest
  `app-x.y.z\edgeplus.exe` (logic in `winui-svelte-launcher`).
- `build.rs`: rebuilds and embeds the split DLL when its sources are newer, and
  packs the window kit for a release.

## Module map (`src/`)

- `main.rs`, `app.rs`: launch kind (dev-mode waiter, background, window), single
  instance, the background service's lifetime.
- `dll/`: the DLL as the core sees it: `config_wire` (config.h), `dll_status`
  and `dll_wear` (reports the DLL writes), `wire_field` (their u32 unit),
  `dll_channel` (events), `dll_sync` (the one place that injects / applies),
  `payload` (the embedded copy), `theme_hold`.
- `edge/`: Edge itself: `version/` (pinned build, installed build, which
  features a build supports), `edge_watch` (new browser processes),
  `dev_mode_prompt`, `edge_user_data`, `legacy/` (carry-over from old names).
- `platform/`: `paths`, `settings` (settings.json), `shared.g.rs` (generated
  from the DLL's `// @share` markers by `tools/Export-SharedConstants.ps1`; never
  hand-edit), `actions/` (everything the window can ask for), `identity/`,
  `service/` (background service, `poll_thread`, paused toast).
- `setup/`: install / uninstall, start at sign-in (`startup_entry`), updates
  (`update_feed`, `update_watch`, `update_digest`).
- `themes/`: the theme library, its watchers, `package/` (manifest, CRX3,
  packer, Edge's loader) and `sources/` (store links, Edge's installed themes,
  the external-extensions key).
- `ui/`: `protocol.rs` (the window's messages), `view.rs` (state to View),
  `window_host` / `window_kit` / `tray_host` (the child processes), `wording`
  (the core's own sentences).

## Contracts (do not change by accident)

- `settings.json`'s shape and path (`platform/settings.rs`): older panels' files
  must still load.
- The config wire and event names must match `app/dll/src/core/config.h` and
  `dllmain.cpp`; `config_wire` asserts the size at compile time.
- `ui/protocol.rs` is the window's wire; `cargo test export_the_window_types`
  regenerates `../ui/protocol.g.ts`, and the lint gate fails when it is stale.
- `edge/legacy/` and `setup/startup_entry.rs` hold old names on purpose.

## Where to add

- A setting: a field in `Settings` / `Features` with `#[serde(default)]`, then
  the action that changes it in `platform/actions/panel_actions.rs`.
- A window action: a variant in `ui/protocol.rs` `Action`, its arm in
  `ui/window_host.rs`, its work in `panel_actions.rs`; regenerate the TS types.
- A DLL feature: `Feature` (+ `ALL`), `Features` (`is_on` / `set`), its bit in
  `dll_status::feature_bit` (from `shared.g.rs`), its config field in
  `config_wire` (mirroring config.h), `SwitchKey` and `view::switch_key`, and
  its card in `ui/panel_layout.rs`. Exhaustive matches make the compiler list
  each spot.

## Tests

`cargo test --workspace`: unit tests sit beside the code (`#[cfg(test)]`, or a
`tests.rs` child for settings, the protocol and the theme manifest). The wire
and report decoders, settings round-trips, version and support rules, theme
packing and store links are pure; the registry, kernel and process tests touch
only a throwaway HKCU key, our own process and system binaries. Gates: clippy
`--all-targets -D warnings`, `cargo fmt --check`, `cargo deny check`.
