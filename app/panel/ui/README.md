# The panel's window (`ui/`)

A Node process the Rust core starts. It draws WinUI 3 through winui-svelte,
renders the View the core sends and answers with Actions, one JSON line each
way (`protocol.g.ts`, generated from `src-tauri/src/ui/protocol.rs`: never edit
it by hand).

## Files

- `main.ts`: the process; starts the Windows App SDK and the UI thread, relays the core's lines
- `own-request.ts`: the id-0 frame a process sends on its own, and the from-source check
- `zod-guard.ts`: a type guard from a zod schema, for objects used in place
- `tray/`: the notification-area icon, a process of its own (`tray.ts`; `run-tray.ts` from source)
- `dev/`: `winui dev` only: keeps the window up while the core rebuilds (`dev-server.ts`), hot module loading, the accessibility audit;
  `sandbox.ts`, the environment that keeps a core away from the real Edge, serves the tests too
- `window/worker.ts`: the UI thread; runs `host/run-session.ts` bundled, or `dev/hot-window.ts` from source
- `window/host/`: the session with the core (`session.ts`, `core-link.ts`) and `panel.svelte.ts`, the page's own state and actions
- `window/Shell.svelte`: the window and its title bar; `page/`: the scrolling page, its sections, notices and footer
- `window/cards/`: `CardFrame` and its title and description, `FeatureCard` (a switch), `InjectCard`, `UpdateCard`
- `window/theming/`: the Theming card's body, its theme list, rows (`row/`) and drag reorder (`reorder/`)
- `window/style/`: shared CSS classes and `presence.svelte.ts`, the in and out states of animated parts
- `window/wording/shared-wording.json`: the sentences the core says too (feature titles, the paused-build notice)

## Changing it

- A new switch: add it in the core (`Feature`, or `OwnCard` for one about Edge+ itself, then
  `cargo test export_the_window_types`), then a `FeatureCard` with `cardOf("key")` and the description
  in `window/page/PanelCards.svelte`; a feature's title goes in `shared-wording.json` under
  `featureTitles`, an own card's in its `title`
- A setting is the core's (`src-tauri/src/platform/`); the window only shows its card and sends `setSwitch`
- Words the window shows live in its `.svelte` markup; sentences the core says too live in
  `shared-wording.json`; the core's own (toasts, action errors) in `src-tauri/src/ui/wording.rs`
- Closed sets come from `protocol.g.ts` or an `as const` object (`theming/theme-vocabulary.ts`), never repeated literals
- Classes a component switches between are written out whole: the stylesheet check reads them at build time

## Tests

- `bun run test:js`: `dev/dev-server.test.ts` (supervisor, relay, core runner),
  `window/host/core-link.test.ts` (the View as a snapshot), `window/theming/reorder/reorder-math.test.ts`
- `bun run test:windows`: `test/window.test.ts` drives the real core in a sandbox through UI Automation
  (switches, the theme in each mode, the accessibility audit); run `cargo build` first
- `bun run check`: `winui check`, `tsc` and `svelte-check`
