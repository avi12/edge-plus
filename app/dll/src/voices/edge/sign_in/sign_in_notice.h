// sign_in_notice.h — tells the user that a sign-in ended while a page was being
// read: a toast of Edge's in the window of that page, with a button that opens
// the service's sign-in page. UI thread only.
#pragma once
#include <windows.h>
#include <chrono>
#include <string>
#include <string_view>
#include "core/log.h"
#include "core/safety/guard.h"
#include "edge/api/page/web_contents.h"
#include "edge/api/speech/utterance_page.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/window/browser.h"
#include "edge/api/window/profile_kind.h"
#include "edge/api/window/toast.h"
#include "split/control/browser_windows.h"
#include "voices/edge/engine/speech_engine.g.h"
#include "voices/edge/network/account_profile.h"
#include "voices/edge/sign_in/account_name.h"
#include "voices/edge/sign_in/account_page.h"

namespace edgeplus::voices {

// Time to look up, read a line and reach for a button.
inline constexpr std::chrono::seconds kNoticeStay{20};
// Whoever listens from another program finds it when coming back.
inline constexpr std::chrono::hours kUnwatchedNoticeStay{1};

// Whether the window that has `webContents` as a tab is the one the user is in.
[[nodiscard]] inline bool IsInFrontOfUser(void* webContents) {
  HWND foreground = GetForegroundWindow();
  if (!control::IsOurBrowserClassWindow(foreground)) {
    return false;
  }
  void* tabStrip = edge::TsmForWindow(foreground);
  return tabStrip != nullptr &&
         edge::IndexOfWebContents(tabStrip, webContents) >= 0;
}

// Whether the notice is in the window of the page `webContents`. An InPrivate page
// speaks through the regular profile's sign-in, so that one is to be renewed.
[[nodiscard]] inline bool ShowSignInNotice(Service service, void* webContents) {
  const void* profile = AccountProfileOf(edge::BrowserContextOf(webContents));
  if (!edge::IsRegularProfile(profile)) {
    return false;
  }
  const SignInPlace place = TopmostBrowserOf(profile)
                                ? SignInPlace::kOpenWindow
                                : SignInPlace::kNormalWindow;
  const std::string text = SignInNoticeText(service, place);
  return edge::ShowToast(
      webContents,
      {.text = text,
       .buttonLabel = SignInNoticeButton(place),
       .onButtonPress =
           [service, profile, place] {
             if (place == SignInPlace::kOpenWindow) {
               OpenAccountPage(profile, SiteSignInAddress(SiteOf(service)));
             }
           },
       .stay =
           IsInFrontOfUser(webContents) ? kNoticeStay : kUnwatchedNoticeStay});
}

// `utterance` is the text the service refused to read, its sign-in having ended;
// null when there is none any more, which nobody is told of. The speaker tells of
// an ended sign-in once (known_list.rs), so this is said once too.
inline void TellSignInExpired(Service service, const void* utterance) {
  bool isShown = false;
  guard::Run(edge155::signatures::Feature::kSignInNotice,
             "an ended sign-in's toast", [&isShown, service, utterance] {
               void* webContents =
                   utterance ? edge::UtteranceWebContents(utterance) : nullptr;
               isShown = webContents != nullptr &&
                         ShowSignInNotice(service, webContents);
             });
  const std::string_view account = AccountNameOf(service);
  Log("[voices] the %.*s sign-in ended, which the user %s",
      static_cast<int>(account.size()), account.data(),
      isShown ? "is told" : "couldn't be told");
}

// Before the DLL goes, and as a service is switched off: no button of ours is
// left in any window.
inline void CloseSignInNotices() {
  guard::Run(edge155::signatures::Feature::kSignInNotice, "closing our toasts",
             [] {
               control::ForEachBrowserWindow([](HWND window) {
                 void* tabStrip = edge::TsmForWindow(window);
                 void* webContents =
                     tabStrip ? edge::ActiveTabContents(tabStrip) : nullptr;
                 if (webContents) {
                   edge::CloseToast(webContents);
                 }
               });
             });
}

}  // namespace edgeplus::voices
