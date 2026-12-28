// Unit tests for remix_page_helper.h.
#include <string>
#include "check.h"
#include "theme/remix/helper/remix_page_helper.h"
#include "theme/remix/helper/remix_helper_script.h"

namespace edgeplus {

using edgeplus::remix_page_helper::kHelperScript;
using edgeplus::remix_page_helper::PairLiteral;
using test::Check;

namespace {

void RunPairLiteralChecks() {
  edgeplus::remix_colors::Pair pair;
  pair.light = {210, 40, true};
  Check(PairLiteral(pair) == "{light: [210, 40], dark: null}",
        "the pair goes to the page as numbers, an unset side as null");
  pair.dark = edgeplus::remix_colors::kNoColour;
  Check(PairLiteral(pair) == "{light: [210, 40], dark: [0, 0]}",
        "a mode with no colour goes as the centre: a push asks saturation 0");
}

void RunNoColourChecks() {
  const std::string helper(kHelperScript);
  Check(helper.find("helper.isNone = (want) => !(Number(want.saturation) > "
                    "0);") != std::string::npos,
        "the helper reads no colour as the template does: saturation not "
        "above 0");
  Check(helper.find("if (helper.none) {\n      await helper.wearOwnLook(") !=
                std::string::npos &&
            helper.find("helper.darkmode = \"false\";") != std::string::npos,
        "and wears the page's own look for it, with darkmode false and no "
        "check against the target");
}

}  // namespace

}  // namespace edgeplus

int main() {
  return edgeplus::test::RunAll(
      {&edgeplus::RunPairLiteralChecks, &edgeplus::RunNoColourChecks});
}
