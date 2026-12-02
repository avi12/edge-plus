// theme_follow.h — make edge://settings, edge://extensions (and, with their own
// switch, Create a remix's pages, remix_mode.h) show the same
// light or dark as the browser frame (docs/re/webui-color-scheme.md).
//
// Edge draws a page light or dark from its prefers-color-scheme and, for a
// WebUI page, its color provider's mode, neither of which reads the theme: a
// dark theme on a light Windows leaves the frame dark and settings white. Under
// a theme extension, those two pages get the tone of the theme's own colors
// (theme_tone.h) in both.
#pragma once
#include "MinHook.h"
#include "core/config.h"
#include "edge/api/binding.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/ui/theming.h"
#include "edge/api/page/web_contents.h"
#include "core/channel.h"
#include "theme/follow/blink_scheme.h"
#include "theme/follow/followed_pages.h"
#include "core/log.h"
#include "theme/remix/remix_darkmode.h"
#include "theme/remix/remix_mode.h"
#include "theme/theme_tone.h"

namespace edgeplus::theme_follow {

inline constinit bool g_isActive = false;

// A page keeps the colors it loaded with, so the first computation that sees a
// new tone asks for a redraw (control.h), at most once per cooldown so a page
// that cannot take the tone is not reloaded forever.
inline constexpr ULONGLONG kRedrawCooldownMs = 3000;
inline constexpr int32_t kNoModeYet = -1;
inline constinit int32_t g_lastPreferredMode = kNoModeYet;
inline constinit ULONGLONG g_lastRedrawAskedAt = 0;

// Set only for the one synchronous GetColorProvider call that is building a
// followed page's colors.
inline constexpr int32_t kNoForcedMode = -1;
inline constinit int32_t g_forcedColorMode = kNoForcedMode;

// The switches that decide which pages follow (followed_pages.h).
inline followed_pages::Switches CurrentSwitches() {
  return {g_isActive, remix_mode::g_isActive};
}

inline theme_tone::Tone ToneForPage(void* webContents) {
  const followed_pages::Switches switches = CurrentSwitches();
  const bool isNotFollowed =
      !followed_pages::IsAnyOn(switches) || (webContents == nullptr);
  if (isNotFollowed) {
    return theme_tone::Tone::kUnknown;
  }
  const bool isFollowedPage =
      followed_pages::Follows(edge::VisibleUrl(webContents), switches);
  if (!isFollowedPage) {
    return theme_tone::Tone::kUnknown;
  }
  void* profile = edge::BrowserContextOf(webContents);
  void* themeService =
      profile ? edge::ThemeServiceForProfile(profile) : nullptr;
  if (!themeService) {
    return theme_tone::Tone::kUnknown;
  }
  return edge::ThemeTone(themeService);
}

// EdgeComputePreferredColorScheme: the page's prefers-color-scheme and root
// scrollbar scheme. 158 added a fourth argument, passed through untouched.
using Preferred_t = void*(__fastcall*)(void*, const void*, void*, void*);
inline constinit Preferred_t o_preferred = nullptr;

inline void* __fastcall h_preferred(void* out, const void* siteInfo,
                                    void* webContents, void* extraArgument) {
  void* result = o_preferred(out, siteInfo, webContents, extraArgument);
  remix_darkmode::ObservePage(webContents, out, CurrentSwitches());
  const theme_tone::Tone tone = ToneForPage(webContents);
  const bool isToneUnknown = tone == theme_tone::Tone::kUnknown;
  if (isToneUnknown) {
    return result;
  }
  const bool isDark = tone == theme_tone::Tone::kDark;
  const int32_t mode =
      isDark ? edge155::off::COLORMODE_dark : edge155::off::COLORMODE_light;
  const bool isToneChanged =
      g_lastPreferredMode != kNoModeYet && g_lastPreferredMode != mode;
  g_lastPreferredMode = mode;
  const bool isCooledDown =
      GetTickCount64() - g_lastRedrawAskedAt > kRedrawCooldownMs;
  const bool shouldApply = isToneChanged && isCooledDown;
  if (shouldApply) {
    g_lastRedrawAskedAt = GetTickCount64();
    channel::Post(channel::CodeOf(channel::Command::kRedrawFollowedPages));
  }
  edge::Field<int32_t>(out, edge155::off::PREFERREDSCHEME_color_scheme) =
      blink_scheme::PageSchemeOf(isDark);
  edge::Field<int32_t>(out, edge155::off::PREFERREDSCHEME_scrollbar_scheme) =
      blink_scheme::ScrollbarSchemeOf(isDark);
  return result;
}

// ThemeService::GetColorProviderKey.
using ProviderKey_t = void*(__fastcall*)(void*, void*, const void*, void*);
inline constinit ProviderKey_t o_provider_key = nullptr;

inline void* __fastcall h_provider_key(void* themeService, void* key,
                                       const void* nativeKey, void* profile) {
  void* result = o_provider_key(themeService, key, nativeKey, profile);
  const bool isForced = g_forcedColorMode != kNoForcedMode;
  if (isForced) {
    edge::Field<int32_t>(result, edge155::off::COLORPROVIDERKEY_color_mode) =
        g_forcedColorMode;
  }
  return result;
}

// WebContentsImpl::GetColorProvider: the provider the page's colors.css is
// built from.
using WebContentsProvider_t = const void*(__fastcall*)(void*);
inline constinit WebContentsProvider_t o_contents_provider = nullptr;

inline const void* __fastcall h_contents_provider(void* webContents) {
  const theme_tone::Tone tone = ToneForPage(webContents);
  const bool isToneUnknown = tone == theme_tone::Tone::kUnknown;
  if (isToneUnknown) {
    return o_contents_provider(webContents);
  }
  const bool isDark = tone == theme_tone::Tone::kDark;
  g_forcedColorMode =
      isDark ? edge155::off::COLORMODE_dark : edge155::off::COLORMODE_light;
  const void* provider = o_contents_provider(webContents);
  g_forcedColorMode = kNoForcedMode;
  return provider;
}

// prefers-color-scheme follows a provider-changed notice, but a WebUI page
// draws its colors from the style sheet it was loaded with, so it is reloaded.
// Returns how many pages that was.
inline int RefreshPages(void* tsm) {
  int refreshed = 0;
  const followed_pages::Switches switches = CurrentSwitches();
  const int tabCount = edge::TabCount(tsm);
  for (int i = 0; i < tabCount; i++) {
    void* webContents = edge::TabWebContentsAt(tsm, i);
    const bool isFollowedPage =
        (webContents != nullptr) &&
        followed_pages::Follows(edge::VisibleUrl(webContents), switches);
    if (isFollowedPage) {
      edge::NotifyColorProviderChanged(webContents);
      edge::ReloadPage(webContents);
      refreshed++;
    }
  }
  return refreshed;
}

// --- install / apply -----------------------------------------------------

inline bool EnableSite(uintptr_t site) {
  const MH_STATUS status = edge::EnableHookAt(site);
  return status == MH_OK || status == MH_ERROR_ENABLED;
}

inline bool EnableAll() {
  return EnableSite(edge155::rva::EdgeComputePreferredColorScheme) &&
         EnableSite(edge155::rva::WebContentsImpl_GetColorProvider) &&
         EnableSite(edge155::rva::ThemeService_GetColorProviderKey);
}

inline bool Install() {
  const bool isHooked =
      MH_CreateHook(edge::At(edge155::rva::EdgeComputePreferredColorScheme),
                    reinterpret_cast<void*>(h_preferred),
                    reinterpret_cast<void**>(&o_preferred)) == MH_OK &&
      MH_CreateHook(edge::At(edge155::rva::WebContentsImpl_GetColorProvider),
                    reinterpret_cast<void*>(h_contents_provider),
                    reinterpret_cast<void**>(&o_contents_provider)) == MH_OK &&
      MH_CreateHook(edge::At(edge155::rva::ThemeService_GetColorProviderKey),
                    reinterpret_cast<void*>(h_provider_key),
                    reinterpret_cast<void**>(&o_provider_key)) == MH_OK;
  if (!isHooked) {
    Log("[err] theme-follow hooks failed");
    return false;
  }
  const bool isEnabled = EnableAll();
  Log("[ok] theme-follow hooks installed (%d)", static_cast<int>(isEnabled));
  return isEnabled;
}

// True when the switch changed, so the caller asks every open profile to
// compute its pages again.
inline bool ApplyConfig(const config::Wire& wire) {
  const bool isPreviouslyActive = g_isActive;
  g_isActive = wire.webUiFollowsThemeActive != 0;
  const bool isChanged = isPreviouslyActive != g_isActive;
  if (isChanged) {
    g_lastPreferredMode = kNoModeYet;
    Log("[theme-follow] %s", g_isActive ? "on" : "off");
  }
  return isChanged;
}

}  // namespace edgeplus::theme_follow
