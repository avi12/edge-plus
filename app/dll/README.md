# edgeplus-split — native N-pane split for Edge

Grows Microsoft Edge's built-in split view past its two-pane limit by injecting a
DLL into the browser process and reshaping `MultiContentsView`'s geometry. This is
the "no extension, hot-swappable DLL" path (see `docs/re/split-view-abi.md` for the
reverse-engineered ABI). Authorized personal customization of the user's own Edge.

## Status

- [x] **Reverse-engineering** — Microsoft's public PDB for `msedge.dll` gives full
      symbols; the split engine, its struct offsets and the exact two-pane cap
      sites are mapped (`docs/re/`).
- [x] **Feasibility proven** — `edgeplus-split.dll` injects into Edge's browser
      process (no Code Integrity Guard there), locates `msedge.dll`, and MinHook
      installs on the verified RVAs; offsets resolve correctly live. The DLL reads
      the split's live pane count through the hooks.
- [x] N-pane geometry — `CalculateProposedLayout` tiles a directional split tree
- [x] N-pane insert — the `index < 2` guard lifted; containers grow with the split
- [x] Hot-keys (`Ctrl+Shift+Alt` + arrows / A / S / X): directional add, swap, collapse
- [x] Animated transitions — add / swap / collapse ease each pane into place
      (~220 ms); window resizes snap; off when Windows "Animation effects" is off
- [x] Drag-to-rearrange panes — a grip in each pane's hover bar; drop beside a
      pane, on the split's outer edge, or on a pane's centre to swap
- [x] Close a pane — its X closes just that pane; the rest reflow, animated
- [x] Dividers — drag between any two panes; proportions persist; double-click
      one to even out the split it divides
- [x] ⋯ "Add pane" — a d-pad on the pane bar's ⋯ adds a pane beside that pane
      (`docs/re/pane-menu.md`); it opens on Edge's tab offer, where picking a
      tab or the X acts on that pane alone (`docs/re/split-offer.md`)
- [x] Alt + drag a tab — hovering a split's tab shows that split; dropping on
      it docks the tab as a new pane (`docs/re/tab-drag.md`)
- [x] New-tab links in a split — the ⋯ toggle "Open left links to the right"
      off: a pane's `target=_blank` link opens in that pane; on: in a new pane
      right of it (`docs/re/split-links.md`)
