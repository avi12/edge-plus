// script_note.h — the mark by which the DLL knows an utterance of its own scripts,
// and what such a script tells with one: a text that is preloaded and never
// spoken. Pure: strings only.
#pragma once
#include <algorithm>
#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

namespace edgeplus::voices {

// What the `lang` of an utterance starts with when one of our voices is to say
// it, and the voice's server id follows; or when it tells something, and a tag
// follows.
[[nodiscard]] inline std::string LanguageMark(std::string_view token) {
  std::string mark(token);
  mark += '-';
  return mark;
}

// What follows our mark in an utterance's `lang`, or none when it isn't marked.
[[nodiscard]] inline std::optional<std::string_view> BehindMark(
    std::string_view lang, std::string_view token) {
  const std::string mark = LanguageMark(token);
  const bool isMarked = !token.empty() && lang.starts_with(mark);
  if (!isMarked) {
    return std::nullopt;
  }
  return lang.substr(mark.size());
}

enum class ScriptNote : uint8_t {
  // A reader's: the voice the user picked.
  kPick,
  // A reader's: the language of the page, of which no voice is listed yet.
  kPageLanguage,
  // A voice box's, its text being the box's name: whether there is anything on the
  // line under the voices now.
  kLineShown,
  kLineHidden,
  // A voice box's: the id of the playback device the user picked.
  kAudioOutput,
  // A voice box's, its text being the name of the service: the button for its
  // account that the user pressed.
  kSignIn,
  kConnect,
  kSwitchAccount,
  kDisconnect,
};

[[nodiscard]] constexpr std::string_view TagOf(ScriptNote note) {
  switch (note) {
    case ScriptNote::kPick:
      return "pick";
    case ScriptNote::kPageLanguage:
      return "language";
    case ScriptNote::kLineShown:
      return "line-shown";
    case ScriptNote::kLineHidden:
      return "line-hidden";
    case ScriptNote::kAudioOutput:
      return "audio-output";
    case ScriptNote::kSignIn:
      return "sign-in";
    case ScriptNote::kConnect:
      return "connect";
    case ScriptNote::kSwitchAccount:
      return "switch-account";
    case ScriptNote::kDisconnect:
      return "disconnect";
  }
  return "";
}

// What an utterance with this `lang` tells, or none for a text to be read.
[[nodiscard]] inline std::optional<ScriptNote> ScriptNoteOf(
    std::string_view lang, std::string_view token) {
  constexpr std::array kNotes{
      ScriptNote::kPick,        ScriptNote::kPageLanguage,
      ScriptNote::kLineShown,   ScriptNote::kLineHidden,
      ScriptNote::kAudioOutput, ScriptNote::kSignIn,
      ScriptNote::kConnect,     ScriptNote::kSwitchAccount,
      ScriptNote::kDisconnect};
  const std::optional<std::string_view> tag = BehindMark(lang, token);
  const auto note = std::ranges::find_if(kNotes, [&tag](ScriptNote candidate) {
    return tag == TagOf(candidate);
  });
  return note == kNotes.end() ? std::nullopt : std::optional(*note);
}

}  // namespace edgeplus::voices
