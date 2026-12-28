// provider_script.h — the script that puts the "Provider" list into Read Aloud's voice
// box, and takes it out again. Pure: strings only. What it does there is
// crates/split-core/src/voice_providers/picker.js.
#pragma once
#include <string>
#include "find/text/web_text.h"
#include "voices/edge/engine/service_set.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// The names of `offered`, as a JavaScript array.
[[nodiscard]] inline std::string ServiceNamesLiteral(
    const ServiceSet& offered) {
  std::string literal = "[";
  for (const Service service : kServices) {
    if (offered.Contains(service)) {
      literal += web_text::JsStringLiteral(NameOf(service));
      literal += ", ";
    }
  }
  literal += "]";
  return literal;
}

// Lists Microsoft and the services of `offered`. With none of them the box is as
// Edge made it.
[[nodiscard]] inline std::string ProviderPickerScript(
    const ServiceSet& offered) {
  std::string script = "(";
  script += kProviderPickerScript;
  script += ")(";
  script += kVoiceProviderBox;
  script += ", ";
  script += ServiceNamesLiteral(offered);
  script += ");\n";
  return script;
}

}  // namespace edgeplus::voices
