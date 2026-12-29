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
  constexpr std::string_view kOutputs = R"({"inUse":"default","outputs":[]})";
  const std::string script =
      ProviderPickerScript({.offered = {.hasGoogle = true},
                            .edgeVoiceDetails = std::string(kVoiceDetails),
                            .outputs = std::string(kOutputs)},
                           "x-token", "42");
  Check(script.starts_with("((box, offered, notes, edgeVoiceDetails, "
                           "outputList) => {"),
        "the script is a function that is called", script);
  Check(script.ends_with(", [\"Google\", ], { boxName: \"42\", linkShown: "
                         "\"x-token-link-shown\", linkHidden: "
                         "\"x-token-link-hidden\", output: "
                         "\"x-token-audio-output\" }, " +
                         std::string(kVoiceDetails) + ", " +
                         std::string(kOutputs) + ");\n"),
        "with the services that are on, what it tells the DLL with, what "
        "Microsoft says of its voices and the playback devices",
        script);
  Check(script.find("\"name\":\"Microsoft\",\"isEdgesOwn\":true") !=
            std::string::npos,
        "Edge's own voices have a provider", script);
  Check(ShowOutputsScript(kOutputs) ==
            "globalThis.edgePlusVoiceProviders?.showOutputs?.(" +
                std::string(kOutputs) + ");\n",
        "a box is told of other devices");
}

void CheckNotes() {
  Check(ScriptNoteOf("x-token-link-shown", "x-token") == ScriptNote::kLinkShown,
        "a box that tells its link is in it");
  Check(
      ScriptNoteOf("x-token-link-hidden", "x-token") == ScriptNote::kLinkHidden,
      "a box that tells its link is out");
  Check(ScriptNoteOf("x-token-audio-output", "x-token") ==
            ScriptNote::kAudioOutput,
        "a box that tells the device picked in it");
}

}  // namespace

}  // namespace edgeplus::voices

int main() {
  return edgeplus::test::RunAll({&edgeplus::voices::CheckServiceNames,
                                 &edgeplus::voices::CheckScriptText,
                                 &edgeplus::voices::CheckNotes});
}