- [x] Move between panes — `Shift+Alt` + an arrow key focuses the pane on that
      side (parity with the extension's pane focus)
- [x] Companion-app toggle: inject / unload / hot-swap from the panel; toggling
      off breaks every split of 3+ panes back into standalone tabs first

## Source layout

`dllmain.cpp` and `inject.cpp` sit at `src/`; every header lives in a folder by concern.

| folder | concern |
|---|---|
| `core/` | config wire, log, handles, control channel, verification, focus |
| `edge/` | RVAs and offsets, hooks, Edge geometry |
| `edge/api/` | the calls into msedge.dll and the Edge struct fields, one header per area: `tabs/`, `split/`, `ui/`, `find_bar/`, `page/`, `network/`, `window/`, `speech/` over `binding.h`, `memory.h`, `strings.h` |
| `edge/detours/` | the detours the hooks install |
| `edge/resolve/` | finding the offsets again in another Edge build: signatures, bodies, verdicts, feature availability |
| `layout/` | the panes on screen: geometry, live state, motion, collapse, repaint |
| `layout/tree/` | the pure split tree: edits, moves, seams, neighbours, docking, the tab grid |
| `split/` | split data and operations, panes, tabs, control codes, links, offers |
| `chrome/pane/` | a pane's dividers, grip, drag, drop overlay, menus and icons |
| `chrome/tabs/` | tab outline and edge, repaint, tab drags, the tab list's rows, live preview |
| `find/` | the enhanced find: its entry, session and detours; `bar/` the find bar, `search/` the page and assistant searches, `text/` pure text and flags |
| `assistant/` | Ask / assistant chat, chat menu, scripts and target |
| `theme/` | the light and dark theme pair: install, wear, hold, notice, tone |
| `theme/follow/` | web UI pages (and Create a remix's) following the theme's light or dark |
| `theme/skin/` | the Cyberpunk skin's palette, tabs and current tone |
| `theme/reading/` | reading mode's page theme, its scripts and choices |
| `theme/remix/` | Appearance remixes on sites: the switch, colour pair, call rewrite, page helper |
| `theme/remix/pages/` | Create a remix's own pages: the skin, the colour selector, the wheel bridge |
| `permissions/` | a site's protocol handler requests |
| `voices/edge/` | Google's, Claude's and ChatGPT's voices in Read Aloud (`docs/re/read-aloud-voices.md`): `reader/` the page script that lists them and has a Microsoft voice read on when they can't, the detours that take their texts, `engine/` what Edge talks to, with `speaker.h` over the speaker in Rust, `providers/` the lists in the voice box |
| `voices/edge/network/` | has Edge's own network code ask a service's site (claude.ai, chatgpt.com, gemini.google.com) what Rust wants, with the sign-in of the reader's regular profile: `exchanges.h` the queue and who still waits, `edge_network.h` over `edge/api/network/`; nothing outlives its profile, its site's switch or the DLL |

The speaker itself is Rust, in `crates/`, linked into the DLL as a static library:

| folder | concern |
|---|---|
| `split-core/` | logic only: no `unsafe`, no Windows, no Edge |
| `split-core/src/speech/` | the speaker: which text is fetched, played and reported; `timing/` finds each word in the sound |
| `split-core/src/google/` | what Google's speech service is asked and answers: the voices, `wire/` its messages, `words/` which word a mark is on; and Gemini's list of them |
| `split-core/src/service_network/` | how any service is asked at its site through Edge's network code: the sites, `boundary.rs` what C++ takes and gives, `exchange/` a request or a connection and how long it is waited for, the failures |
| `split-core/src/voice_lists/` | from what a service says of its voices to the reader's table, for every service |
| `split-core/src/claude/` | what claude.ai is asked and answers: the organization, the voices, the speech |
| `split-core/src/chatgpt/` | the same for chatgpt.com: the account, its voices, the speech and its MP3 frames |
| `split-core/src/voice_providers/` | whose voices there are, with their logos, and the script of the lists in the voice box |
| `split-core/src/audio/` | speech stretched to another speed, and the clock of what is heard |
| `split-native/` | every Win32 and COM call, and `boundary.rs`, the C functions the C++ calls |

- `voices/edge/engine/speech_engine.g.h` is the C++ side of the boundary: voices, events,
  structs and functions. `split-native`'s build script writes it, so change the Rust.
- Google answers nothing any more: the key's marker in `google/api_key_page.rs`. A
  field of its messages moved: the enums in `google/wire/messages.rs`.
- Claude or ChatGPT answers nothing any more: `claude/`, `chatgpt/`. They ask a private
  interface of the site, through the user's own session, which only Edge ever sees.
- Neither a text nor the key is ever logged, and no thread outlives the speaker, so
  the DLL can be unloaded.

## Build

```powershell
.\build.cmd      # -> build\edgeplus-split.dll and build\inject.exe (MSVC Build Tools, Rust)
test\run.cmd      # the tests of both halves
```

## Test against your own Edge (never your main windows)

Launch an isolated instance, then inject:

```powershell
$prof = "$env:TEMP\edgeplus-split-test"
Start-Process 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe' `
  "--user-data-dir=$prof","--new-window","https://example.com"
# find the browser pid (msedge.exe with that profile, no --type=), then:
.\build\inject.exe <browser-pid> "$PWD\build\edgeplus-split.dll"
```

The DLL logs to `%LOCALAPPDATA%\EdgePlus\split-native.log`.
