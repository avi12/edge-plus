// control.h — runs pane actions on Edge's UI thread: subclasses the browser
// window so its hot-keys and the channel's message (channel.h) run on the thread
// that owns the views, and sends each to its handler in split/control/.
#pragma once
#include <windows.h>
#include <cstring>
#include "core/address.h"
#include "chrome/colours/colour_dump.h"
#include "chrome/pane/drag.h"
#include "chrome/pane/menu.h"
#include "chrome/tabs/tabdrag.h"
#include "chrome/tabs/drag/tabdrag_state.h"
#include "chrome/tabs/drag/tabdrag_simulate.h"
#include "chrome/tabs/rows/tabrows_bounds.h"
#include "chrome/tabs/rows/tabrows_detach.h"
#include "chrome/tabs/rows/tabrows_dump.h"
#include "core/shared/channel.h"
#include "core/log.h"
#include "edge/api/window/browser.h"
#include "edge/offsets.h"
#include "find/find.h"
#include "find/search/find_poll.h"
#include "layout/anim.h"
#include "layout/tree/dock.h"
#include "layout/tree/pane_tree.h"
#include "layout/repaint.h"
#include "layout/state.h"
#include "split/control/appearance.h"
#include "split/control/browser_windows.h"
#include "split/control/config_apply.h"
#include "split/control/hotkeys.h"
#include "split/control/split_commands.h"
#include "split/control/teardown.h"
#include "split/links.h"
#include "split/offer.h"
#include "split/split_ops.h"
#include "theme/reading/reading_mode.h"
#include "theme/remix/pages/remix_skin_mode.h"
#include "theme/theme.h"

