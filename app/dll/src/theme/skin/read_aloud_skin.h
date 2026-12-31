// read_aloud_skin.h — the Cyberpunk skin for Read Aloud's two pages, the bar
// under the toolbar and its "Voice options" box (docs/re/cyberpunk-skin.md). They
// are WebUI drawn from `--smtc-*` properties: the sheet points those at the
// palette and draws the kit's shapes over the rounded ones. It holds both tones
// and leaves the choice to the page, whose colour scheme is its window's. Pure:
// strings only.
#pragma once
#include <array>
#include <string>
#include "theme/skin/page_skin.h"
#include "theme/theme_tone.h"

namespace edgeplus::read_aloud_skin {

using page_skin::PageToken;
using theme_tone::Tone;

inline constexpr std::array<PageToken, 17> kPageTokens = {{
    {"--smtc-background-window-primary-solid", "--ep-panel"},
    {"--smtc-material-acrylic-default-solid", "--ep-panel"},
    {"--smtc-background-flyout-solid", "--ep-panel"},
    {"--edge-smtc-ctrl-tab-background-horizontal-active", "--ep-panel"},
    {"--smtc-background-ctrl-neutral-rest", "--ep-panel"},
    {"--smtc-background-ctrl-subtle-hover", "--ep-hover"},
    {"--smtc-background-ctrl-subtle-pressed", "--ep-hover"},
    {"--smtc-foreground-ctrl-neutral-primary-rest", "--ep-fg"},
    {"--smtc-foreground-ctrl-neutral-secondary-rest", "--ep-fg"},
    {"--smtc-foreground-ctrl-brand-rest", "--ep-on"},
    {"--smtc-ctrl-link-foreground-brand-rest", "--ep-on"},
    {"--smtc-stroke-ctrl-on-outline-rest", "--ep-off"},
    {"--smtc-ctrl-slider-bar-foreground-filled-rest", "--ep-on"},
    {"--smtc-ctrl-slider-bar-foreground-filled-hover", "--ep-on"},
    {"--smtc-ctrl-slider-bar-foreground-filled-pressed", "--ep-on"},
    {"--smtc-ctrl-slider-bar-foreground-empty-rest", "--ep-off"},
    {"--smtc-ctrl-focus-outer-stroke", "--ep-on"},
}};

// `!important` because the pages' sheets are adopted, which puts them after this
// one. Windows' contrast themes keep the pages' own shapes and colours.
inline constexpr char kStructureCss[] = R"CSS(
@media (forced-colors: none) {
  toolbar-view > [slot="toolbar-items"] {
    border-color: transparent !important;
    background:
      linear-gradient(var(--ep-accent), var(--ep-accent)) 16px 100% / 44px 2px no-repeat,
      linear-gradient(var(--ep-off), var(--ep-off)) 0 100% / 100% 2px no-repeat,
      var(--ep-panel) !important;
  }
  .toolbar-button {
    border: 2px solid transparent !important;
    border-radius: 0 !important;
    padding: 4px !important;
    background: transparent !important;
    color: var(--ep-on) !important;
  }
  .toolbar-button > span {
    color: inherit !important;
  }
  .toolbar-button:is(:hover, :focus-visible) {
    border-color: var(--ep-on) !important;
    background: var(--ep-hover) !important;
  }
  .toolbar-button:focus-visible {
    outline: none !important;
    box-shadow: none !important;
  }
  .rol-title, .speed-title, .voice-title {
    font-family: "Chakra Petch", "Segoe UI", sans-serif !important;
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }
  .rol-title {
    color: var(--ep-fg) !important;
  }
  .speed-title, .voice-title {
    color: var(--ep-label) !important;
  }
  .label-marker {
    color: var(--ep-fg-muted) !important;
  }
  .label-marker, fluent-menu-button::part(content), fluent-link, select, option,
  .edge-plus-language input, .edge-plus-languages, .edge-plus-account, .edge-plus-account button,
  .edge-plus-connect button {
    font-family: "Share Tech Mono", Consolas, monospace !important;
  }
  .voice-option-container {
    background: var(--ep-panel) !important;
  }
  select, .edge-plus-language {
    border: 2px solid var(--ep-off) !important;
    border-radius: 0 !important;
    background-color: var(--ep-panel) !important;
    color: var(--ep-fg) !important;
  }
  select:is(:hover, :focus-visible, :open), .edge-plus-language:is(:hover, :focus-within) {
    border-color: var(--ep-on) !important;
    outline: none !important;
    box-shadow: none !important;
  }
  .edge-plus-list::picker(select), .edge-plus-languages {
    border: 2px solid var(--ep-on) !important;
    border-radius: 0 !important;
  }
  .edge-plus-account .edge-plus-picture {
    border-radius: 0 !important;
  }
  fluent-link {
    text-decoration: underline !important;
  }
  .edge-plus-account button, .edge-plus-connect button {
    color: var(--ep-on) !important;
  }
  .thumb {
    border: 2px solid var(--ep-panel) !important;
    border-radius: 0 !important;
    background: var(--ep-on) !important;
    box-shadow: none !important;
  }
}
)CSS";

[[nodiscard]] inline std::string Style() {
  const std::string dark = page_skin::DeclarationsOf(
      page_skin::kRootSelector, page_skin::RoleDeclarations(Tone::kDark) +
                                    page_skin::TokenDeclarations(kPageTokens));
  const std::string light = page_skin::DeclarationsOf(
      page_skin::kRootSelector, page_skin::RoleDeclarations(Tone::kLight));
  return dark + "@media (prefers-color-scheme: light) {" + light + "}" +
         kStructureCss;
}

}  // namespace edgeplus::read_aloud_skin
