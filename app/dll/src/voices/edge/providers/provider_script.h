// provider_script.h — the script that puts the "Provider" and "Audio output" lists into
// Read Aloud's voice box, and takes them out again. Pure: strings only. What it does
// there is crates/split-core/src/voice_providers/box/picker.js.
#pragma once
#include <array>
#include <string>
#include <string_view>
#include "find/text/web_text.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/script_note.h"

namespace edgeplus::voices {

// What the lists in a box are made of.
struct VoiceBoxContents {
  // Listed with Microsoft. With none of them the box is as Edge made it.
  ServiceSet listed;
  // Those of them whose account is disconnected: they have no voices to pick.
  ServiceSet disconnected;
  // An object literal of what Microsoft says of each voice, by its name in Edge's
  // list: "{}" while that is not known.
  std::string edgeVoiceDetails;
  // A literal of the playback devices, or "null" for no list of them.
  std::string outputs;
};

// Which box a script is for.
struct VoiceBoxIdentity {
  // Tells the boxes apart (VoiceBoxName).
  std::string name;
  // Whether its window has accounts of its own, so that it has the buttons for
  // them. An InPrivate one borrows the regular profile's.
  bool hasAccounts;
};

// The accounts of the services, as the script takes them.
[[nodiscard]] inline std::string AccountsLiteral(const ServiceSet& disconnected,
                                                 bool canChange) {
  std::string literal = "{ canChange: ";
  literal += canChange ? "true" : "false";
  literal += ", disconnected: ";
  literal += ServiceNamesLiteral(disconnected);
  literal += " }";
  return literal;
}

// With what the script in the box named `boxName` tells the DLL something.
[[nodiscard]] inline std::string NotesLiteral(std::string_view token,
                                              std::string_view boxName) {
  struct NamedNote {
    std::string_view name;
    ScriptNote note;
  };
  constexpr std::array kNotes{
      NamedNote{"lineShown", ScriptNote::kLineShown},
      NamedNote{"lineHidden", ScriptNote::kLineHidden},
      NamedNote{"output", ScriptNote::kAudioOutput},
      NamedNote{"signIn", ScriptNote::kSignIn},
      NamedNote{"connect", ScriptNote::kConnect},
      NamedNote{"switchAccount", ScriptNote::kSwitchAccount},
      NamedNote{"disconnect", ScriptNote::kDisconnect}};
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

[[nodiscard]] inline std::string ProviderPickerScript(
    const VoiceBoxContents& contents, std::string_view token,
    const VoiceBoxIdentity& box) {
  std::string script = "(";
  script += kProviderPickerScript;
  script += ")(";
  script += kVoiceProviderBox;
  script += ", ";
  script += ServiceNamesLiteral(contents.listed);
  script += ", ";
  script += AccountsLiteral(contents.disconnected, box.hasAccounts);
  script += ", ";
  script += NotesLiteral(token, box.name);
  script += ", ";
  script += contents.edgeVoiceDetails;
  script += ", ";
  script += contents.outputs;
  script += ");\n";
  return script;
}

// For a box that has the lists already: other `outputs`.
[[nodiscard]] inline std::string ShowOutputsScript(std::string_view outputs) {
  std::string script(kShowOutputsFunction);
  script += "(";
  script += outputs;
  script += ");\n";
  return script;
}

}  // namespace edgeplus::voices
