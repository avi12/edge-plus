// page_skin.h — what the Cyberpunk skin's style sheets for Edge's own pages share:
// the palette's roles as custom properties, the page's own `--smtc-*` properties
// pointed at them, and the scripts that put a sheet in a page and take it away.
// Each page's shapes are in its own header (remix_skin.h, read_aloud_skin.h).
// Pure: strings only.
#pragma once
#include <array>
#include <cstddef>
#include <cstdint>
#include <span>
#include <string>
#include <string_view>
#include "find/text/web_text.h"
#include "theme/skin/cyberpunk_palette.h"
#include "theme/theme_tone.h"

namespace edgeplus::page_skin {

using cyberpunk_palette::Role;
using theme_tone::Argb;
using theme_tone::Tone;

// The page script's marker on every <style> it adds, one per shadow root.
inline constexpr char kStyleClass[] = "edgeplus-page-skin";
// The page script's state between runs (its observers and the current text).
inline constexpr char kStateKey[] = "__edgeplusPageSkin";

inline constexpr int kAlphaDigits = 3;

[[nodiscard]] inline std::string Decimal(double value) {
  std::string text = std::to_string(value);
  // "0.219608" -> "0.219": enough for a wash.
  const size_t point = text.find('.');
  const bool hasPoint = point != std::string::npos;
  if (hasPoint) {
    text.resize(point + 1 + kAlphaDigits);
  }
  return text;
}

// "#rrggbb" for an opaque colour, "rgb(r g b / a)" for one with alpha.
[[nodiscard]] inline std::string CssColour(Argb colour) {
  const uint32_t alpha =
      (colour >> theme_tone::kAlphaShift) & theme_tone::kChannelMask;
  const uint32_t red =
      (colour >> theme_tone::kRedShift) & theme_tone::kChannelMask;
  const uint32_t green =
      (colour >> theme_tone::kGreenShift) & theme_tone::kChannelMask;
  const uint32_t blue = colour & theme_tone::kChannelMask;
  const bool isOpaque = alpha == theme_tone::kChannelMax;
  if (isOpaque) {
    constexpr char kDigits[] = "0123456789abcdef";
    std::string hex = "#";
    for (const uint32_t channel : {red, green, blue}) {
      hex += kDigits[channel >> 4];
      hex += kDigits[channel & 0xf];
    }
    return hex;
  }
  return "rgb(" + std::to_string(red) + " " + std::to_string(green) + " " +
         std::to_string(blue) + " / " +
         Decimal(static_cast<double>(alpha) / theme_tone::kChannelUnit) + ")";
}

// One palette role, as the custom property the structure below reads.
struct RoleVariable {
  std::string_view name;
  Role role;
};

inline constexpr std::array<RoleVariable, 12> kRoleVariables = {{
    {"--ep-panel", Role::kPanel},
    {"--ep-fg", Role::kForeground},
    {"--ep-fg-muted", Role::kForegroundMuted},
    {"--ep-on", Role::kOn},
    {"--ep-off", Role::kOff},
    {"--ep-frame", Role::kFrame},
    {"--ep-accent", Role::kAccent},
    {"--ep-label", Role::kLabel},
    {"--ep-hover", Role::kHover},
    {"--ep-alert", Role::kAlert},
    {"--ep-on-fill", Role::kOnFill},
    {"--ep-ink", Role::kInk},
}};

// A property the page reads, and the role's property it is pointed at.
struct PageToken {
  std::string_view name;
  std::string_view roleVariable;
};

[[nodiscard]] inline std::string DeclarationsOf(std::string_view selector,
                                                const std::string& body) {
  return std::string(selector) + " {" + body + "}\n";
}

// The roles' colours in `tone`, as declarations.
[[nodiscard]] inline std::string RoleDeclarations(Tone tone) {
  std::string declarations;
  for (const RoleVariable& variable : kRoleVariables) {
    declarations +=
        std::string(variable.name) + ": " +
        CssColour(cyberpunk_palette::ColourOf(variable.role, tone)) + ";";
  }
  return declarations;
}

[[nodiscard]] inline std::string TokenDeclarations(
    std::span<const PageToken> tokens) {
  std::string declarations;
  for (const PageToken& token : tokens) {
    declarations += std::string(token.name) + ": var(" +
                    std::string(token.roleVariable) + ");";
  }
  return declarations;
}

// Doubled to out-rank the page's colors.css.
inline constexpr std::string_view kRootSelector = ":root:root";

// Adds (or refreshes) one <style> in the document and in every open shadow
// root under it, and leaves a MutationObserver on each of them so a root built
// later (the editor's components render after the script first runs) is styled
// in the same microtask, before the browser paints it; C++ only has to deliver
// this once per page. Runs in our isolated world, which the page's CSP does not
// govern; the DOM is shared. Idempotent: running it again only swaps the text.
[[nodiscard]] inline std::string PaintScript(const std::string& css) {
  std::string script = "(function () {\n  var css = ";
  script += web_text::JsStringLiteral(css);
  script += ";\n  var cls = " + web_text::JsStringLiteral(kStyleClass) + ";";
  script += "\n  var key = " + web_text::JsStringLiteral(kStateKey) + ";";
  script += R"JS(
    var state = window[key] || (window[key] = {css: css, watched: new WeakSet(), observers: []});
    state.css = css;
    function paint(root, parent) {
      var style = null;
      for (var i = 0; i < parent.children.length; i++) {
        if (parent.children[i].className === cls) { style = parent.children[i]; }
      }
      if (!style) {
        style = document.createElement("style");
        style.className = cls;
        parent.prepend(style);
      }
      if (style.textContent !== state.css) { style.textContent = state.css; }
      watch(root);
      root.querySelectorAll("*").forEach(function (element) {
        if (element.shadowRoot) { paint(element.shadowRoot, element.shadowRoot); }
      });
    }
    function watch(root) {
      if (state.watched.has(root)) { return; }
      state.watched.add(root);
      var observer = new MutationObserver(function () {
        paint(document, document.head || document.documentElement);
      });
      observer.observe(root, {childList: true, subtree: true});
      state.observers.push(observer);
    }
    paint(document, document.head || document.documentElement);
  })();)JS";
  return script;
}

[[nodiscard]] inline std::string RemoveScript() {
  std::string script = "(function () {\n  var cls = ";
  script += web_text::JsStringLiteral(kStyleClass);
  script += ";\n  var key = " + web_text::JsStringLiteral(kStateKey);
  script += R"JS(;
    function strip(root) {
      root.querySelectorAll("style." + cls).forEach(function (style) { style.remove(); });
      root.querySelectorAll("*").forEach(function (element) {
        if (element.shadowRoot) { strip(element.shadowRoot); }
      });
    }
    strip(document);
    var state = window[key];
    if (state) {
      state.observers.forEach(function (observer) { observer.disconnect(); });
      delete window[key];
    }
  })();)JS";
  return script;
}

}  // namespace edgeplus::page_skin
