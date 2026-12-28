// Unit tests for provider_script.h: what the page is given. What the script does
// there is tested in crates/split-core/src/voice_providers/tests.rs.
#include <string>
#include "check.h"
#include "voices/edge/providers/provider_script.h"

namespace edgeplus::voices {

using test::Check;

namespace {

void CheckServiceNames() {
  Check(ServiceNamesLiteral({.hasGoogle = true, .hasClaude = true}) ==
            "[\"Google\", \"Claude\", ]",
        "both services are named");
  Check(ServiceNamesLiteral({.hasClaude = true}) == "[\"Claude\", ]",
        "a service that is off is not named");
  Check(ServiceNamesLiteral(
            {.hasGoogle = true, .hasClaude = true, .hasChatgpt = true}) ==
            "[\"Google\", \"Claude\", \"ChatGPT\", ]",
        "all three are named, in the order of their voices");
  Check(ServiceNamesLiteral({}) == "[]", "nobody is named with all off");
}

void CheckScriptText() {
  const std::string script = ProviderPickerScript({.hasGoogle = true});
  Check(script.starts_with("((box, offered) => {"),
        "the script is a function that is called", script);
  Check(script.ends_with(", [\"Google\", ]);\n"),
        "with the services that are on", script);
  Check(script.find("\"name\":\"Microsoft\",\"isEdgesOwn\":true") !=
            std::string::npos,
        "Edge's own voices have a provider", script);
}

}  // namespace

}  // namespace edgeplus::voices

int main() {
  return edgeplus::test::RunAll({&edgeplus::voices::CheckServiceNames,
                                 &edgeplus::voices::CheckScriptText});
}
