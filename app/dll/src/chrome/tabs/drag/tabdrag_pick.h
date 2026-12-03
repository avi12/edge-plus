// tabdrag_pick.h — which split, or plain tab, a drag over the tab list picks,
// and so what it docks into. UI thread.
#pragma once
#include <algorithm>
#include "edge/api/split/split_model.h"
#include "edge/api/tabs/tab_drag.h"
#include "edge/api/tabs/tab_strip.h"
#include "edge/api/ui/views.h"
#include "chrome/tabs/drag/tabdrag_state.h"

namespace edgeplus::tabdrag {

// How far above and below its rows a split's tabs still take a drop, in DIPs.
// Edge's drag moves the dragged tab past a neighbour by its middle, so a split
// right beside the dragged tab would otherwise be reached only at its edge.
inline constexpr int kSplitRowsReach = 12;

// The rows of the split whose member is at strip `first`: every member's tab
// as one box (a split spread over rows may leave one half empty), the dragged
// tab aside. `next` is set past the split's last member.
inline Rect SplitRowsAt(void* context, void* tsm, void* draggedContents,
                        int first, int& next) {
  void* firstTab = edge::TabModelAt(tsm, first);
  const int tabCount = edge::TabCount(tsm);
  Rect rows{};
  next = first;
  while (next < tabCount &&
         edge::IsSameSplit(firstTab, edge::TabModelAt(tsm, next))) {
    void* contents = edge::TabWebContentsAt(tsm, next);
    void* tabView = contents == draggedContents
                        ? nullptr
                        : edge::DragContextTabFor(context, contents);
    if (tabView) {
      rows = Union(rows, edge::ViewBoundsInScreen(tabView));
    }
    next++;
  }
  return rows;
}

// The strip index of a member of the split whose rows hold the point; -1 if
// none.
inline int SplitUnder(void* context, void* tsm, void* draggedContents,
                      Point screenPoint) {
  const int tabCount = edge::TabCount(tsm);
  int i = 0;
  while (i < tabCount) {
    void* tab = edge::TabModelAt(tsm, i);
    if (!edge::TabIsSplit(tab)) {
      i++;
      continue;
    }
    int next = i;
    const Rect rows = SplitRowsAt(context, tsm, draggedContents, i, next);
    const bool isUnderPointer =
        !Empty(rows) &&
        Contains(GrowVertically(rows, kSplitRowsReach), screenPoint);
    if (isUnderPointer) {
      return i;
    }
    i = std::max(next, i + 1);
  }
  return -1;
}

// The picked split, or plain tab, at strip `index`.
inline void ShowTargetAt(int index) {
  const void* tab = edge::TabModelAt(g_session.tsm, index);
  const bool isHiddenTab =
      (tab != nullptr) && tab != edge::ActiveTab(g_session.tsm);
  if (!isHiddenTab) {
    return;
  }
  edge::ActivateTabAt(g_session.tsm, index);
  g_session.splitContents = edge::TabWebContentsAt(g_session.tsm, index);
  Log("[tabdrag] showing tab %d to dock into", index);
}

// Every move over the tab list: a split under the pointer is picked, and
// returned; null over any other tab.
inline void* PickSplitUnder(void* controller, void* context, void* tsm,
                            Point screenPoint) {
  void* draggedContents = edge::DraggedContents(controller, 0);
  const int index = SplitUnder(context, tsm, draggedContents, screenPoint);
  const bool isOutOfStrip = index < 0;
  if (isOutOfStrip) {
    return nullptr;
  }
  void* splitContents = edge::TabWebContentsAt(tsm, index);
  const bool isOtherSplit = g_picked.splitContents != splitContents;
  if (isOtherSplit) {
    Log("[tabdrag] picked the split of tab %d", index);
  }
  g_picked = PickedSplit{controller, splitContents};
  return splitContents;
}

// Every move over the tab list with Alt held: a plain tab under the pointer is
// picked, and returned; null over none. Edge's drag is paused while Alt is held
// there (h_continue_dragging), so the tabs stay put under the pointer.
inline void* PickPlainTabUnder(void* controller, void* context, void* tsm,
                               Point screenPoint) {
  const void* draggedContents = edge::DraggedContents(controller, 0);
  const int tabCount = edge::TabCount(tsm);
  for (int i = 0; i < tabCount; i++) {
    void* contents = edge::TabWebContentsAt(tsm, i);
    const bool isOtherPlainTab =
        contents != draggedContents && !IsSplitPage(tsm, contents);
    if (!isOtherPlainTab) {
      continue;
    }
    void* tabView = edge::DragContextTabFor(context, contents);
    const bool isUnderPointer =
        (tabView != nullptr) &&
        Contains(edge::ViewBoundsInScreen(tabView), screenPoint);
    if (!isUnderPointer) {
      continue;
    }
    const bool isOtherContents = g_picked.splitContents != contents;
    if (isOtherContents) {
      Log("[tabdrag] picked plain tab %d", i);
    }
    g_picked = PickedSplit{controller, contents};
    return contents;
  }
  return nullptr;
}

// The split or plain tab picked in this drag, or null. A new drag starts with
// its pane's own split, or else the page shown when its tab was grabbed.
inline void* PickedSplitFor(void* controller, void* tsm,
                            const PaneOrigin* pane) {
  const bool isOtherController = g_picked.controller != controller;
  if (isOtherController) {
    void* splitContents =
        pane ? pane->splitContents : PageShownBefore(controller);
    g_picked = PickedSplit{controller, splitContents};
    const char* picked = "nothing";
    if (splitContents) {
      picked = IsSplitPage(tsm, splitContents) ? "a split" : "a plain tab";
    }
    Log("[tabdrag] a drag starts with %s picked (Alt %s)", picked,
        IsAltHeld() ? "held" : "up");
  }
  return g_picked.splitContents;
}

// What the drag docks into now: a picked plain tab only while Alt is held, so
// without it the drag stays Edge's and tears the tab off as ever. A tab torn
// off into another window has left the pick behind.
inline void* DockTarget(void* tsm) {
  void* contents = g_picked.splitContents;
  const bool isInThisStrip =
      (contents != nullptr) && edge::IndexOfWebContents(tsm, contents) >= 0;
  if (!isInThisStrip) {
    return nullptr;
  }
  const bool isPlainTabWithoutAlt = !IsSplitPage(tsm, contents) && !IsAltHeld();
  return isPlainTabWithoutAlt ? nullptr : contents;
}

}  // namespace edgeplus::tabdrag
