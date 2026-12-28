// tabdrag.h — tab drags and split panes. One rule for every drag of one tab,
// whether it began on the tab list or as a pane's grip drag: over the tab list
// it is Edge's own drag, except on a split's tab: that split shows and picks
// it, and letting go there adds the tab at the split's right edge. Off the
// list, inside the window, the picked split shows and the docking preview
// shows where the tab would land as a new pane. A drag starts with the split
// that was showing picked: a pane's own, or the one on screen when its tab was
// grabbed. A plain tab on screen when the tab was grabbed is picked while Alt
// is held, and the drop makes the two a split, the dragged tab on the side the
// preview shows. With nothing picked the drag is Edge's own. UI thread.
// docs/re/tab-drag.md.
#pragma once
#include <utility>
#include "core/shared/channel.h"
#include "layout/tree/dock.h"
#include "chrome/pane/drag.h"
#include "edge/api/ui/events.h"
#include "edge/api/tabs/tab_drag.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/ui/views.h"
#include "chrome/pane/overlay.h"
#include "split/split_ops.h"
#include "chrome/tabs/drag/tabdrag_state.h"
#include "chrome/tabs/drag/tabdrag_pick.h"
#include "chrome/tabs/drag/tabdrag_dock.h"

namespace edgeplus::tabdrag {

// --- the detours -------------------------------------------------------------

// Inside the window the tab list is in (its widget's root view). Out of it
// Edge tears the tab off as ever.
inline bool IsInDragWindow(void* context, Point screenPoint) {
  return Contains(edge::ViewBoundsInScreen(edge::ViewRoot(context)),
                  screenPoint);
}

// TabDragController::ContinueDragging: docking we take the move, since Edge's
// would reorder or tear off the tab; otherwise Edge's own. Docking is over a
// split's tab in the list, or anywhere else in the window once a split (or,
// with Alt, a plain tab) is picked.
using ContinueDragging_t = int(__fastcall*)(void*, const Point*);
inline constinit ContinueDragging_t o_continue_dragging = nullptr;
inline int __fastcall h_continue_dragging(void* controller,
                                          const Point* screenPoint) {
  void* context = edge::DragContext(controller);
  void* tsm = context ? edge::DragContextTabStripModel(context) : nullptr;
  const bool canDock = (tsm != nullptr) && CanDock(controller, tsm);
  if (canDock) {
    PickedSplitFor(controller, tsm, PaneDraggedBy(context));
  }
  const bool isOverTabList =
      canDock && drag::IsOverTabList(context, *screenPoint);
  const bool isAltOverTabList = isOverTabList && IsAltHeld();
  const void* tabUnder =
      isOverTabList ? PickSplitUnder(controller, context, tsm, *screenPoint)
                    : nullptr;
  const bool isAltOverList = (tabUnder == nullptr) && isAltOverTabList;
  if (isAltOverList) {
    tabUnder = PickPlainTabUnder(controller, context, tsm, *screenPoint);
  }
  const bool isOverTargetTab = tabUnder != nullptr;
  void* splitContents = canDock ? DockTarget(tsm) : nullptr;
  const bool isOffTabListWithSplit = (splitContents != nullptr) &&
                                     !isOverTabList &&
                                     IsInDragWindow(context, *screenPoint);
  // Alt over the list holds Edge's drag even between targets: its reordering
  // would slide the next tab away from under the pointer.
  const bool isDock =
      isOverTargetTab || isAltOverTabList || isOffTabListWithSplit;
  if (!isDock) {
    if (g_session.isDocking) {
      LeaveDockMode();
    }
    return o_continue_dragging(controller, screenPoint);
  }
  if (!g_session.isDocking) {
    g_session = Session{};
    g_session.isDocking = true;
    g_session.tsm = tsm;
    g_session.draggedContents = edge::DraggedContents(controller, 0);
    Log("[tabdrag] dock mode");
  }
  const bool isBetweenTargetTabs = isOverTabList && !isOverTargetTab;
  if (isBetweenTargetTabs) {
    g_session.plan = {};
    overlay::Hide();
    return 0;
  }
  ShowTargetAt(edge::IndexOfWebContents(tsm, splitContents));
  PreviewDock(*screenPoint, isOverTargetTab);
  return 0;
}

// TabDragController::EndDrag: the drop is queued, not applied, since changing
// the strip mid-drag ends the drag.
using EndDrag_t = void(__fastcall*)(void*, int);
inline constinit EndDrag_t o_end_drag = nullptr;
inline void __fastcall h_end_drag(void* controller, int reason) {
  PaneOrigin* pane = PaneDraggedBy(edge::DragContext(controller));
  const bool isPaneDrag = pane != nullptr;
  const bool isReleased = reason == edge155::off::TABDRAG_end_complete;
  const bool hasDockTarget = g_session.isDocking &&
                             (g_session.splitContents != nullptr) &&
                             g_session.plan.zone != dock::Zone::kNone;
  const bool isDropping = isReleased && hasDockTarget;
  // As before the tab list took the drag over: let go anywhere but on a dock
  // target and the pane stays a tab of its own (where Edge has its tab); Esc,
  // or a lost capture, puts it back.
  const bool isPuttingPaneBack = isPaneDrag && !isReleased;
  if (isDropping) {
    g_drop = Drop{g_session.tsm, g_session.mcv, g_session.draggedContents,
                  g_session.splitContents, std::move(g_session.plan.result)};
  } else if (isPuttingPaneBack) {
    g_drop = Drop{pane->tsm, pane->mcv, pane->draggedContents,
                  pane->splitContents, std::move(pane->tree)};
  }
  if (isPaneDrag) {
    const char* outcome = "a tab of its own";
    if (isDropping) {
      outcome = "docked";
    } else if (isPuttingPaneBack) {
      outcome = "the pane goes back";
    }
    Log("[tabdrag] the pane's tab drag ended (reason %d): %s", reason, outcome);
    g_paneOrigin.reset();
  }
  overlay::Hide();
  g_session = Session{};
  g_picked = PickedSplit{};
  o_end_drag(controller, reason);
  const bool isDropQueued = isDropping || isPuttingPaneBack;
  if (isDropQueued) {
    channel::Post(channel::CodeOf(channel::Command::kTabDrop));
  }
}

// EventTracker::OnEvent: Alt once switched to docking, and hands used to that
// still hold it; its key events must not end the drag the way every other key
// does.
using TrackerEvent_t = void(__fastcall*)(void*, void*);
inline constinit TrackerEvent_t o_tracker_event = nullptr;
inline void __fastcall h_tracker_event(void* tracker, void* event) {
  const int type = edge::EventType(event);
  const bool isKeyEvent = type == edge155::off::EVENT_type_key_pressed ||
                          type == edge155::off::EVENT_type_key_released;
  const bool isAltKeyEvent = isKeyEvent && IsAltKey(edge::KeyEventCode(event));
  if (isAltKeyEvent) {
    return;
  }
  o_tracker_event(tracker, event);
}

// --- the drop (channel kTabDrop, after EndDrag returned) -------------------

inline void ApplyDrop() {
  if (!g_drop) {
    return;
  }
  const Drop drop = std::move(*g_drop);
  g_drop.reset();
  const int splitIndex = edge::IndexOfWebContents(drop.tsm, drop.splitContents);
  void* draggedTab = edge::TabShowing(drop.tsm, drop.draggedContents);
  const bool hasBothTabs = splitIndex >= 0 && (draggedTab != nullptr);
  if (!hasBothTabs) {
    Log("[tabdrag] drop: a tab went away");
    return;
  }
  edge::ActivateTabAt(drop.tsm, splitIndex);
  anim::g_isNextEntryInPlace = true;
  const bool hasGrown =
      split_ops::GrowWithTree(drop.mcv, drop.tsm, drop.tree, draggedTab);
  Log("[tabdrag] drop: %s", hasGrown ? "the tab is a new pane" : "failed");
}

}  // namespace edgeplus::tabdrag
