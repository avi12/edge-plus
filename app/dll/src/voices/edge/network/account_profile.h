// account_profile.h — whose sign-in a voice uses: the regular profile of a
// window, also of an InPrivate one, and which such profiles have a window now.
// UI thread only.
#pragma once
#include <windows.h>
#include "core/address.h"
#include "edge/api/page/web_contents.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/window/browser.h"
#include "edge/api/window/profile_kind.h"
#include "split/control/browser_windows.h"
#include "voices/edge/engine/speech_engine.g.h"

namespace edgeplus::voices {

// The profile whose sign-in the voices of `browserContext` use: the regular
// profile behind an InPrivate one, else its own. Never another regular profile's.
[[nodiscard]] inline void* AccountProfileOf(const void* browserContext) {
  void* regular = edge::RegularProfileBehind(browserContext);
  return regular ? regular : FromAddress<void*>(AddressOf(browserContext));
}

[[nodiscard]] inline ProfileId ProfileIdOf(const void* browserContext) {
  return ProfileId{AddressOf(AccountProfileOf(browserContext))};
}

// Calls `visit` with the account profile (AccountProfileOf) of each window that
// has a profile: an InPrivate window shows the regular profile behind it.
template <class Visit>
inline void ForEachShownBrowserContext(Visit visit) {
  control::ForEachBrowserWindow([&visit](HWND window) {
    void* tabStrip = edge::TsmForWindow(window);
    const void* browserContext =
        tabStrip ? edge::ProfileForTabStrip(tabStrip) : nullptr;
    if (browserContext) {
      visit(AccountProfileOf(browserContext));
    }
  });
}

// Calls `visit` with each profile that has a browser window.
template <class Visit>
inline void ForEachShownProfile(Visit visit) {
  ForEachShownBrowserContext([&visit](void* browserContext) {
    visit(ProfileIdOf(browserContext));
  });
}

// Calls `visit` with the address of each tab of each regular window, and its
// profile.
template <class Visit>
inline void ForEachRegularPage(Visit visit) {
  control::ForEachBrowserWindow([&visit](HWND window) {
    void* tabStrip = edge::TsmForWindow(window);
    const void* browserContext =
        tabStrip ? edge::ProfileForTabStrip(tabStrip) : nullptr;
    if (!browserContext || !edge::IsRegularProfile(browserContext)) {
      return;
    }
    const int count = edge::TabCount(tabStrip);
    for (int i = 0; i < count; i++) {
      if (void* page = edge::TabWebContentsAt(tabStrip, i)) {
        visit(ProfileIdOf(browserContext), edge::TabUrl(page));
      }
    }
  });
}

// The browser context `profile` names, when a window shows it, its own or an
// InPrivate one; else null. The id may name one that is gone, so nothing else
// tells it.
[[nodiscard]] inline void* ShownBrowserContext(ProfileId profile) {
  void* shown = nullptr;
  ForEachShownBrowserContext([&shown, profile](void* browserContext) {
    if (ProfileIdOf(browserContext) == profile) {
      shown = browserContext;
    }
  });
  return shown;
}

}  // namespace edgeplus::voices
