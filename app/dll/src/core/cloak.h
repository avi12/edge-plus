// cloak.h — keeps the window this thread shows out of sight until the caller has
// it where it belongs. Edge shows the voice box of Read Aloud where it was left,
// or at the wrong end of the bar when it is new, and moves it only after: a
// frame of it would be seen there. UI thread only.
#pragma once
#include <windows.h>
#include <dwmapi.h>
#include "core/address.h"

namespace edgeplus {

// Out of the hook's reach otherwise: Windows gives it no data of ours.
inline constinit HWND g_cloakedWindow = nullptr;

// A cloaked window is shown, focused and painted as any other, but not drawn on
// the screen.
inline void SetCloaked(HWND window, bool isCloaked) {
  const BOOL value = isCloaked ? TRUE : FALSE;
  DwmSetWindowAttribute(window, DWMWA_CLOAK, &value, sizeof(value));
}

// Sees each message sent on this thread before the window does.
inline LRESULT CALLBACK CloakAsShown(int code, WPARAM wparam, LPARAM lparam) {
  if (code == HC_ACTION) {
    const auto* sent = FromParameter<const CWPSTRUCT*>(lparam);
    const bool isShowing =
        sent->message == WM_WINDOWPOSCHANGING &&
        (FromParameter<const WINDOWPOS*>(sent->lParam)->flags &
         SWP_SHOWWINDOW) != 0;
    const bool isTopLevelShown =
        isShowing && GetAncestor(sent->hwnd, GA_ROOT) == sent->hwnd;
    if (isTopLevelShown) {
      g_cloakedWindow = sent->hwnd;
      SetCloaked(g_cloakedWindow, true);
    }
  }
  return CallNextHookEx(nullptr, code, wparam, lparam);
}

// While one lives, a top-level window shown on this thread stays cloaked.
class ScopedShowCloak {
 public:
  ScopedShowCloak()
      : hook_(SetWindowsHookExW(WH_CALLWNDPROC, CloakAsShown, nullptr,
                                GetCurrentThreadId())) {
  }
  ~ScopedShowCloak() {
    if (hook_) {
      UnhookWindowsHookEx(hook_);
    }
    if (g_cloakedWindow) {
      SetCloaked(g_cloakedWindow, false);
      g_cloakedWindow = nullptr;
    }
  }
  ScopedShowCloak(const ScopedShowCloak&) = delete;
  ScopedShowCloak& operator=(const ScopedShowCloak&) = delete;
  ScopedShowCloak(ScopedShowCloak&&) = delete;
  ScopedShowCloak& operator=(ScopedShowCloak&&) = delete;

 private:
  HHOOK hook_;
};

}  // namespace edgeplus
