// Unit tests for provider_script.h: what the page is given. What the script does
// there is tested in crates/split-core/src/voice_providers/tests.rs.
#include <string>
#include <string_view>
#include "check.h"
#include "voices/edge/providers/provider_script.h"

namespace edgeplus::voices {

using test::Check;

namespace {

void CheckServiceNames() {
  Check(ServiceNamesLiteral({.hasGoogle = true, .hasClaude = true}) ==
            "[\"Google\", \"Anthropic\", ]",
        "both services are named");
  Check(ServiceNamesLiteral({.hasClaude = true}) == "[\"Anthropic\", ]",
        "a service that is off is not named");
  Check(ServiceNamesLiteral(
            {.hasGoogle = true, .hasClaude = true, .hasChatgpt = true}) ==
            "[\"Google\", \"Anthropic\", \"OpenAI\", ]",
        "all three are named, in the order of their voices");
  Check(ServiceNamesLiteral({}) == "[]", "nobody is named with all off");
}

void CheckScriptText() {
  constexpr std::string_view kVoiceDetails =
      R"({"Microsoft Aria Online (Natural) - English":"Female \u00b7 Calm"})";
  const std::string script =
      ProviderPickerScript({.hasGoogle = true}, "x-token", "42", kVoiceDetails);
  Check(script.starts_with("((box, offered, linkNotes, edgeVoiceDetails) => {"),
        "the script is a function that is called", script);
  Check(script.ends_with(", [\"Google\", ], { boxName: \"42\", shown: "
                         "\"x-token-link-shown\", hidden: "
                         "\"x-token-link-hidden\" }, " +
                         std::string(kVoiceDetails) + ");\n"),
        "with the services that are on, what it tells the DLL with and what "
        "Microsoft says of its voices",
        script);
  Check(script.find("\"name\":\"Microsoft\",\"isEdgesOwn\":true") !=
            std::string::npos,
        "Edge's own voices have a provider", script);
}

void CheckLinkNotes() {
  Check(ScriptNoteOf("x-token-link-shown", "x-token") == ScriptNote::kLinkShown,
        "a box that tells its link is in it");
  Check(
      ScriptNoteOf("x-token-link-hidden", "x-token") == ScriptNote::kLinkHidden,
      "a box that tells its link is out");
}

}  // namespace

}  // namespace edgeplus::voices

int main() {
  return edgeplus::test::RunAll({&edgeplus::voices::CheckServiceNames,
                                 &edgeplus::voices::CheckScriptText,
                                 &edgeplus::voices::CheckLinkNotes});
}
