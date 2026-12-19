// debugging_session.h — how long "Allow this session" lasts: until the last
// browser window closes, however many there are. Not until the process ends:
// Edge can stay running in the background with no window. Edge's workspaces are
// not told apart. UI thread only.
#pragma once
#include <windows.h>
#include "core/address.h"
#include "core/log.h"
#include "edge/api/window/browser.h"
#include "split/control/browser_windows.h"

namespace edgeplus::debugging_session {

inline constinit HWINEVENTHOOK g_windowWatch = nullptr;

// Open while this is set: the watch exists exactly as long as the session.
[[nodiscard]] inline bool IsOpen() {
  return g_windowWatch != nullptr;
}

inline void End() {
  if (!IsOpen()) {
    return;
  }
  UnhookWinEvent(g_windowWatch);
  g_windowWatch = nullptr;
  Log("[debugging] session ended");
}

// A browser window has a tab strip; Edge's bubbles and dialogs share its window
// class and have none.
inline BOOL CALLBACK FindBrowserWindow(HWND window, LPARAM lparam) {
  const bool isBrowserWindow = control::IsOurBrowserClassWindow(window) &&
                               IsWindowVisible(window) != FALSE &&
                               edge::TsmForWindow(window) != nullptr;
  if (!isBrowserWindow) {
    return TRUE;
  }
  *FromParameter<bool*>(lparam) = true;
  return FALSE;
}

inline void CALLBACK OnWindowDestroyed(HWINEVENTHOOK, DWORD, HWND, LONG object,
                                       LONG, DWORD, DWORD) {
  const bool isWindow = object == OBJID_WINDOW;
  if (!isWindow) {
    return;
  }
  bool hasBrowserWindow = false;
  EnumWindows(FindBrowserWindow, ToParameter(&hasBrowserWindow));
  if (!hasBrowserWindow) {
    End();
  }
}

// Out of context: the event arrives through this thread's messages, after the
// window is gone.
inline void Begin() {
  if (IsOpen()) {
    return;
  }
  g_windowWatch = SetWinEventHook(
      EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY, nullptr, OnWindowDestroyed,
      GetCurrentProcessId(), GetCurrentThreadId(), WINEVENT_OUTOFCONTEXT);
}

}  // namespace edgeplus::debugging_session
