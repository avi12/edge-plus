// Unit tests for page_skin.h.
#include <string>
#include "check.h"
#include "theme/skin/page_skin.h"

namespace edgeplus::page_skin {

using test::Check;

namespace {

bool Has(const std::string& text, const std::string& part) {
  return text.find(part) != std::string::npos;
}

void ColoursAreCss() {
  Check(
      CssColour(0xff05080c) == "#05080c" && CssColour(0xfff72944) == "#f72944",
      "an opaque colour is its hex");
  Check(CssColour(0x38007979) == "rgb(0 121 121 / 0.219)",
        "a colour with alpha is rgb() with a slash alpha");
  const std::string dark = RoleDeclarations(Tone::kDark);
  for (const RoleVariable& variable : kRoleVariables) {
    Check(Has(dark, std::string(variable.name) + ": "),
          "every role variable is emitted");
  }
}

void ScriptsReachShadowRoots() {
  const std::string paint = PaintScript("a { color: red }");
  Check(Has(paint, kStyleClass) && Has(paint, "shadowRoot") &&
            Has(paint, "color: red"),
        "the paint script carries the style into every shadow root");
  const std::string remove = RemoveScript();
  Check(Has(remove, kStyleClass) && Has(remove, ".remove()"),
        "the remove script takes the styles away");
}

}  // namespace

}  // namespace edgeplus::page_skin

int main() {
  return edgeplus::test::RunAll(
      {&edgeplus::page_skin::ColoursAreCss,
       &edgeplus::page_skin::ScriptsReachShadowRoots});
}
