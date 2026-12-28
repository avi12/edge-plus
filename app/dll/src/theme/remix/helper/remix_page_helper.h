// remix_page_helper.h — the helper every Appearance apply goes through on the
// page, in the world remixes run in, as the script text that installs it, and
// the colour pair it carries (docs/re/remix-theme.md). Pure: strings only.
//
#pragma once
#include <string>
#include <string_view>
#include "theme/remix/colors/remix_colors.h"
#include "theme/remix/helper/remix_helper_script.h"

namespace edgeplus::remix_page_helper {

// How the helper is reached: an Appearance call `NAME(hue, saturation,
// darkmode, font, zoom)` becomes `kRequestCall"NAME", isTargetDark, hue,
// saturation, font, zoom)`, the darkmode left to the helper.
inline constexpr std::string_view kRequestCall =
    "globalThis.__edgePlusRemix.request(";

// The pair as the helper takes it: `{light: [210, 40], dark: null}`.
[[nodiscard]] inline std::string PairLiteral(const remix_colors::Pair& pair) {
  const auto side = [](const remix_colors::Colour& colour) {
    if (!colour.isSet) {
      return std::string("null");
    }
    return "[" + std::to_string(colour.hue) + ", " +
           std::to_string(colour.intensity) + "]";
  };
  return "{light: " + side(pair.light) + ", dark: " + side(pair.dark) + "}";
}

// The helper installed with `pair`, as an expression that returns it:
// `(kHelperScript)({light: [210, 40], dark: null})`.
[[nodiscard]] inline std::string InstalledHelper(
    const remix_colors::Pair& pair) {
  std::string expression = "(";
  expression += kHelperScript;
  expression += ")(";
  expression += PairLiteral(pair);
  expression += ")";
  return expression;
}

}  // namespace edgeplus::remix_page_helper
