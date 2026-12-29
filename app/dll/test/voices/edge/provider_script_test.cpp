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
      ProviderPickerScript({.listed = {.hasGoogle = true, .hasClaude = true},
                            .disconnected = {.hasClaude = true},
                            .edgeVoiceDetails = std::string(kVoiceDetails),
                            .outputs = std::string(kOutputs)},
                           "x-token", {.name = "42", .hasAccounts = true});
  Check(script.starts_with("((box, offered, accounts, notes, edgeVoiceDetails, "
                           "outputList) => {"),
        "the script is a function that is called", script);
  Check(script.ends_with(", [\"Google\", \"Anthropic\", ], { canChange: true, "
                         "disconnected: [\"Anthropic\", ] }, " +
                         NotesLiteral("x-token", "42") + ", " +
                         std::string(kVoiceDetails) + ", " +
                         std::string(kOutputs) + ");\n"),
        "with the services that are on, whose account is disconnected, what it "
        "tells the DLL with, what "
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
  const std::string literal = NotesLiteral("x-token", "42");
  Check(literal.starts_with("{ boxName: \"42\", lineShown: "
                            "\"x-token-line-shown\", lineHidden: "
                            "\"x-token-line-hidden\", output: "
                            "\"x-token-audio-output\", signIn: "
                            "\"x-token-sign-in\", "),
        "each note has a name in the script", literal);
  Check(ScriptNoteOf("x-token-line-shown", "x-token") == ScriptNote::kLineShown,
        "a box with something on the line under the voices");
  Check(
      ScriptNoteOf("x-token-line-hidden", "x-token") == ScriptNote::kLineHidden,
      "a box with nothing on it");
  Check(ScriptNoteOf("x-token-disconnect", "x-token") ==
                ScriptNote::kDisconnect &&
            ScriptNoteOf("x-token-switch-account", "x-token") ==
                ScriptNote::kSwitchAccount,
        "a box that tells which button was pressed");
  Check(ServiceNamed("Anthropic") == Service::kClaude &&
            ServiceNamed("Microsoft") == std::nullopt,
        "and whose account it is for");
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
