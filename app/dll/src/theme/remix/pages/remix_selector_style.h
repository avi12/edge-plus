// remix_selector_style.h — the Light | Dark selector's class names, labels,
// timings and CSS, and the declarations its script opens with. Pure.
#pragma once
#include <string>
#include "find/text/web_text.h"
#include "theme/remix/pages/remix_selector_leave.h"
#include "theme/remix/pages/remix_selector_reset.h"
#include "theme/remix/pages/remix_wheel_bridge.h"
#include "theme/remix/colors/remix_colors.h"

namespace edgeplus::remix_selector {

inline constexpr char kSelectorClass[] = "edgeplus-mode-pick";
inline constexpr char kSelectorStyleClass[] = "edgeplus-mode-style";
inline constexpr char kSelectorRowClass[] = "edgeplus-mode-row";
inline constexpr char kSelectorEdgeClass[] = "edgeplus-mode-edge";
inline constexpr char kSelectorPreviewClass[] = "edgeplus-mode-preview";
inline constexpr char kSelectorStatusClass[] = "edgeplus-mode-status";
inline constexpr char kSelectorStateKey[] = "__edgeplusRemixPick";
inline constexpr char kLightLabel[] = "Light";
inline constexpr char kDarkLabel[] = "Dark";
inline constexpr char kSelectorLabel[] = "Colour for";
// Each segment's sublabel, under its mode's name: on Edge's own mode, the one
// the page wears once the editor closes, and on the selected mode while it is
// not Edge's, the one the page shows until then.
inline constexpr char kEdgeMarkerLabel[] = "Edge";
inline constexpr char kPreviewMarkerLabel[] = "Preview";
// The same in full while the selector previews the mode Edge is not in, as the
// group's title and in a visually hidden live region (taking no room in the
// column); {preview} and {edge} are the two modes' labels.
inline constexpr char kPreviewStatus[] =
    "Previewing {preview} \xC2\xB7 the page follows Edge ({edge}) when you "
    "close";
// A segment's apply waits this long after the page published the previewed
// mode, so the DLL reads the new mode from the page's address when the
// editor's apply reaches it.
inline constexpr int kPreviewDelayMs = 150;
// After the section is shown, or Edge's mode flips under an untouched
// selector, the wheel is kept on the saved colour this long (Edge sets the
// remix's stored colour on it a moment after it is shown).
inline constexpr int kWheelSyncWindowMs = 1500;

// Neutral: the page's own tokens. The skin's roles are added on top of it.
// The editor's right column is exactly as tall as the wheel (172 px) and was
// full with the 40 px Dark button the selector replaces; the zoom row below
// gives up 8 px of its own (36 to 28), so the segments (30), the reset row
// (16) and the gap between them (2) take 48 and the fonts stay whole. A
// segment holds its mode's name and, under it, one line both sublabels share,
// kept whether or not one shows, so selecting or previewing a mode moves
// nothing; the full preview sentence takes no room at all.
inline constexpr char kSelectorCss[] =
    ".lights-button { display: none !important; }"
    ".edgeplus-mode-pick { box-sizing: border-box; display: flex;"
    " flex-direction: column; gap: 2px; }"
    ".edgeplus-mode-row { display: flex; gap: 4px; height: 30px; }"
    ".edgeplus-mode-pick button[data-mode] { display: grid;"
    " align-content: center; justify-items: center; }"
    ".edgeplus-mode-edge, .edgeplus-mode-preview { grid-row: 2;"
    " grid-column: 1; visibility: hidden;"
    " font-family: ui-monospace, Consolas, monospace; font-size: 10px;"
    " font-weight: 400; opacity: 0.75; }"
    ".edgeplus-mode-pick button[data-edge=\"true\"] .edgeplus-mode-edge,"
    " .edgeplus-mode-pick button[aria-checked=\"true\"][data-edge=\"false\"]"
    " .edgeplus-mode-preview { visibility: visible; }"
    ".edgeplus-mode-status { position: absolute; width: 1px; height: 1px;"
    " margin: -1px; padding: 0; border: 0; overflow: hidden;"
    " clip-path: inset(50%); white-space: nowrap; }"
    ".edgeplus-mode-pick button { flex: 1 1 0; min-width: 0; padding: 0;"
    " font: inherit; font-size: 12px; line-height: 1.1; color: inherit;"
    " cursor: pointer; background: transparent;"
    " border: 1px solid var(--smtc-stroke-ctrl-on-neutral-rest, currentColor); "
    "}"
    ".edgeplus-mode-pick button[aria-checked=\"true\"] {"
    " background: var(--smtc-background-ctrl-subtle-hover, transparent);"
    " border-color: currentColor; font-weight: 600; }"
    ".edgeplus-mode-reset { display: flex; gap: 4px; height: 16px; }"
    ".edgeplus-mode-pick .edgeplus-mode-reset button { font-size: 10px; }"
    ".edgeplus-mode-pick button:disabled { cursor: default; opacity: 0.4; }";
inline constexpr char kSkinnedSelectorCss[] =
    ".edgeplus-mode-pick button { border: 2px solid var(--ep-off);"
    " color: var(--ep-fg); border-radius: 0;"
    " font-family: \"Share Tech Mono\", Consolas, monospace;"
    " letter-spacing: 0.06em; text-transform: uppercase;"
    " clip-path: polygon(7px 0, 100% 0, 100% calc(100% - 7px),"
    " calc(100% - 7px) 100%, 0 100%, 0 7px); }"
    ".edgeplus-mode-pick button:not(:disabled):hover {"
    " border-color: var(--ep-on); }"
    ".edgeplus-mode-pick button:focus-visible { outline: 2px solid "
    "var(--ep-on);"
    " outline-offset: -5px; }"
    ".edgeplus-mode-pick button[aria-checked=\"true\"] {"
    " border-color: var(--ep-accent);"
    " background: color-mix(in srgb, var(--ep-accent) 22%, transparent); }"
    ".edgeplus-mode-edge, .edgeplus-mode-preview {"
    " font-family: \"Share Tech Mono\", Consolas, monospace;"
    " letter-spacing: 0.06em; color: var(--ep-fg); }";

[[nodiscard]] inline std::string SelectorStyleFor(bool isSkinned) {
  return std::string(kSelectorCss) + (isSkinned ? kSkinnedSelectorCss : "");
}

// The names and timings the selector script shares with the DLL and the
// page's world, as the script's opening `var`s (each statement begins with
// its `;`).
[[nodiscard]] inline std::string SelectorNames() {
  std::string script;
  script += "; var fragmentKey = " +
            web_text::JsStringLiteral(remix_colors::kFragmentKey);
  script += "; var previewKey = " +
            web_text::JsStringLiteral(remix_colors::kPreviewKey);
  script += "; var modes = {light: " +
            web_text::JsStringLiteral(remix_colors::kLightName) +
            ", dark: " + web_text::JsStringLiteral(remix_colors::kDarkName) +
            "};";
  script += " var edgeLabel = " + web_text::JsStringLiteral(kEdgeMarkerLabel);
  script +=
      "; var previewLabel = " + web_text::JsStringLiteral(kPreviewMarkerLabel);
  script += "; var previewText = " + web_text::JsStringLiteral(kPreviewStatus);
  script += "; var rowClass = " + web_text::JsStringLiteral(kSelectorRowClass);
  script +=
      "; var edgeClass = " + web_text::JsStringLiteral(kSelectorEdgeClass);
  script += "; var previewClass = " +
            web_text::JsStringLiteral(kSelectorPreviewClass);
  script +=
      "; var statusClass = " + web_text::JsStringLiteral(kSelectorStatusClass);
  script += remix_selector_reset::ResetNames();
  script += "; var previewDelay = " + std::to_string(kPreviewDelayMs);
  script += remix_selector_leave::LeaveNames();
  script += "; " + remix_wheel_bridge::SharedNames();
  script += "; var wheelSyncWindow = " + std::to_string(kWheelSyncWindowMs);
  return script;
}

}  // namespace edgeplus::remix_selector
