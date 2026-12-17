# find/

The enhanced find: a RegExp, or a question for Copilot, typed into Edge's own
find bar. Edge's bar stays the only UI; anything else is Edge's own search.
Matches are drawn with the CSS Custom Highlight API, never by editing the DOM.

- `find.h` — installs the detours, turns the feature on and off, the poll tick
- `find_detours.h` — the detours on the find bar (`h_*` / `o_*` pairs)
- `find_session.h` — one `Session` per MultiContentsView; the state everything shares

`bar/` — the bar itself:
- `find_bar_session.h` — which session a bar belongs to; reset and close
- `find_options.h` — our switches' toggle ids, which are on, the query they make
- `find_toggles.h` — adds our switches and keeps them in step
- `find_decorations.h` — the `/` and `/flags` labels around the box
- `find_status.h` — the label: count, status, spinner; the user-facing messages
- `find_bar_width.h` — widening the bar for a question
- `find_keys.h` — Shift+Enter and multi-line paste with RegExp on
- `find_bar_text.h` — UTF-16 / UTF-8 conversion of the bar's text

`search/` — running a search or a question in the page:
- `find_search.h` — a RegExp search, stepping, clearing
- `find_ask.h` — a question: read paragraphs, ask in chunks, highlight the answer
- `find_poll.h` — the window timer while a question or a widened bar is live
- `find_scripts.h`, `ask_scripts.h` — the page scripts (isolated world)
- `tab_list.h` — a window's tabs by id

`text/` — pure logic, unit tested: `find_text.h`, `find_flags.h`,
`find_regex.h`, `web_text.h` (`test/find/*_test.cpp`).

Where to add:
- a new switch: its id in `edge/offsets.h`, then `find_options.h` and `find_toggles.h`
- a new RegExp flag: `text/find_flags.h` (and its toggle id in `find_options.h`)
- a new status sentence: `bar/find_status.h`

Invariants: every page-script callback re-finds its session with
`LiveSessionOf` / `SearchSessionOf` / `AskSessionOf`, since the bar may have
closed or moved on. Never run a script in a tab that `IsTabAlive` rejects.
