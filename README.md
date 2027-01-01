# Edge+

Live feature switches for Microsoft Edge. A desktop panel turns each feature on
or off, and Edge picks the change up the moment it is made — no restart, ever.

![One dark Edge tab split into four panes: a personal site, a GitHub profile and two repository pages, with the tabs in the vertical list](docs/images/split.png)

*One tab split into a 2 × 2 grid. In the tab list on the left, its four tabs sit
in two rows, just like the panes, and the focused pane's tab is the one filled
and cut at the corner.*

## Install

Download `EdgePlus-Setup.exe` from the latest
[release](https://github.com/avi12/edge-plus/releases) and open it. It installs
Edge+ for you alone (no administrator rights, no certificate): the app goes under
`%LOCALAPPDATA%\EdgePlus`, with a Start menu shortcut and an entry in Windows'
**Add or remove programs**, and it starts. Edge+ then updates itself.

To uninstall, use **Add or remove programs** (Settings, Apps, Installed apps),
or **Uninstall** from the Start menu entry. It removes the shortcut, the
start-at-sign-in entry and Edge+'s data, and tells the injected DLL to unload
itself; Edge keeps running, and never needs to be closed.

## Requirements

- Windows 10 version 2004 (build 19041) or later, 64-bit.
- Microsoft Edge (Stable, 64-bit) 159.0.4402.78, the one build the DLL is
  pinned to (`app/dll/src/edge/offsets.h`). On any other build every
  feature that calls into `msedge.dll` pauses itself and Edge is left
  untouched; see *Setup*.
- Run the panel as the same Windows user that runs Edge.

## Features

Everything below runs inside Edge from one DLL the panel injects — no
extension (`app/dll`, reverse-engineered in `docs/re/`) — except
hiding the developer-mode prompt, which only edits Edge's `Preferences`.

### Split view

- **Split into any grid** — grows Edge's *own* split view past two panes, side by
  side or stacked, inside the tab itself; each tab keeps its own layout, the way
  Arc does it. Every pane has its own address bar, dividers drag, and a pane's ⋯
  menu adds a pane above / below / left / right.
- **Drag a tab into a split** — drag a tab from the list onto a split and a
  preview shows where it lands as a new pane. Hold `Alt` while dragging a tab
  onto another tab, in the list or onto its page, to make the two a split: the
  dragged tab goes left, right, above or below as the preview shows.
- **The tab list mirrors the panes** — a split's tabs are spread over rows in
  the list in the order their panes read on screen, top to bottom and left to
  right, and follow along when panes are moved or swapped.
- **Move between panes** — `Shift + Alt` + an arrow key focuses the pane on that
  side, in the split you are on.

### Looks

- **Theme by Windows light and dark** — use one theme when Windows is in light
  mode and another when it is in dark, switched live when Windows flips, with no
  restart. Add themes from a Chrome Web Store / Edge Add-ons link or a local
  `.crx`; Edge's own theming engine paints them (the injected DLL only picks and
  applies the right one).