namespace edgeplus::control {

using channel::CodeOf;
using channel::Command;
using channel::IsInRange;
using channel::OperandOf;

inline constinit WNDPROC g_originalProcedure = nullptr;

inline constexpr wchar_t kColorSchemeSetting[] = L"ImmersiveColorSet";
inline constexpr UINT kTeardownTimeoutMs = 5000;

// Runs on dllmain's waiter thread. Posting to our own subclassed window means the
// app never has to guess which window we hooked.
inline bool AdoptBrowserWindow(HWND excluded);

// Reads the panel's current config from disk and applies it on the UI thread.
inline void QueueConfigApply() {
  g_hasPendingConfig = LoadPendingConfig();
  if (g_hasPendingConfig) {
    channel::Post(CodeOf(Command::kApplyConfig));
  }
}

inline void OnConfigChanged() {
  // Every browser window closed with Edge still running (in the background):
  // the next one opened takes the channel, so this apply reaches it.
  const bool isWithoutWindow = channel::g_window == nullptr;
  if (isWithoutWindow) {
    AdoptBrowserWindow(nullptr);
  }
  QueueConfigApply();
}

// The commands that serve theming and the DLL itself, so they run with the
// split off too. Whether `command` was one.
inline bool RunServiceCommand(HWND hwnd, Command command) {
  switch (command) {
    case Command::kRedrawFollowedPages:
      RefreshThemeColors();
      return true;
    case Command::kReloadConfig:
      OnConfigChanged();
      return true;
    case Command::kApplyConfig: {
      const bool shouldApply = g_hasPendingConfig && !g_isTornDown;
      if (shouldApply) {
        ApplyConfig(hwnd, g_pendingConfig);
      }
      return true;
    }
    case Command::kApplyTheme:
      ApplyForCurrentOsMode(hwnd);
      return true;
    case Command::kTeardown:
      Teardown(hwnd);
      return true;
    default:
      return false;
  }
}

// The commands that carry an operand in their code (channel.h's `...Base`
// ranges, which no single code falls in). Whether `wparam` was one.
inline bool RunIndexedCommand(HWND hwnd, WPARAM wparam, LPARAM lparam) {
  const bool isMenuArrow =
      IsInRange(wparam, Command::kMenuArrowBase, channel::kDirectionCount);
  if (isMenuArrow) {
    menu::RunArrow(
        static_cast<Direction>(OperandOf(wparam, Command::kMenuArrowBase)));
    return true;
  }
  const bool isDirectionalAdd =
      IsInRange(wparam, Command::kAddPaneBase, channel::kDirectionCount);
  if (isDirectionalAdd) {
    AddPaneByCommand(
        hwnd, static_cast<Direction>(OperandOf(wparam, Command::kAddPaneBase)));
    return true;
  }
  const bool isPreviewDetach = IsInRange(wparam, Command::kPreviewDetachBase,
                                         channel::kShowBarPaneLimit);
  if (isPreviewDetach) {
    drag::ShowDetachInTabList(edge::McvForWindow(hwnd),
                              OperandOf(wparam, Command::kPreviewDetachBase),
                              dock::Zone::kDetach);
    return true;
  }
  const bool isGripPress =
      IsInRange(wparam, Command::kGripPressBase, channel::kShowBarPaneLimit);
  if (isGripPress) {
    tabdrag::SimulateGripPress(edge::McvForWindow(hwnd),
                               OperandOf(wparam, Command::kGripPressBase),
                               channel::PointOf(lparam));
    return true;
  }
  const bool isShowBar =
      IsInRange(wparam, Command::kShowBarBase, channel::kShowBarPaneLimit);
  if (isShowBar) {
    ShowBarByCommand(hwnd, OperandOf(wparam, Command::kShowBarBase));
    return true;
  }
  return false;
}

// The split's commands of one code each. Whether `command` was one.
inline bool RunSplitCommand(HWND hwnd, Command command, LPARAM lparam) {
  switch (command) {
    case Command::kSwap:
      split_ops::SwapActive(edge::McvForWindow(hwnd));
      return true;
    case Command::kEnsureGrips:
      EnsureGripsByCommand(hwnd);
      return true;
    case Command::kDumpTabRows:
      tabrows::Dump(edge::McvForWindow(hwnd));
      return true;
    case Command::kDumpColours:
      colour_dump::Dump(edge::McvForWindow(hwnd));
      return true;
    case Command::kTraceColours:
      colour_dump::Trace(lparam != 0);
      return true;
    case Command::kForceSkinTone:
      ForceSkinTone(hwnd, lparam);
      return true;
    case Command::kForceCyberpunkSkin:
      ApplyCyberpunkSkin(true);
      NotifyColoursChanged(hwnd);
      return true;
    case Command::kEndPreviewDetach:
      tabrows::SetDetachPreview(tabrows::kNoDetachPreview);
      return true;
    case Command::kTabDrop:
      tabdrag::ApplyDrop();
      return true;
    case Command::kGripMoveTo:
      tabdrag::SimulateGripMove(channel::PointOf(lparam));
      return true;
    case Command::kGripRelease:
      tabdrag::SimulateGripEnd(edge155::off::TABDRAG_end_complete);
      return true;
    case Command::kGripEscape:
      tabdrag::SimulateGripEnd(edge155::off::TABDRAG_end_cancel);
      return true;
    case Command::kTabPress:
      tabdrag::SimulateTabPress(edge::McvForWindow(hwnd),
                                static_cast<int>(lparam));
      return true;
    case Command::kHoldAlt:
      tabdrag::g_isScriptedAltHeld = lparam != 0;
      return true;
    case Command::kLinkPane:
      links::OpenLinkPane();
      return true;
    case Command::kCloseOfferPane:
      offer::CloseOfferPane();
      return true;
    default:
      return false;
  }
}

inline void RunCommand(HWND hwnd, WPARAM wparam, LPARAM lparam) {
  const auto command = static_cast<Command>(wparam);
  // With the split off, the DLL stays loaded for theming alone.
  const bool isDone = RunServiceCommand(hwnd, command) || !SplitActive();
  if (isDone) {
    return;
  }
  const bool isHandled = RunIndexedCommand(hwnd, wparam, lparam) ||
                         RunSplitCommand(hwnd, command, lparam);
  if (!isHandled) {
    CreateOrGrowByCommand(hwnd, wparam);
  }
}

// The DLL's timers on the browser window (channel.h's WindowTimer). Whether
// `timerId` was one of them.
inline bool RunTimer(HWND hwnd, WPARAM timerId) {
  switch (static_cast<channel::WindowTimer>(timerId)) {
    case channel::WindowTimer::kAnimationFrame:
      anim::Tick();
      return true;
    case channel::WindowTimer::kFindPoll:
      find::Tick();
      return true;
    case channel::WindowTimer::kReadingPoll:
      reading_mode::Poll();
      return true;
    case channel::WindowTimer::kRemixPoll:
      remix_skin_mode::Poll();
      return true;
    case channel::WindowTimer::kRenderNudge:
      split_ops::SyncPanesToMembers(edge::McvForWindow(hwnd));
      repaint::NudgeAll();
      return true;
    case channel::WindowTimer::kThemeRepaint:
      theme::Repaint(hwnd);
      return true;
  }
  return false;
}

inline LRESULT CALLBACK WindowProcedure(HWND hwnd, UINT message, WPARAM wparam,
                                        LPARAM lparam) {
  // RegisterHotKey must run on the thread that owns the window; this WndProc is
  // exactly that thread, so register lazily on the first message we see — but
  // only while the split is on (the DLL may be loaded for theming alone).
  const bool shouldRegisterHotKeys = !g_hasHotKeys && SplitActive();
  if (shouldRegisterHotKeys) {
    RegisterHotKeys(hwnd);
  }
  const bool isEscapeDuringDrag =
      message == WM_KEYDOWN && wparam == VK_ESCAPE && drag::IsActive();
  if (isEscapeDuringDrag) {
    drag::Cancel();
    return 0;
  }
  const bool isOurTimer = message == WM_TIMER && RunTimer(hwnd, wparam);
  if (isOurTimer) {
    return 0;
  }
  const bool isOurHotKey = message == WM_HOTKEY && HasBinding(wparam);
  if (isOurHotKey) {
    RunHotKey(hwnd, static_cast<HotKey>(wparam));
    return 0;
  }
  const bool isCommand =
      message == channel::g_message && channel::g_message != 0;
  if (isCommand) {
    RunCommand(hwnd, wparam, lparam);
    return 0;
  }
  // Windows broadcasts WM_SETTINGCHANGE with "ImmersiveColorSet" when the user
  // flips light <-> dark. Re-apply the matching theme, but let Edge handle the
  // message first (it updates its own native theme), so defer via the channel.
  const bool isColorSchemeChange =
      message == WM_SETTINGCHANGE && lparam != 0 &&
      wcscmp(FromParameter<const wchar_t*>(lparam), kColorSchemeSetting) == 0;
  if (isColorSchemeChange) {
    channel::Post(CodeOf(Command::kApplyTheme));
  }
  // The window the channel lives in is closing while Edge keeps others open:
  // without moving on, every later config, theme and script command was posted
  // to a dead window and the DLL went silent until Edge restarted.
  const bool isClosing = message == WM_NCDESTROY;
  if (isClosing) {
    WNDPROC originalProcedure = g_originalProcedure;
    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ToParameter(originalProcedure));
    anim::Remove();
    // Its hot-keys went with it; the next window registers them again.
    g_hasHotKeys = false;
    AdoptBrowserWindow(hwnd);
    return CallWindowProcW(originalProcedure, hwnd, message, wparam, lparam);
  }
  return CallWindowProcW(g_originalProcedure, hwnd, message, wparam, lparam);
}

