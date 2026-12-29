// provider_script.h — the script that puts the "Provider" list into Read Aloud's voice
// box, and takes it out again. Pure: strings only. What it does there is
// crates/split-core/src/voice_providers/picker.js.
#pragma once
#include <string>
#include <string_view>
#include "find/text/web_text.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/script_note.h"

namespace edgeplus::voices {

// With what the script in the box named `boxName` tells of Edge's link.
[[nodiscard]] inline std::string LinkNotesLiteral(std::string_view token,
                                                  std::string_view boxName) {
  const auto marked = [token](ScriptNote note) {
    return web_text::JsStringLiteral(LanguageMark(token) +
                                     std::string(TagOf(note)));
  };
  std::string literal = "{ boxName: ";
  literal += web_text::JsStringLiteral(boxName);
  literal += ", shown: ";
  literal += marked(ScriptNote::kLinkShown);
  literal += ", hidden: ";
  literal += marked(ScriptNote::kLinkHidden);
  literal += " }";
  return literal;
}

// Lists Microsoft and the services of `offered`. With none of them the box is as
// Edge made it. `edgeVoiceDetails` is an object literal of what Microsoft says of
// each voice, by its name in Edge's list: "{}" while that is not known.
[[nodiscard]] inline std::string ProviderPickerScript(
    const ServiceSet& offered, std::string_view token, std::string_view boxName,
    std::string_view edgeVoiceDetails) {
  std::string script = "(";
  script += kProviderPickerScript;
  script += ")(";
  script += kVoiceProviderBox;
  script += ", ";
  script += ServiceNamesLiteral(offered);
  script += ", ";
  script += LinkNotesLiteral(token, boxName);
  script += ", ";
  script += edgeVoiceDetails;
  script += ");\n";
  return script;
}

}  // namespace edgeplus::voices
