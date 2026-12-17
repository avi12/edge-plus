# theme/

Edge's look following Windows' light and dark: the installed theme, the pages
that follow it, reading mode, Create a remix, and the Cyberpunk skin's colours.
The detours themselves live in `edge/detours/` (`theme_detours.h`,
`colour_detours.h`); headers here decide and apply.

- `theme.h` — one theme per Windows mode, re-applied when Windows flips
- `theme_wear.h`, `theme_hold.h`, `theme_notice.h` — pure decisions: who chose
  the worn theme, a theme kept off, the "Installed theme" bubble
- `theme_tone.h` — pure: is a colour dark, blends, contrast

Subfolders:
- `follow/` — edge:// pages (and remix pages) follow the theme's light or dark
- `reading/` — reading mode's page theme per Windows mode
- `remix/` — Create a remix's Appearance remixes follow Edge's mode
  (docs/re/remix-theme.md); `remix/pages/` are the scripts and skin for its pages
- `skin/` — the Cyberpunk skin's palette, tabs and current tone

Where to add:
- a decision with no Edge or Win32 call: its own pure header, with a test
  under `test/theme/` mirroring the path
- an Edge call or offset: `edge/api/` and `edge/offsets.h`, never here

Tests: `test/theme/**/*_test.cpp` (tone, wear, hold, notice, followed pages,
reading themes, remix call/arguments/colours/scripts, skin palette and tabs).

Invariants: UI thread only. Page scripts are strings built by pure headers and
must stay idempotent: the polls run them again on every beat.
