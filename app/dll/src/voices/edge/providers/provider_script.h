// provider_script.h — the script that puts the "Provider" and "Audio output" lists into
// Read Aloud's voice box, and takes them out again. Pure: strings only. What it does
// there is crates/split-core/src/voice_providers/picker.js.
#pragma once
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
  ServiceSet offered;
  // An object literal of what Microsoft says of each voice, by its name in Edge's
  // list: "{}" while that is not known.
  std::string edgeVoiceDetails;
  // A literal of the playback devices, or "null" for no list of them.
  std::string outputs;
};

// With what the script in the box named `boxName` tells the DLL something.
[[nodiscard]] inline std::string NotesLiteral(std::string_view token,
                                              std::string_view boxName) {
  const auto marked = [token](ScriptNote note) {
    return web_text::JsStringLiteral(LanguageMark(token) +
                                     std::string(TagOf(note)));
  };
  std::string literal = "{ boxName: ";
  literal += web_text::JsStringLiteral(boxName);
  literal += ", linkShown: ";
  literal += marked(ScriptNote::kLinkShown);
  literal += ", linkHidden: ";
  literal += marked(ScriptNote::kLinkHidden);
  literal += ", output: ";
  literal += marked(ScriptNote::kAudioOutput);
  literal += " }";
  return literal;
}

[[nodiscard]] inline std::string ProviderPickerScript(
    const VoiceBoxContents& contents, std::string_view token,
    std::string_view boxName) {
  std::string script = "(";
  script += kProviderPickerScript;
  script += ")(";
  script += kVoiceProviderBox;
  script += ", ";
  script += ServiceNamesLiteral(contents.offered);
  script += ", ";
  script += NotesLiteral(token, boxName);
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
