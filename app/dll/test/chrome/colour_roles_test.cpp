// Unit tests for colour_roles.h: the table that says which Edge colours the
// Cyberpunk skin takes over.
#include <exception>
#include <set>
#include <string>
#include "check.h"
#include "chrome/colours/colour_roles.h"

namespace edgeplus::colour_roles {

using edgeplus::cyberpunk_palette::Role;
using test::Check;

namespace {

void RunTableChecks() {
  std::set<std::string> seen;
  for (const Entry& entry : kEntries) {
    const std::string name(entry.name);
    Check(name.starts_with("kColor"),
          "every name is one of Edge's `kColor` enumerators");
    Check(seen.insert(name).second, "no colour is given two roles");
    Check(entry.role != Role::kNone, "every colour has a role");
    Check(name.find("kColorWeb") == std::string::npos,
          "a web page's own controls are left alone");
  }
  Check(seen.size() > 100,
        "the skin takes over the browser, not a corner of it");
}

// What the tab skin owns (colour_detours.h) must not also be a role here.
void RunTabsStayWithTheTabSkin() {
  for (const Entry& entry : kEntries) {
    const std::string name(entry.name);
    const bool isTabColour =
        name.starts_with("kColorTab") && !name.starts_with("kColorTable");
    Check(!isTabColour, "the tab strip's colours are the tab skin's");
  }
}

}  // namespace

}  // namespace edgeplus::colour_roles

int main() {
  return edgeplus::test::RunAll(
      {&edgeplus::colour_roles::RunTableChecks,
       &edgeplus::colour_roles::RunTabsStayWithTheTabSkin});
}
