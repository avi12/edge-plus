// teardown.h — everything UI-side undone before the DLL unloads: grown splits
// broken up, every feature switched off and Edge's own look back, and no
// config apply still queued let to switch anything on again.
#pragma once
#include <windows.h>
#include "chrome/pane/dividers.h"
#include "chrome/pane/drag.h"
#include "chrome/pane/grip.h"
#include "chrome/pane/overlay.h"
#include "chrome/tabs/live_preview.h"
#include "chrome/tabs/drag/tabdrag_dock.h"
#include "core/shared/config.h"
#include "find/find.h"
#include "layout/anim.h"
#include "permissions/protocol_handlers.h"
#include "permissions/remote_debugging.h"
#include "split/control/appearance.h"
#include "split/control/config_apply.h"
#include "split/control/hotkeys.h"
#include "split/control/split_commands.h"
#include "theme/theme.h"
#include "voices/edge/online_voices.h"

namespace edgeplus::control {

// Set by the UI-side teardown before unload: from then on a config apply still
// queued behind it must not switch anything back on (it once turned the link
// handlers on mid-unload, leaving a vtable slot pointing into the freed DLL).
inline constinit bool g_isTornDown = false;

// Splits are broken up first, while the hooks still render the collapse.
inline void Teardown(HWND hwnd) {
  g_isTornDown = true;
  ForEachBrowserWindow(BreakUpWindowSplits);
  // On this thread, so no config apply can switch it back on behind us.
  protocol_handlers::Remove();
  remote_debugging::Remove();
  voices::TearDown();
  theme::CancelInstallRetry();
  // These one by one and not the whole ApplyConfig, which would put Edge's own
  // theme back and skip a feature that faulted while it was on.
  const config::Wire everySwitchOff{};
  ApplyReadingConfig(hwnd, everySwitchOff);
  find::Apply(false);
  ApplyFollowConfig(everySwitchOff);
  ApplyRemixConfig(hwnd, everySwitchOff);
  live_preview::ApplyConfig(everySwitchOff);
  drag::Cancel();
  tabdrag::Cancel();
  overlay::Remove();
  ApplyCyberpunkSkin(false);
  grip::RemoveAll();
  dividers::RemoveAll();
  anim::Remove();
  if (g_hasHotKeys) {
    UnregisterHotKeys(hwnd);
  }
  g_hasHotKeys = false;
}

}  // namespace edgeplus::control