// `excluded` (an LPARAM-packed HWND) is a window that is closing.
inline BOOL CALLBACK FindBrowserWindow(HWND hwnd, LPARAM excluded) {
  const bool isExcluded = hwnd == FromParameter<HWND>(excluded);
  if (isExcluded) {
    return TRUE;
  }
  const bool isVisibleWithTitle =
      (IsWindowVisible(hwnd) != 0) && GetWindowTextLengthW(hwnd) != 0;
  if (!isVisibleWithTitle) {
    return TRUE;
  }
  if (!IsOurBrowserClassWindow(hwnd)) {
    return TRUE;
  }
  // Edge has other windows of this class (toasts, the theme-installed bubble,
  // drag images). Take only a real browser window — one with a live tab strip —
  // so the hot-keys and the theme apply reach it.
  const void* tabStrip = edge::TsmForWindow(hwnd);
  if (!tabStrip) {
    return TRUE;
  }
  channel::g_window = hwnd;
  Log("[control] found browser window hwnd=%p tsm=%p", hwnd, tabStrip);
  return FALSE;
}

// Subclasses a browser window other than `excluded` and points the channel at
// it; false when Edge has none open.
inline bool SubclassBrowserWindow(HWND excluded) {
  channel::g_window = nullptr;
  EnumWindows(FindBrowserWindow, ToParameter(excluded));
  HWND hwnd = channel::g_window;
  if (!hwnd) {
    Log("[control] no browser window to subclass");
    return false;
  }
  g_originalProcedure = FromParameter<WNDPROC>(
      SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ToParameter(WindowProcedure)));
  Log("[control] subclassed hwnd=%p msg=%u", hwnd, channel::g_message);
  return true;
}

// Moves into a browser window other than `excluded` and applies the config
// there; false when Edge has none open.
inline bool AdoptBrowserWindow(HWND excluded) {
  if (!SubclassBrowserWindow(excluded)) {
    return false;
  }
  anim::Install(channel::g_window);
  // Read the panel's current config from disk now, so a DLL injected into an
  // open Edge doesn't race the panel's WM_COPYDATA.
  QueueConfigApply();
  // A (re)load into a split that is already grown: add the grips on the UI thread.
  channel::Post(CodeOf(Command::kEnsureGrips));
  return true;
}

inline void Install() {
  channel::g_message = RegisterWindowMessageW(channel::kMessageName);
  AdoptBrowserWindow(nullptr);
}

// Runs on the unload thread: hand the UI-side teardown to the UI thread and wait
// for it, then restore the original window procedure.
inline void Remove() {
  // Every window closed once with Edge still running, and one was opened since:
  // it holds what the features did, but the channel never moved into it.
  const bool isWithoutWindow = channel::g_window == nullptr;
  if (isWithoutWindow) {
    SubclassBrowserWindow(nullptr);
  }
  HWND hwnd = channel::g_window;
  const bool isSubclassed =
      (hwnd != nullptr) && (g_originalProcedure != nullptr);
  if (isSubclassed) {
    SendMessageTimeoutW(hwnd, channel::g_message, CodeOf(Command::kTeardown), 0,
                        SMTO_BLOCK, kTeardownTimeoutMs, nullptr);
    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ToParameter(g_originalProcedure));
  }
  g_hasHotKeys = false;
  channel::g_window = nullptr;
  g_originalProcedure = nullptr;
}

}  // namespace edgeplus::control
