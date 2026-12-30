// Unit tests for read_aloud_skin.h.
#include <string>
#include "check.h"
#include "theme/skin/page_skin.h"
#include "theme/skin/read_aloud_skin.h"

namespace edgeplus::read_aloud_skin {

using test::Check;

namespace {

void RunChecks() {
  const std::string style = Style();
  const size_t light = style.find("@media (prefers-color-scheme: light)");
  const size_t darkPanel = style.find("--ep-panel: #05080c;");
  const size_t lightPanel = style.find("--ep-panel: #edf5fc;");
  Check(darkPanel < light && light < lightPanel,
        "a light page's colours come after the dark ones, and only for it");
  for (const PageToken& token : kPageTokens) {
    bool isDeclared = false;
    for (const page_skin::RoleVariable& variable : page_skin::kRoleVariables) {
      isDeclared = isDeclared || variable.name == token.roleVariable;
    }
    Check(isDeclared, "a page token points only at a declared role variable");
  }
  Check(std::string(kStructureCss).find('#') == std::string::npos,
        "the structure names no hex colour");
}

}  // namespace

}  // namespace edgeplus::read_aloud_skin

int main() {
  return edgeplus::test::RunAll({&edgeplus::read_aloud_skin::RunChecks});
}
