# assistant/

Asking Copilot a question behind the scenes for the find bar's Ask switch
(`find/search/find_ask.h` is the caller), and removing a chevron an earlier
Edge+ left beside Edge's toolbar chat button. Edge has no API that returns an
answer, so the chat page is read by our own scripts.

- `assistant_chat.h` — the entry points: `Ask`, `Cancel`, `ReleasePanel`, `Tick`
- `chat_session.h` — one `Chat` per window, its `Phase`, how it ends and is sent
- `chat_steps.h` — each phase advanced one poll at a time
- `chat_scripts.h` — the scripts that arm, read and stop the chat page
- `chat_target.h` — the assistant's name and the selectors its page is read by
- `ask_text.h` — pure: the page's sentences and the prompts that carry them
- `ask_reply.h` — pure: the reply read into sentences to highlight
- `assistant.h` — removing the old chevron beside the chat button

Where to change:
- Copilot's web app changed its markup: `chat_target.h` only
  (docs/re/find-bar.md records what was verified)
- a new phase: `Phase` in `chat_session.h`, its step in `chat_steps.h`, its
  branch in `assistant_chat.h`'s `Tick`

Tests: `test/assistant/ask_text_test.cpp`, `test/assistant/chat_target_test.cpp`.

Invariants: one question per window; a new one replaces the old, whose callback
never runs. A script answer for an older `token` is dropped (`Current`).
Everything runs on the UI thread.
