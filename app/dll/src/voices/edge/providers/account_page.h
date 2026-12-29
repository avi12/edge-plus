// account_page.h — a service's own page in a tab of Edge, for what only the user can
// do there: to sign in, or to become somebody else. It is opened when a button of
// the voice box is pressed, and never by itself. UI thread only.
#pragma once
#include <windows.h>
#include <string_view>
#include "core/log.h"
#include "edge/api/page/navigation.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/window/browser.h"
#include "split/control/browser_windows.h"

namespace edgeplus::voices {

// Opens `address` in a new tab, in front, of the window of `profile` that is
// topmost. The profile is only compared: it may be gone.
inline void OpenAccountPage(const void* profile, std::string_view address) {
  void* browser = nullptr;
  // Windows lists the topmost first.
  control::ForEachBrowserWindow([&browser, profile](HWND window) {
    void* browserView = edge::BrowserViewForWindow(window);
    const bool isWanted = browser == nullptr && browserView != nullptr &&
                          edge::ProfileForTabStrip(edge::TabStripModelOf(
                              edge::BrowserOf(browserView))) == profile;
    if (isWanted) {
      browser = edge::BrowserOf(browserView);
    }
  });
  if (!browser) {
    Log("[voices] no window of the profile for an account's page");
    return;
  }
  const edge::OwnedGurl gurl(address);
  const void* page = edge::AddTab(
      browser, gurl.Get(), edge::TabCount(edge::TabStripModelOf(browser)),
      edge::TabPlacement::kInFront);
  Log("[voices] %.*s %s", static_cast<int>(address.size()), address.data(),
      page ? "is opened in a tab" : "couldn't be opened");
}

}  // namespace edgeplus::voices
