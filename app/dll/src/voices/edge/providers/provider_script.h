// provider_script.h — the script that puts our lists (provider_boxes.h) into
// Read Aloud's voice box, and takes them out again. Pure: strings only. What it
// does there is crates/split-core/src/voice_providers/box/picker.js.
#pragma once
#include <array>
#include <string>
#include <string_view>
#include "find/text/web_text.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/script_note.h"

namespace edgeplus::voices {

// What the lists in a box are made of. A box with none is as Edge made it.
struct VoiceBoxContents {
  // Listed with Microsoft; none of them, no list of providers.
  ServiceSet offered;
  // Whether Microsoft's voices are listed by language.
  bool hasEdgesLanguages;
  // An object literal of what Microsoft says of each voice, by its name in Edge's
  // list: "{}" while that is not known.
  std::string edgeVoiceDetails;
  // A literal of the playback devices, or "null" for no list of them.
  std::string outputs;
};

// What a box knows of the accounts of its window's profile.
struct VoiceBoxAccounts {
  // The services that said nobody is signed in to them.
  ServiceSet signedOut;
  // An object literal of who is signed in, by the services' names: "{}" while
  // nobody is known. It is never logged or kept.
  std::string signedIn;
  // Whether that can be changed from its window. An InPrivate one borrows the
  // regular profile's accounts.
  bool canConnect;
};

[[nodiscard]] inline std::string AccountsLiteral(
    const VoiceBoxAccounts& accounts) {
  std::string literal = "{ signedOut: ";
  literal += ServiceNamesLiteral(accounts.signedOut);
  literal += ", signedIn: ";
  literal += accounts.signedIn;
  literal += ", canConnect: ";
  literal += accounts.canConnect ? "true" : "false";
  literal += " }";
  return literal;
}

// Which box a script is for.
struct VoiceBoxIdentity {
  // Tells the boxes apart (VoiceBoxName).
  std::string name;
  VoiceBoxAccounts accounts;
};

// With what the script in the box named `boxName` tells the DLL something.
[[nodiscard]] inline std::string NotesLiteral(std::string_view token,
                                              std::string_view boxName) {
  struct NamedNote {
    std::string_view name;
    ScriptNote note;
  };
  constexpr std::array kNotes{
      NamedNote{"layout", ScriptNote::kBoxLayout},
      NamedNote{"output", ScriptNote::kAudioOutput},
      NamedNote{"connect", ScriptNote::kConnect},
      NamedNote{"switchAccount", ScriptNote::kSwitchAccount}};
  std::string literal = "{ boxName: ";
  literal += web_text::JsStringLiteral(boxName);
  for (const auto& [name, note] : kNotes) {
    literal += ", ";
    literal += name;
    literal += ": ";
    literal += web_text::JsStringLiteral(LanguageMark(token) +
                                         std::string(TagOf(note)));
  }
  literal += " }";
  return literal;
}

[[nodiscard]] inline std::string ContentsLiteral(
    const VoiceBoxContents& contents) {
  std::string literal = "{ offered: ";
  literal += ServiceNamesLiteral(contents.offered);
  literal += ", hasEdgesLanguages: ";
  literal += contents.hasEdgesLanguages ? "true" : "false";
  literal += ", edgeVoiceDetails: ";
  literal += contents.edgeVoiceDetails;
  literal += ", outputs: ";
  literal += contents.outputs;
  literal += " }";
  return literal;
}

[[nodiscard]] inline std::string ProviderPickerScript(
    const VoiceBoxContents& contents, std::string_view token,
    const VoiceBoxIdentity& box) {
  std::string script = "(";
  script += kProviderPickerScript;
  script += ")(";
  script += kVoiceProviderBox;
  script += ", ";
  script += ContentsLiteral(contents);
  script += ", ";
  script += AccountsLiteral(box.accounts);
  script += ", ";
  script += NotesLiteral(token, box.name);
  script += ");\n";
  return script;
}

// For a box that has the lists already: `function` is one that its script left
// there, and `shown` a literal of what it is to show now.
[[nodiscard]] inline std::string ShowScript(std::string_view function,
                                            std::string_view shown) {
  std::string script(function);
  script += "(";
  script += shown;
  script += ");\n";
  return script;
}

}  // namespace edgeplus::voices
