// Unit tests for remix_follow_script.h.
#include <string>
#include "check.h"
#include "theme/remix/helper/remix_follow_script.h"
#include "theme/remix/helper/remix_helper_script.h"

namespace edgeplus {

using edgeplus::remix_follow_script::FollowModeScript;
using edgeplus::remix_page_helper::kHelperScript;
using test::Check;

namespace {

void RunChecks() {
  edgeplus::remix_colors::Pair pair;
  pair.dark = {228, 20, true};
  const std::string script = FollowModeScript(true, pair);
  Check(script.starts_with(
            "(() => {\n  if (!globalThis.__blueprintParams) { return; }\n  (" +
            std::string(kHelperScript) + ")({light: null, dark: [228, 20]})"),
        "only a page wearing an Appearance remix installs the helper, with "
        "the saved pair");
  Check(script.ends_with(".push(true, \"applyColorWheelThemeV2\");\n})();"),
        "and pushes the target mode to it, as one self-contained call");
  Check(
      FollowModeScript(false, pair).find(".push(false, ") != std::string::npos,
      "a light flip pushes light");
}

}  // namespace

}  // namespace edgeplus

int main() {
  return edgeplus::test::RunAll({&edgeplus::RunChecks});
}
