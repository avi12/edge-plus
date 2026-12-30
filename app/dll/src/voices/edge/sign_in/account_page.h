// account_page.h — a service's sign-in page in a tab of Edge. It is opened when a
// button for that is pressed, the voice box's or the notice's, and never by
// itself. UI thread only.
#pragma once
#include <windows.h>
#include <string_view>
#include "core/log.h"
#include "edge/api/page/navigation.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/window/browser.h"
#include "split/control/browser_windows.h"

namespace edgeplus::voices {

// The Browser of the window of `profile` that is topmost, null when it has none.
// The profile is only compared: it may be gone.
[[nodiscard]] inline void* TopmostBrowserOf(const void* profile) {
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
  return browser;
}

// Opens `address` in a new tab of that window, and brings both to the front.
inline void OpenAccountPage(const void* profile, std::string_view address) {
  void* browser = TopmostBrowserOf(profile);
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
