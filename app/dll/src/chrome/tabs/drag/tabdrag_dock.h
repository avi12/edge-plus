// tabdrag_dock.h — docking: the preview shown while a drag is off the tab list,
// leaving it, and a pane's grip drag handed over to Edge's tab drag. UI thread.
#pragma once
#include <algorithm>
#include <utility>
#include "core/shared/channel.h"
#include "layout/tree/dock.h"
#include "chrome/pane/drag.h"
#include "edge/api/window/browser.h"
#include "edge/api/split/split_view.h"
#include "edge/api/tabs/tab_drag.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/ui/views.h"
#include "layout/geometry.h"
#include "chrome/pane/overlay.h"
#include "split/split_ops.h"
#include "layout/state.h"
#include "chrome/tabs/drag/tabdrag_state.h"

namespace edgeplus::tabdrag {

// `isOverTargetTab`: the pointer is on the target's tab in the list, where the
// tab joins at the right edge; over the page, the pointer places it. A plain
// tab shown is a split of one pane, leaf 0, which the drop pairs with the
// dragged tab.
inline void PreviewDock(Point screenPoint, bool isOverTargetTab) {
  void* mcv = edge::McvForWindow(channel::g_window);
  const bool isOwnWindowShown =
      (mcv != nullptr) &&
      edge::TsmForWindow(channel::g_window) == g_session.tsm;
  if (!isOwnWindowShown) {
    g_session.plan = {};
    overlay::Hide();
    return;
  }
  const int panes = edge::McvActiveSplitPanes(mcv);
  const bool isSplitShown = panes >= split_data::kMinSplitMembers;
  const Node tree = isSplitShown ? geometry::LiveTree(mcv, panes) : MakeLeaf(0);
  const Rect splitArea = geometry::SplitArea(mcv);
  // The tab becomes the split's newest pane: leaf `panes` (GrowSplit).
  if (isOverTargetTab) {
    g_session.plan =
        dock::Finish(tree, splitArea, panes, dock::Source::kIncoming,
                     dock::Zone::kRootEdge, kNoLeaf, Direction::kRight);
  } else {
    Point point = screenPoint;
    edge::ConvertPointFromScreen(mcv, &point);
    g_session.plan =
        dock::ResolveIncoming(tree, splitArea, point, panes, g_session.plan);
  }
  g_session.mcv = mcv;
  const bool hasDropTarget = g_session.plan.zone != dock::Zone::kNone;
  if (hasDropTarget) {
    overlay::Show(channel::g_window,
                  drag::SplitToScreen(mcv, g_session.plan.preview),
                  drag::StyleOf(g_session.plan.zone));
  } else {
    overlay::Hide();
  }
}

// Edge's drag expects the dragged tab active again.
inline void LeaveDockMode() {
  overlay::Hide();
  const int draggedIndex =
      edge::IndexOfWebContents(g_session.tsm, g_session.draggedContents);
  const bool hasShownSplit =
      (g_session.splitContents != nullptr) && draggedIndex >= 0;
  if (hasShownSplit) {
    edge::ActivateTabAt(g_session.tsm, draggedIndex);
  }
  g_session = Session{};
  Log("[tabdrag] Edge's drag again");
}

// The split view is being destroyed: nothing still queued may reach it.
inline void ForgetSplitView(void* mcv) {
  const bool isSessionView = g_session.mcv == mcv;
  if (isSessionView) {
    overlay::Hide();
    g_session = Session{};
  }
  const bool isDropForIt = g_drop && g_drop->mcv == mcv;
  if (isDropForIt) {
    g_drop.reset();
  }
  const bool isPaneFromIt = g_paneOrigin && g_paneOrigin->mcv == mcv;
  if (isPaneFromIt) {
    g_paneOrigin.reset();
  }
  const bool isScriptedDragView = g_scriptedTabDragMcv == mcv;
  if (isScriptedDragView) {
    g_scriptedTabDragMcv = nullptr;
  }
}

inline void Cancel() {
  overlay::Hide();
  g_session = Session{};
  g_picked = PickedSplit{};
  g_drop.reset();
  g_paneOrigin.reset();
}

// --- a pane's grip drag that reaches the tab list -----------------------------

// Starts Edge's own drag of the tab showing `draggedContents`, as a press on
// that tab would, then hands the strip the mouse capture as the attach of a
// tab dragged in from another window does: from here views sends the strip
// the moves and the release. Returns false if no drag started.
inline bool StartEdgeTabDrag(void* mcv, void* draggedContents,
                             Point rootLocation) {
  void* tsm = edge::McvTabStripModel(mcv);
  void* context = edge::BrowserViewDragContext(edge::McvBrowserView(mcv));
  if (!context) {
    return false;
  }
  // Like a press, which selects the tab: Edge drags the selected tabs.
  edge::ActivateTabAt(tsm, edge::IndexOfWebContents(tsm, draggedContents));
  void* tabView = edge::DragContextTabFor(context, draggedContents);
  if (!tabView) {
    return false;
  }
  // The tab list animates a tab that just left a split's row, and no drag
  // starts while it does. Ending that also puts the tab where it is going.
  edge::TabStripStopAnimating(
      edge::BrowserViewTabStrip(edge::McvBrowserView(mcv)));
  Point grabPoint = rootLocation;
  edge::ConvertPoint(edge::ViewRoot(tabView), tabView, &grabPoint);
  const Rect tabBounds = edge::ViewBounds(tabView);
  grabPoint.x = std::clamp(grabPoint.x, 0, std::max(tabBounds.width - 1, 0));
  grabPoint.y = tabBounds.height / 2;
  edge::StartTabDrag(tabView, grabPoint);
  void* controller = edge::DragContextController(context);
  if (!controller) {
    return false;
  }
  edge::TabDragSetCapture(controller, context);
  return true;
}

// Takes the pane out of its split and drags its tab (StartEdgeTabDrag).
inline bool TakeOverPaneDrag(void* mcv, int pane, Point rootLocation) {
  void* tsm = edge::McvTabStripModel(mcv);
  void* context = edge::BrowserViewDragContext(edge::McvBrowserView(mcv));
  const int panes = edge::McvActiveSplitPanes(mcv);
  const bool hasStrip =
      (tsm != nullptr) && (context != nullptr) && pane < panes;
  if (!hasStrip) {
    return false;
  }
  Node tree = geometry::LiveTree(mcv, panes);
  RenumberAsNewest(tree, pane, panes - 1);
  void* draggedContents =
      edge::ContainerWebContents(edge::McvContainerAt(mcv, pane));
  void* splitContents =
      edge::ContainerWebContents(edge::McvContainerAt(mcv, pane == 0 ? 1 : 0));
  if (!split_ops::DetachPane(mcv, pane)) {
    return false;
  }
  if (!StartEdgeTabDrag(mcv, draggedContents, rootLocation)) {
    Log("[tabdrag] pane %d left its split, but Edge started no drag", pane);
    return false;
  }
  g_paneOrigin = PaneOrigin{
      tsm, mcv, context, draggedContents, splitContents, std::move(tree)};
  Log("[tabdrag] pane %d is a dragged tab now", pane);
  return true;
}

// A grip's every drag move (pane_input_detours.h): the pane's own drag until
// it reaches the tab list, which then takes it over.
inline void OnGripDragged(Point rootLocation) {
  if (!drag::IsReadyForTabList(rootLocation)) {
    drag::Move(rootLocation);
    return;
  }
  const drag::HandedOff handedOff = drag::HandOff();
  TakeOverPaneDrag(handedOff.mcv, handedOff.pane, rootLocation);
}

}  // namespace edgeplus::tabdrag
