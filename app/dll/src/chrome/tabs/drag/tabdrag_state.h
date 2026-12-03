// tabdrag_state.h — what a tab drag keeps between events (the session, the
// queued drop, the pane a grip drag came from, the picked split) and the
// small questions asked of it. UI thread.
#pragma once
#include <windows.h>
#include <optional>
#include "layout/tree/dock.h"
#include "edge/api/split/split_model.h"
#include "edge/api/split/split_view.h"
#include "edge/api/tabs/tab_drag.h"
#include "edge/api/tabs/tab_strip.h"

namespace edgeplus::tabdrag {

struct Session {
  bool isDocking = false;  // the moves preview a dock, Edge's drag is paused
  void* tsm = nullptr;
  void* draggedContents = nullptr;
  void* splitContents = nullptr;  // the split shown for the dock, if any
  void* mcv = nullptr;            // the split view the plan is for
  dock::Plan plan;                // what releasing now would do
};
inline constinit Session g_session;

// Applied once the drag has finished ending (channel kTabDrop).
struct Drop {
  void* tsm = nullptr;
  void* mcv = nullptr;
  void* draggedContents = nullptr;
  void* splitContents = nullptr;
  Node tree;  // the split's layout with the dragged tab as its newest pane
};
inline constinit std::optional<Drop> g_drop;

// A pane whose grip drag reached the tab list: from there its tab is dragged by
// Edge (TakeOverPaneDrag) and docks as any tab's drag does; a cancelled drag
// puts the pane back.
struct PaneOrigin {
  void* tsm = nullptr;
  void* mcv = nullptr;
  void* context = nullptr;  // the tab strip running the drag
  void* draggedContents = nullptr;
  void* splitContents = nullptr;  // a pane that stayed: it shows the split
  Node tree;  // the split as it was, the pane renumbered as its newest
};
inline constinit std::optional<PaneOrigin> g_paneOrigin;

// The split view of the window whose tab list a script pressed a tab of
// (SimulateTabPress).
inline constinit void* g_scriptedTabDragMcv = nullptr;

// The split a drag would dock into once off the tab list: the last split tab
// the pointer crossed there, or a pane's own split; or the plain tab that was
// showing, which counts only while Alt is held. It outlives the switches
// between Edge's drag and docking, which reset g_session.
struct PickedSplit {
  void* controller = nullptr;  // the drag it was picked in
  void* splitContents = nullptr;
};
inline constinit PickedSplit g_picked;

// The page of the active tab last laid out, and the one before it. A press on
// a tab activates it before its drag starts, so the split the user was looking
// at when they grabbed the tab is the page before. (Switching tabs does not go
// through MultiContentsView::SetWebContentsAtIndex; the layout always follows.)
struct ShownPages {
  void* current = nullptr;
  void* previous = nullptr;
};
inline constinit ShownPages g_shown;

// Every layout of a window's split view (split_view_detours.h h_calc).
inline void OnLaidOut(void* mcv) {
  void* tsm = edge::McvTabStripModel(mcv);
  void* tab = tsm ? edge::ActiveTab(tsm) : nullptr;
  void* webContents = tab ? edge::TabContents(tab) : nullptr;
  const bool isNewPage =
      (webContents != nullptr) && webContents != g_shown.current;
  if (isNewPage) {
    g_shown = ShownPages{webContents, g_shown.current};
  }
}

// The page shown until the press on the dragged tab, or null. Only compared,
// never dereferenced: the pages may be gone.
inline void* PageShownBefore(void* controller) {
  const bool isDraggedTabJustShown =
      g_shown.current == edge::DraggedContents(controller, 0);
  return isDraggedTabJustShown ? g_shown.previous : nullptr;
}

inline bool IsSplitPage(void* tsm, void* contents) {
  void* tab = edge::TabShowing(tsm, contents);
  return (tab != nullptr) && edge::TabIsSplit(tab);
}

// A script's stand-in for the Alt key (channel kHoldAlt).
inline constinit bool g_isScriptedAltHeld = false;

inline bool IsAltHeld() {
  return g_isScriptedAltHeld || GetKeyState(VK_MENU) < 0;
}

inline bool IsAltKey(int keyCode) {
  return keyCode == VK_MENU || keyCode == VK_LMENU || keyCode == VK_RMENU;
}

inline bool CanDock(void* controller, void* tsm) {
  const bool isSingleTabDrag = edge::IsDraggingTabs(controller) &&
                               edge::DraggedTabCount(controller) == 1;
  if (!isSingleTabDrag) {
    return false;
  }
  void* contents = edge::DraggedContents(controller, 0);
  void* tab = edge::TabShowing(tsm, contents);
  return (tab != nullptr) && !edge::TabIsSplit(tab);
}

// The pane whose drag the strip `context` is running, or null.
inline PaneOrigin* PaneDraggedBy(const void* context) {
  const bool isPaneDrag = g_paneOrigin.has_value() && (context != nullptr) &&
                          g_paneOrigin->context == context;
  return isPaneDrag ? &g_paneOrigin.value() : nullptr;
}

}  // namespace edgeplus::tabdrag
