// tabdrag_simulate.h — a script's stand-in for the mouse on a grip or a tab
// (channel kGripPressBase, kTabPress, kGripMoveTo, kGripRelease, kGripEscape).
#pragma once
#include "chrome/pane/drag.h"
#include "edge/api/split/split_view.h"
#include "edge/api/tabs/tab_drag.h"
#include "edge/api/tabs/tab_strip.h"
#include "chrome/tabs/drag/tabdrag_state.h"
#include "chrome/tabs/drag/tabdrag_dock.h"

namespace edgeplus::tabdrag {

// --- a script's stand-in for the mouse on a grip or a tab ---------------------
// (channel kGripPressBase, kTabPress, kGripMoveTo, kGripRelease, kGripEscape).
// Points are window DIPs. Each calls what the real event reaches: the grip's
// handlers while the pane's drag runs, then what the strip's OnMouseDragged
// and OnMouseReleased call once the tab list runs the drag.

// The split view of the window whose tab list runs a scripted drag, or null.
inline void* ScriptedTabDragMcv() {
  return g_paneOrigin.has_value() ? g_paneOrigin->mcv : g_scriptedTabDragMcv;
}

inline void SimulateGripPress(void* mcv, int pane, Point rootLocation) {
  const bool hasPane =
      (mcv != nullptr) && std::cmp_less(pane, edge::McvCount(mcv));
  if (hasPane) {
    drag::Begin(mcv, pane, rootLocation);
  }
}

// Presses the tab at strip `index` in its middle and starts its drag.
inline void SimulateTabPress(void* mcv, int index) {
  void* tsm = mcv ? edge::McvTabStripModel(mcv) : nullptr;
  void* contents = tsm ? edge::TabWebContentsAt(tsm, index) : nullptr;
  if (!contents) {
    return;
  }
  const bool isStarted = StartEdgeTabDrag(mcv, contents, Point{});
  g_scriptedTabDragMcv = isStarted ? mcv : nullptr;
  Log("[tabdrag] script pressed tab %d: %s", index,
      isStarted ? "dragging" : "no drag");
}

inline void SimulateGripMove(Point rootLocation) {
  if (drag::IsActive()) {
    OnGripDragged(rootLocation);
    return;
  }
  void* mcv = ScriptedTabDragMcv();
  void* context =
      mcv ? edge::BrowserViewDragContext(edge::McvBrowserView(mcv)) : nullptr;
  void* controller = context ? edge::DragContextController(context) : nullptr;
  if (controller) {
    edge::TabDragMoveTo(controller, drag::RootToScreen(mcv, rootLocation));
  }
}

// `reason`: TABDRAG_end_complete (let go) or TABDRAG_end_cancel (Escape).
inline void SimulateGripEnd(int reason) {
  if (drag::IsActive()) {
    const bool isDragCompleted = reason == edge155::off::TABDRAG_end_complete;
    if (isDragCompleted) {
      drag::Release();
    } else {
      drag::Cancel();
    }
    return;
  }
  void* mcv = ScriptedTabDragMcv();
  g_scriptedTabDragMcv = nullptr;
  if (mcv) {
    edge::DragContextEndDrag(
        edge::BrowserViewDragContext(edge::McvBrowserView(mcv)), reason);
  }
}

}  // namespace edgeplus::tabdrag
