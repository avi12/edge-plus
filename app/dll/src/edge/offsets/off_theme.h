// off_theme.h — struct field offsets: ThemeService.
#pragma once
#include <cstdint>

namespace edgeplus::edge155::off {
// --- ThemeService ---
// The active theme's supplier, a scoped_refptr to a BrowserThemePack for an
// extension or colored theme and null for the default theme. SwapThemeSupplier
// (primary `this`) is what writes it; ThemeService::GetThemeSupplier reads the
// same field as +0x788 because it is a method of the base at +8. Moved from
// 0x768 in 159 with every field after +0x728 (OnThemeBuiltFromExtension's
// 0x8c0 became 0x8e8); its one-line getter is at rva 0x114d7610.
inline constexpr uintptr_t THEMESERVICE_supplier = 0x790;
// ThemeService::UseDefaultTheme takes its secondary base at +0x10 (it adjusts
// this - 0x10 itself); the primary `this` there faults.
inline constexpr uintptr_t THEMESERVICE_use_default_this = 0x10;
// BrowserThemePack colour-table ids: the id space GetColor is keyed on. The
// manifest-key -> id map is a {const char* key; int id} array in msedge.dll.
// Edge keeps a SEPARATE *tints* table with its own enum (frame is 0x1c there),
// so a tint id handed to GetColor always misses — do not cross the two.
// The manifest keys are named after each id (the table, read from 156.0.4314.58
// and unchanged in 157, is in docs/re/theme-colour-ids.md).
inline constexpr int THEMECOLOR_frame = 0x02;
// Every vertical tab's title, not just the active one's (seen live).
inline constexpr int THEMECOLOR_tab_text = 0x12;
inline constexpr int THEMECOLOR_tab_background_text = 0x13;
inline constexpr int THEMECOLOR_tab_background_text_inactive = 0x15;
inline constexpr int THEMECOLOR_toolbar = 0x17;
// Edge's vertical-tab strip colour ids. They have manifest keys (vertical_frame,
// vertical_active_tab, ...), but a theme cannot set them: for a theme extension
// ThemeService::SetBrowserPackForUnifiedThemeExtension marks the pack
// (EdgeSetAdjustThemePackForVT) and CreateToolbarImageAndColors then has
// BrowserThemePack::EdgeSetVTabAndRelatedColor overwrite the
// whole run 0x23-0x2c from the toolbar colour: the rail and the idle fill are
// the toolbar itself, the selected fill a white wash over it, the texts black or
// white by its darkness. A theme's own vertical_* keys are ignored (seen live).
// GetColor reads them back when the colour mixer builds the vertical-tab views'
// ColorProvider. The ids pair as a normal / an incognito profile, so an
// unfocused window is not dimmed by Edge at all. The DLL overrides only the
// selected tab, so it can carry the skin's plate (colour_detours.h h_getcolor).
inline constexpr int VTABCOLOR_background = 0x23;  // the rail
inline constexpr int VTABCOLOR_background_incognito = 0x24;
inline constexpr int VTABCOLOR_selected_background = 0x25;  // selected tab
inline constexpr int VTABCOLOR_selected_background_incognito = 0x26;
inline constexpr int VTABCOLOR_idle_background = 0x27;      // (+1 incognito)
inline constexpr int VTABCOLOR_tab_text = 0x29;             // (+1 incognito)
inline constexpr int VTABCOLOR_tab_background_text = 0x2b;  // (+1 incognito)
// Native ui::ColorIds (ColorProvider's id space, distinct from the pack ids
// above). A tab's title and close colour: TabStyle::GetTabForegroundColor picks
// one of four from a [state][window focus] table at rva 0x12ae2a70; a vertical
// tab always uses the active-state pair, so every title shares it.
// The active horizontal tab's fill, for a focused and an unfocused window:
// EdgeTabStyle::GetTabBackgroundColor (rva 0x2921c40) reads 0xaca + 2 * !focused
// for the active tab (an inactive tab reads 0xacd / 0xace). A vertical tab
// reads the theme pack's VTABCOLOR ids instead.
inline constexpr int UICOLOR_active_tab_background_focused = 0xadb;
inline constexpr int UICOLOR_active_tab_background_unfocused = 0xadd;
inline constexpr int UICOLOR_tab_foreground_first = 0xaec;
inline constexpr int UICOLOR_tab_foreground_last = 0xaef;
// The audio/alert icon of the ACTIVE tab: tabs::GetAlertIndicatorColor (rva
// 0x2aaf228) indexes [alert kind][active][window focus] tables (rva 0x12c0bea0,
// 0x12c0bee0); these are their active-tab entries. Seen live (155): a playing
// tab's speaker was the last one.
inline constexpr int UICOLOR_active_tab_alert[] = {0xad0, 0xad1, 0xad4, 0xad5,
                                                   0xc26, 0xc28, 0xc24};
// WebContentsImpl::GetController is a bare `lea rax, [this + 0x280]`.
inline constexpr uintptr_t WEBCONTENTS_controller = 0x280;
// content::ReloadType::NORMAL.
inline constexpr int32_t RELOADTYPE_normal = 1;
// content::ReloadType::BYPASSING_CACHE.
inline constexpr int32_t RELOADTYPE_bypassing_cache = 2;
// WindowOpenDisposition::CURRENT_TAB: the reload that stays in its own tab.
inline constexpr int32_t DISPOSITION_current_tab = 1;
// WebContentsImpl: the ColorProviderSourceObserver subobject.
inline constexpr uintptr_t WEBCONTENTS_color_observer = 0x80;
// WebContents: the virtual at +0x68 is GetVisibleURL, the URL the address bar
// shows, which is the pending one while a navigation has not committed yet (the
// last committed URL is still empty or the previous page's then). Edge's own
// EdgeComputePreferredColorScheme asks it.
inline constexpr uintptr_t WEBCONTENTS_get_visible_url_slot = 0x68;
// The pair EdgeComputePreferredColorScheme fills.
inline constexpr uintptr_t PREFERREDSCHEME_color_scheme = 0x0;
inline constexpr uintptr_t PREFERREDSCHEME_scrollbar_scheme = 0x4;
// ui::ColorProviderKey: its first field is the ColorMode (read first by
// ColorProviderSource::GetColorMode), 0 = light, 1 = dark.
inline constexpr uintptr_t COLORPROVIDERKEY_color_mode = 0x0;
inline constexpr int32_t COLORMODE_light = 0;
inline constexpr int32_t COLORMODE_dark = 1;

}  // namespace edgeplus::edge155::off
