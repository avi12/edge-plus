// reader_script.h — the scripts that put our voices into Read Aloud, take
// them out again, and the mark by which the DLL knows an utterance of theirs.
// Pure: strings only.
#pragma once
#include <cstdint>
#include <functional>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include "find/text/web_text.h"
#include "voices/edge/engine/chosen_voice.h"
#include "voices/edge/reader/reader_prelude.h"
#include "voices/edge/reader/reader_speech.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/reader/voice_names.g.h"

namespace edgeplus::voices {

// What the `lang` of an utterance starts with when one of our voices is to say
// it; the voice's server id follows.
[[nodiscard]] inline std::string LanguageMark(std::string_view token) {
  std::string mark(token);
  mark += '-';
  return mark;
}

// What an InPrivate window's voice of an account says in its name (a short note
// the list shows beside the voice's own words).
inline constexpr std::string_view kPrivateAccountNote =
    "regular profile's account";

// What follows the mark when the voice was picked in an InPrivate window.
inline constexpr std::string_view kPrivatePickTag = "private/";

// What a reader's script tells the DLL: a text that is preloaded and never
// spoken, with one of these tags behind the mark.
enum class ReaderNote : uint8_t {
  // The voice the user picked.
  kPick,
  // The language of the page, of which no voice is listed yet.
  kPageLanguage,
};
inline constexpr std::string_view kPickTag = "pick";
inline constexpr std::string_view kPageLanguageTag = "language";

// The voices of every table as one array. A table is one that Rust writes, an
// array too, in plain ASCII: `[{"service":"Google","name":"Nova",
// "description":"Calm","id":"google-nova","isFemale":false,"english":"en-US",
// "language":"en","readsAnyLanguage":true}]`. The id is what a marked text
// carries behind the mark: the service's prefix first, so that no id of one
// service can name a voice of another.
[[nodiscard]] inline std::string VoicesLiteral(
    std::span<const std::string> tables) {
  std::string literal = "[\n";
  for (const std::string& table : tables) {
    literal += "  ...";
    literal += table;
    literal += ",\n";
  }
  literal += "]";
  return literal;
}

// `const NAME = VALUE;`, a line of the prelude.
[[nodiscard]] inline std::string JsConstant(std::string_view name,
                                            std::string_view value) {
  std::string line = "const ";
  line += name;
  line += " = ";
  line += value;
  line += ";\n";
  return line;
}

// What every run of the prelude has in common: its code and what the code is
// written with.
[[nodiscard]] inline std::string ReaderCode() {
  std::string code = JsConstant(
      "reader", web_text::JsStringLiteral(reader_prelude::kStateName));
  code += JsConstant("accountServices", ServiceNamesLiteral(kAccountServices));
  code += JsConstant("privateAccountNote",
                     web_text::JsStringLiteral(kPrivateAccountNote));
  code +=
      JsConstant("privatePickTag", web_text::JsStringLiteral(kPrivatePickTag));
  code += JsConstant("pickTag", web_text::JsStringLiteral(kPickTag));
  code += JsConstant("pageLanguageTag",
                     web_text::JsStringLiteral(kPageLanguageTag));
  code += reader_prelude::kVoiceNames;
  code += reader_prelude::kPageLanguage;
  code += reader_prelude::kVoiceList;
  code += reader_prelude::kSimilarVoice;
  code += reader_prelude::kReading;
  code += reader_prelude::kInstall;
  code += reader_prelude::kStart;
  return code;
}

// Goes in front of Edge's Read Aloud script, and runs alone in a reader that is
// already open, whose list it changes to the voices of `tables`. A second run
// also takes the new token and wakes the voices. It never throws, or Edge's
// script behind it would not run. `keptPick` is the voice last picked, a
// literal that Rust writes, or empty when none was.
[[nodiscard]] inline std::string ReaderPrelude(
    std::string_view token, std::span<const std::string> tables,
    bool isPrivateWindow, std::string_view keptPick) {
  const std::string code = ReaderCode();
  const std::string version =
      std::to_string(std::hash<std::string_view>{}(code));
  std::string script(reader_prelude::kOpening);
  script += JsConstant("version", web_text::JsStringLiteral(version));
  script += JsConstant("mark", web_text::JsStringLiteral(LanguageMark(token)));
  script += JsConstant("offered", VoicesLiteral(tables));
  script += JsConstant("isPrivateWindow", isPrivateWindow ? "true" : "false");
  script += JsConstant("keptPick", keptPick.empty() ? "null" : keptPick);
  script += code;
  return script;
}

// Calls `METHOD()` of the voices the prelude left in this world, if it did.
[[nodiscard]] inline std::string ReaderStateCall(std::string_view method) {
  std::string script = "Object.getOwnPropertyDescriptor(globalThis, ";
  script += web_text::JsStringLiteral(reader_prelude::kStateName);
  script += ")?.value.";
  script += method;
  script += "();\n";
  return script;
}

// Before the DLL goes: speaking with one of our voices pauses the reader at
// once. They stay listed, since Edge saves one of Microsoft's over a
// pick that leaves the list.
[[nodiscard]] inline std::string ReaderSleepScript() {
  return ReaderStateCall("sleep");
}

// Both switches are off: the list and the page's speech are as Edge made them.
[[nodiscard]] inline std::string ReaderRemoveScript() {
  return ReaderStateCall("remove");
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

// What an utterance with this `lang` tells, or none for a text to be read.
[[nodiscard]] inline std::optional<ReaderNote> ReaderNoteOf(
    std::string_view lang, std::string_view token) {
  const std::optional<std::string_view> tag = BehindMark(lang, token);
  if (tag == kPickTag) {
    return ReaderNote::kPick;
  }
  if (tag == kPageLanguageTag) {
    return ReaderNote::kPageLanguage;
  }
  return std::nullopt;
}

// The voice an utterance's `lang` is marked with, or none for a language that is
// none of ours. Behind the mark come a service's prefix and the id that service
// knows the voice by, so what a service names is never read as another's.
[[nodiscard]] inline std::optional<ChosenVoice> MarkedVoice(
    std::string_view lang, std::string_view token) {
  const std::optional<std::string_view> marked = BehindMark(lang, token);
  if (!marked) {
    return std::nullopt;
  }
  std::string_view named = *marked;
  const bool isPrivatePick = named.starts_with(kPrivatePickTag);
  if (isPrivatePick) {
    named.remove_prefix(kPrivatePickTag.size());
  }
  for (const Service service : kServices) {
    const std::string_view prefix = MarkPrefixOf(service);
    if (!named.starts_with(prefix)) {
      continue;
    }
    const std::string_view id = named.substr(prefix.size());
    if (id.empty()) {
      return std::nullopt;
    }
    return ChosenVoice{.service = service,
                       .voice = std::string(id),
                       .isPrivatePick = isPrivatePick};
  }
  return std::nullopt;
}

}  // namespace edgeplus::voices
