// theme.h — one installed theme for Windows' light mode and another for dark,
// re-applied live the moment Windows flips. The panel installs the themes and
// pushes the choice (config.h); control.h forwards WM_SETTINGCHANGE here, and
// the mode is read straight from the OS, so no Edge theme-observer ABI is
// touched.
#pragma once
#include <windows.h>
#include <cstddef>
#include <cstring>
#include <string_view>
#include "core/shared/channel.h"
#include "core/shared/config.h"
#include "edge/api/window/browser.h"
#include "edge/api/ui/theming.h"
#include "core/log.h"
#include "theme/theme_wear.h"

namespace edgeplus::theme {

// An extension id, or empty for the default theme.
struct ThemeId {
  char value[config::kIdCapacity] = {};
  size_t length = 0;

  [[nodiscard]] bool IsEmpty() const {
    return length == 0;
  }

  void Set(const char* bytes, size_t count) {
    length = count < sizeof(value) ? count : 0;
    const bool hasLength = length > 0;
    if (hasLength) {
      std::memcpy(value, bytes, length);
    }
  }
};

inline constinit ThemeId g_lightTheme;
inline constinit ThemeId g_darkTheme;
// The theme being installed without being worn (theme_hold.h); empty for none.
inline constinit ThemeId g_heldTheme;
inline constinit bool g_isActive = false;
// Edge's own theme has no theme pack, so nothing re-reads the colours the
// Cyberpunk skin chose from the last one (colour_detours.h): they are stale
// while set.
inline constinit bool g_isDefaultThemeApplied = false;
// Read by the UseDefaultTheme detour (theme_detours.h) to tell Edge+'s own
// returns to the default, and the drops Edge makes during Edge+'s switches, from
// the user's.
inline constinit bool g_isUsingDefaultOurselves = false;
inline constinit theme_wear::OwnSwitch g_ownSwitch;

inline void UseDefaultOurselves(void* themeService) {
  g_isUsingDefaultOurselves = true;
  edge::ThemeUseDefault(themeService);
  g_isUsingDefaultOurselves = false;
}

// AppsUseLightTheme absent means light.
inline bool IsOsDarkMode() {
  DWORD usesLightTheme = 1;
  DWORD size = sizeof(usesLightTheme);
  RegGetValueW(
      HKEY_CURRENT_USER,
      L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
      L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr, &usesLightTheme, &size);
  return usesLightTheme == 0;
}

// Edge's frame and toolbar only repaint on a frame change, so a theme pushed
// from the panel would lag until the next interaction: SWP_FRAMECHANGED redraws
// the frame and WM_THEMECHANGED (what the OS flip sends) makes Edge rebuild its
// colors. The apply settles asynchronously, hence a one-shot timer (control.h).
inline constexpr UINT_PTR kRepaintTimerId =
    channel::TimerIdOf(channel::WindowTimer::kThemeRepaint);
inline constexpr UINT kRepaintDelayMs = 180;

inline void ScheduleRepaint(void* hwnd) {
  SetTimer(static_cast<HWND>(hwnd), kRepaintTimerId, kRepaintDelayMs, nullptr);
}

inline void Repaint(void* hwnd) {
  HWND window = static_cast<HWND>(hwnd);
  KillTimer(window, kRepaintTimerId);
  SetWindowPos(window, nullptr, 0, 0, 0, 0,
               SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE |
                   SWP_FRAMECHANGED);
  PostMessageW(window, WM_THEMECHANGED, 0, 0);
}

// A reinstall lands asynchronously, so the apply is retried for about a
// minute: a Store theme's download alone was seen to outlast 9 seconds on 159.
inline constexpr UINT kInstallRetryDelayMs = 1500;
inline constexpr int kMaxInstallRetries = 40;
inline constinit int g_installRetries = 0;

// A thread timer, not a window one: a fresh launch was seen to lose the window
// timer, leaving the dark theme uninstalled until the next config change. The
// callback only posts to the channel, which applies on the UI thread.
inline constinit UINT_PTR g_installRetryTimer = 0;

// On the UI thread, whose timer it is; also before unload, or Edge would call
// into the freed DLL.
inline void CancelInstallRetry() {
  if (g_installRetryTimer != 0) {
    KillTimer(nullptr, g_installRetryTimer);
    g_installRetryTimer = 0;
  }
}

inline void CALLBACK InstallRetryFired(HWND, UINT, UINT_PTR, DWORD) {
  CancelInstallRetry();
  channel::Post(channel::CodeOf(channel::Command::kApplyTheme));
}

inline void ScheduleInstallRetry() {
  CancelInstallRetry();
  g_installRetryTimer =
      SetTimer(nullptr, 0, kInstallRetryDelayMs, InstallRetryFired);
}

inline void Apply(void* hwnd, bool isDark) {
  void* profile = edge::ProfileForTabStrip(edge::TsmForWindow(hwnd));
  void* themeService =
      profile ? edge::ThemeServiceForProfile(profile) : nullptr;
  if (!themeService) {
    Log("[theme] no theme service for hwnd=%p", hwnd);
    return;
  }
  const ThemeId& wanted = isDark ? g_darkTheme : g_lightTheme;
  g_isDefaultThemeApplied = wanted.IsEmpty();
  if (wanted.IsEmpty()) {
    UseDefaultOurselves(themeService);
    ScheduleRepaint(hwnd);
    Log("[theme] %s -> default theme", isDark ? "dark" : "light");
    return;
  }
  const edge::InstalledExtension installed =
      edge::ExtensionById(profile, wanted.value);
  if (!installed.extension) {
    // Missing, not merely late: a theme the user once removed stays removed
    // (Edge records it as externally uninstalled), so ask for it back.
    edge::ReinstallExternalExtension(profile, wanted.value);
    const bool canRetry = g_installRetries < kMaxInstallRetries;
    if (canRetry) {
      g_installRetries++;
      ScheduleInstallRetry();
    }
    Log("[theme] %s theme %.*s not installed yet; asked Edge to install it "
        "(try %d of %d)",
        isDark ? "dark" : "light", static_cast<int>(wanted.length),
        wanted.value, g_installRetries, kMaxInstallRetries);
    return;
  }
  g_installRetries = 0;
  // A disabled theme never paints: Edge leaves a theme added from outside off
  // until the user accepts it, and switches the previous one off on each change.
  const bool isDisabled = installed.state == edge::ExtensionState::kDisabled;
  if (isDisabled) {
    edge::EnableDisabledExtension(profile, wanted.value);
    const bool isEnabledNow =
        edge::ExtensionById(profile, wanted.value).state ==
        edge::ExtensionState::kEnabled;
    Log("[theme] after enabling, %.*s is %s", static_cast<int>(wanted.length),
        wanted.value, isEnabledNow ? "enabled" : "still off");
  }
  g_ownSwitch.Started(std::string_view(wanted.value, wanted.length),
                      GetTickCount64());
  edge::ThemeSetFromExtension(themeService, installed.extension);
  ScheduleRepaint(hwnd);
  Log("[theme] %s -> %.*s applied (was %s)", isDark ? "dark" : "light",
      static_cast<int>(wanted.length), wanted.value,
      isDisabled ? "disabled" : "enabled");
}

inline void ApplyForCurrentOsMode(void* hwnd) {
  if (g_isActive) {
    Apply(hwnd, IsOsDarkMode());
  }
}

// Turning the feature off returns to the default theme, so nothing we set is
// left behind.
inline void ApplyConfig(void* hwnd, const config::Wire& wire) {
  g_lightTheme.Set(wire.lightId, wire.lightLength);
  g_darkTheme.Set(wire.darkId, wire.darkLength);
  g_heldTheme.Set(wire.holdId, wire.holdLength);
  g_installRetries = 0;
  const bool isPreviouslyActive = g_isActive;
  g_isActive = wire.themingActive != 0;
  if (g_isActive) {
    Log("[theme] active (light=%s dark=%s)",
        g_lightTheme.IsEmpty() ? "default" : "set",
        g_darkTheme.IsEmpty() ? "default" : "set");
    ApplyForCurrentOsMode(hwnd);
    return;
  }
  if (!isPreviouslyActive) {
    return;
  }
  Log("[theme] disabled; reverting to default theme");
  g_isDefaultThemeApplied = true;
  void* themeService = edge::ThemeServiceForWindow(hwnd);
  if (themeService) {
    UseDefaultOurselves(themeService);
  }
}

}  // namespace edgeplus::theme
