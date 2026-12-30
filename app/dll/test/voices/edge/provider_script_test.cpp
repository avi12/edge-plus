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
  const VoiceBoxAccounts kAccounts{.signedOut = {.hasClaude = true},
                                   .signedIn = R"({"OpenAI":null})",
                                   .canConnect = true};
  constexpr std::string_view kAccountsLiteral =
      "{ signedOut: [\"Anthropic\", ], signedIn: {\"OpenAI\":null}, "
      "canConnect: true }";
  const std::string script =
      ProviderPickerScript({.offered = {.hasGoogle = true, .hasClaude = true},
                            .hasEdgesLanguages = true,
                            .edgeVoiceDetails = std::string(kVoiceDetails),
                            .outputs = std::string(kOutputs)},
                           "x-token", {.name = "42", .accounts = kAccounts});
  Check(script.starts_with("((...given) => {"),
        "the script is a function that is called", script);
  Check(script.ends_with(", { offered: [\"Google\", \"Anthropic\", ], "
                         "hasEdgesLanguages: true, edgeVoiceDetails: " +
                         std::string(kVoiceDetails) +
                         ", outputs: " + std::string(kOutputs) + " }, " +
                         std::string(kAccountsLiteral) + ", " +
                         NotesLiteral("x-token", "42") + ");\n"),
        "with what the lists are made of, who is signed out and what it tells "
        "the DLL with",
        script);
  Check(ContentsLiteral({.offered = {},
                         .hasEdgesLanguages = false,
                         .edgeVoiceDetails = "{}",
                         .outputs = "null"}) ==
            "{ offered: [], hasEdgesLanguages: false, edgeVoiceDetails: {}, "
            "outputs: null }",
        "a box can be told to have no list");
  Check(script.find("\"name\":\"Microsoft\",\"isEdgesOwn\":true") !=
            std::string::npos,
        "Edge's own voices have a provider", script);
  Check(ShowScript(kShowOutputsFunction, kOutputs) ==
            "globalThis.edgePlusVoiceProviders?.showOutputs?.(" +
                std::string(kOutputs) + ");\n",
        "a box is told of other devices");
  Check(ShowScript(kShowAccountsFunction, AccountsLiteral(kAccounts)) ==
            "globalThis.edgePlusVoiceProviders?.showAccounts?.(" +
                std::string(kAccountsLiteral) + ");\n",
        "a box is told who is signed out now");
  Check(ShowScript(kShowEdgeVoiceDetailsFunction, kVoiceDetails) ==
            "globalThis.edgePlusVoiceProviders?.showEdgeVoiceDetails?.(" +
                std::string(kVoiceDetails) + ");\n",
        "a box is told what Microsoft says of its voices");
}

void CheckNotes() {
  const std::string literal = NotesLiteral("x-token", "42");
  Check(literal.starts_with("{ boxName: \"42\", layout: "
                            "\"x-token-box-layout\", output: "
                            "\"x-token-audio-output\", connect: "
                            "\"x-token-connect\", switchAccount: "
                            "\"x-token-switch-account\" }"),
        "each note has a name in the script", literal);
  Check(ScriptNoteOf("x-token-box-layout", "x-token") == ScriptNote::kBoxLayout,
        "a box that tells what it shows");
  Check(ScriptNoteOf("x-token-connect", "x-token") == ScriptNote::kConnect,
        "a box whose button was pressed");
  Check(ServiceNamed("Anthropic") == Service::kClaude &&
            ServiceNamed("Microsoft") == std::nullopt,
        "and whom it connects to");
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