- **Cyberpunk skin** — with Theming on, every tab, in the vertical list and in
  the horizontal strip, becomes a Cyberpunk HUD plate: a straight leading edge
  and a 45° cut on its trailing bottom corner (in a split, only the focused
  pane's tab), no flared feet, and the selected tab in solid red with ink that
  reads on it, black on a dark theme and white on a light one's deeper red.
  Edge's own outline and colours are changed, so nothing is painted over the
  tab, and turning the skin off gives Edge's own tabs back. Info bars, dialog
  buttons, Read Aloud's bar and its "Voice options" wear it too
  (`app/dll/src/chrome/tabs/tab_shape.h`, `app/dll/src/theme/skin/cyberpunk_skin.h`).
- **Settings and extensions pages follow the theme** — `edge://settings` and
  `edge://extensions` take their light or dark from Windows or Edge's
  Appearance setting, never from the theme, so a dark theme on a light Windows
  leaves them white. With this on they follow the theme's own colors, live
  (including Theming's swap); a default-theme profile still follows Edge's
  Appearance setting. Only those two pages change; websites and every other
  Edge page keep what Edge decides (`docs/re/webui-color-scheme.md`).

### Fixes to Edge

- **Enhanced find: RegExp and Ask Copilot** — Edge's own `Ctrl + F`
  bar gets two modes, chosen by what you type in its box: `/pattern/i` is a
  RegExp search (every match highlighted, counted in the bar's own n/m, Enter
  steps), and `? where do they discuss pricing?` asks Copilot and highlights
  just the sentences that answer, wherever they are on the page. Anything else
  is Edge's own find, as are Edge pages and PDFs (`docs/re/find-bar.md`).
- **Voices for Read Aloud** — one card with a chip for each company whose voices you can add;
  any of them can be on together. All are off until you turn them on.
- **Google voices** — adds Google's voices to Edge's own Read Aloud, with the
  word being said highlighted as usual. Its "Voice options" get a "Provider"
  list, Microsoft first, and show the voices of the one you choose; choosing one
  switches to the voice you last used from it, or its first. Google's
  list of voices comes from Google: the ones it offers everyone, and all of them
  once you are signed in to Google.
  Edge+ keeps the voice you pick, for every page and after a restart. The
  text being read goes to Google only while a Google voice is picked. When
  Google can't be reached, the closest Microsoft voice reads on, and the text
  goes to Microsoft then (`docs/PRIVACY.md`, `docs/re/read-aloud-voices.md`).
- **Anthropic voices** — adds the read-aloud voices of claude.ai in the same
  way, with a "Language" field to find one of Claude's languages by typing: it starts with
  the page's. You need to be signed in to claude.ai in the Edge profile you read in.
  An account with several organizations is asked under the one you used last on claude.ai.
  The text being read goes to Anthropic, under your own claude.ai account, only
  while one of them is picked. Edge+ asks through Edge's own network code and
  opens no tab or page for it. When Claude can't read, a Microsoft voice reads on, and when
  that is because your sign-in has ended, a notice in Edge says so. Edge+ uses
  whichever account Edge is signed in with, and follows by itself when that changes. "Voice
  options" shows which one that is, with a "Switch account" button; while nobody is signed
  in there is a "Connect" button. Each opens claude.ai's own page for that in a tab. This
  uses a private interface of claude.ai that can stop working at any time, and
  Anthropic's consumer terms do not allow automated access to it: turning it on
  is your own decision (`docs/PRIVACY.md`). In an InPrivate window the voices speak
  through the regular profile it was opened from, under that profile's account, and
  only after you choose Anthropic or one of its voices there; a Guest window has none.
- **OpenAI voices** — adds the voices of ChatGPT's read-aloud button in the same
  way, each with the description ChatGPT gives it. You need to be signed in to
  chatgpt.com in the Edge profile you read in. The text being read goes to OpenAI,
  under your own ChatGPT account, only while one of them is picked. ChatGPT reads
  in the voice set in your account, so the one you pick becomes your voice everywhere
  in ChatGPT. Edge+ asks
  as it does for Anthropic's, and keeps the last list
  of voices in a small file that it deletes when you turn the switch off. When
  ChatGPT can't read, a Microsoft voice reads on. The account is found, shown
  with its picture, and connected or switched as Anthropic's is. This uses a private interface of
  chatgpt.com that can stop working at any time, and OpenAI's terms may not allow
  automated access to it: turning it on is your own decision (`docs/PRIVACY.md`).
  InPrivate works as for Anthropic's voices.
- **Microsoft voices by language** — lists the voices Edge has itself by their
  language: Read Aloud's "Voice options" get a "Language" field, which starts with the
  page's and finds another one by typing. Below it are only the voices of that language.
  A voice of another language than the page's reads that page only; on the next one Edge
  goes back to a voice of the page's language. It works without any company's voices and
  is off until you turn it on.
- **Audio output for Read Aloud** — adds an "Audio output" list to the same "Voice
  options". It sends all voices, Microsoft's too, to the speakers or headphones you
  choose, also while one is reading; Edge's other sound stays where it is. It works
  without any company's voices and is off until you turn it on. While it is off, every
  voice is heard from Windows' default device, and the one you chose is kept for the next
  time.
- **Ask to handle links, like Chrome** — when a site such as Gmail offers to
  open email or calendar links, Edge's address-bar handler icon stays an open
  question: closing its bubble or answering "Just this time" no longer blocks
  the site for good, and turning it on lifts the blocks already on record
  (Edge has no page for them) (`docs/re/protocol-handlers.md`).
- **Allow remote debugging per session** — adds "Allow this session" to Edge's
  "Allow remote debugging?" prompt, open or yet to open. Once clicked, apps are
  let in without asking, with full control of the browser, until every Edge
  window has closed or the switch goes off (`docs/re/remote-debugging-prompt.md`).
- **Hide the developer-mode prompt** — stops Edge asking to turn off
  developer-mode extensions at startup.

### Edge+ itself

- **Updates itself** — checks this repository for a newer release at start and
  every six hours, downloads the new version in the background and checks it, then
  offers **Restart to update** in the window. Edge keeps running through it.
  The "Check for updates" switch turns it off. The only other connections
  are to Google, for *Google voices*, to claude.ai, for *Anthropic voices*, to chatgpt.com, for
  *OpenAI voices*, and, with any of the three or *Microsoft voices by language* on, to Microsoft
  for what it says of its own voices (`docs/RELEASING.md`).

Removed for now: the Gemini integration (Gemini in a side panel from the
toolbar chat button, with tab sharing). Copilot is the only assistant. The code
is in git history at `4ee5113`; the notes are in
`docs/re/removed-gemini-integration.md`.

## How it fits together

```
app/
  panel/         the panel: a Rust core (its edge-native crate holds all its
                 Win32) and a WinUI 3 window drawn from TypeScript, with one
                 switch per feature, in titled sections
  dll/           the C++ DLL the panel injects into Edge's browser process
```

[ARCHITECTURE.md](ARCHITECTURE.md) has the full picture: the components, how a
switch reaches the DLL, and how the split model works.

The panel keeps the user's choices in `%LOCALAPPDATA%\EdgePlus\settings.json` and
drives each feature directly. Every Win32 action — enumerating Edge's browser
processes, injecting (or ejecting) `edgeplus-split.dll`, adding a theme through
Edge's external-extension loader, snoozing the developer-mode prompt — lives in
the core's `edge-native` crate, the only place with `unsafe`. The split DLL
travels inside the panel binary and is unpacked beside the settings, so the DLL
always matches the build. Started with Windows, the panel runs with no window
and watches for an Edge update.

The split and the theming share one injected DLL, driven by a small config file
(`edgeplus-config.bin`) the DLL re-reads whenever a named event is signalled.
Turning the split off breaks any split of three or more panes back into
standalone tabs first, so nothing Edge can't render on its own is left behind.

## Setup

Install Edge+ with `EdgePlus-Setup.exe`; see *Install* above. To build it
yourself:

```powershell
cd app\panel
bun install; bun run restore    # once: the Windows App SDK and the window's bindings
bun run build                    # -> src-tauri\target\release\edgeplus.exe
```

Open the panel, open Edge, and flip the switches. There is no extension to load
and nothing to pre-install: on first start the panel installs the Windows App
SDK runtime its window needs, for the current user.

![The Edge+ panel](https://github.com/user-attachments/assets/fb3112b4-a4bd-40ba-8222-f91e51852097)

The split DLL is pinned to one `msedge.dll` build (`app/dll/src/edge/offsets.h`);
on any other build it refuses to hook and the split simply does nothing, so it is
always safe to leave on. The panel reads that build from `offsets.h` at compile
time and compares it with the `msedge.dll` each Edge browser process actually
loaded — at start, whenever a new browser process appears (which is how an
update's restart shows up) and whenever Edge's installed `msedge.exe` changes.
On any other build it pauses every feature that calls into `msedge.dll` (hiding
the developer-mode prompt only edits `Preferences` and keeps running), keeps the
user's choices so they apply again on a supported build, says so on each card
(and by one toast when the window is closed), and never injects into that Edge.

## Develop

The panel (Rust, Node 24 and Bun, Windows App SDK 2.2; in `app/panel`):

```powershell
bun run app       # the full panel from source (it injects into Edge)
bun run dev       # the real core in a sandbox, the window hot reloading (your Edge is untouched)
bun run test      # node --test for the window, cargo test for the core
bun run build     # the window kit, then the release exe that embeds it
pwsh ..\..\tools\lint.ps1    # the C++ gate and the panel's own linters
```

The native split DLL:

```powershell
app\dll\build.cmd       # -> build\edgeplus-split.dll and inject.exe
app\dll\test\run.cmd    # the pure-logic unit tests
pwsh tools\lint.ps1              # clang-format/-tidy for the C++
```

## License

Edge+ is free and open source under the [Apache License 2.0](LICENSE).

You may use, change and redistribute it, including in a fork or a product, as
long as you keep the [NOTICE](NOTICE) file, which credits the author, Avi
(<https://avi12.com>), and say what you changed. It comes with no warranty.

It reverse-engineers one build of a Microsoft product and is not affiliated
with Microsoft. "Microsoft Edge" is a trademark of Microsoft Corporation.
