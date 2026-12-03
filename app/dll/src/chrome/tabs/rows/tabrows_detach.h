// tabrows_detach.h — a pane being dragged out of its split, previewed in the
// tab list, and which tabs of a split paint as active. UI thread only.
#pragma once
#include <algorithm>
#include <cstddef>
#include <vector>
#include "edge/api/binding.h"
#include "edge/api/tabs/tab_layout.h"
#include "edge/api/tabs/tab_objects.h"
#include "edge/api/ui/views.h"
#include "core/log.h"
#include "chrome/tabs/rows/tabrows_bounds.h"

namespace edgeplus::tabrows {

// --- a pane being dragged out of its split, previewed in the tab list --------

// The strip index of the tab of the pane being dragged out of its split, or -1.
// While it is set, the tab list is laid out as if that tab had already left its
// split: the split's other tabs close up and the tab stands on its own.
inline constinit int g_previewTabIndex = kNoDetachPreview;
// The parent of the last layout pass's tab views. Only ever used within one
// drag.
inline constinit void* g_listView = nullptr;
// The tab view standing on its own in the preview. Every tab of the active split
// is drawn as the active tab, so this one reports itself inactive (h_is_active)
// and draws as a plain tab would.
inline constinit void* g_previewTab = nullptr;
// The gap between a split and a tab of its own in a horizontal strip.
inline constexpr int kPreviewGapDip = 10;

// Its colours (title ink included) and fill follow its new state at once. The
// colours are the EdgeTab's, not its view's: passing the view as `this` crashed
// Edge.
inline void RepaintPreviewTab(void* tab) {
  const bool isEdgeTab = (tab != nullptr) && edge::IsEdgeTabView(tab);
  if (!isEdgeTab) {
    return;
  }
  using Fn = void(__fastcall*)(void*);
  edge::Callable<Fn>(edge155::rva::EdgeTab_UpdateForegroundColors)(
      edge::TabObjectOfView(tab));
  edge::SchedulePaint(tab);
}

// A tab closed during the drag is gone: only a tab still in the list (directly,
// or in a split's row) is touched.
inline bool IsInList(void* tab) {
  if (!g_listView) {
    return false;
  }
  const size_t count = edge::ViewChildCount(g_listView);
  for (size_t i = 0; i < count; i++) {
    void* child = edge::ViewChildAt(g_listView, i);
    const bool isChild = child == tab;
    if (isChild) {
      return true;
    }
    const size_t rowCount = edge::ViewChildCount(child);
    for (size_t j = 0; j < rowCount; j++) {
      const bool isHoldingTab = edge::ViewChildAt(child, j) == tab;
      if (isHoldingTab) {
        return true;
      }
    }
  }
  return false;
}

inline void SetPreviewTab(void* tab) {
  const bool isPreviewTab = tab == g_previewTab;
  if (isPreviewTab) {
    return;
  }
  void* previous = g_previewTab;
  g_previewTab = tab;
  const bool isPreviousListed = (previous != nullptr) && IsInList(previous);
  if (isPreviousListed) {
    RepaintPreviewTab(previous);
  }
  RepaintPreviewTab(tab);
}

// bool Tab::IsActive(this): `this` is the tab object, not its view. Only the
// focused pane's tab of a split paints as active, however many panes it has;
// the others paint as its unfocused members. Edge's own answer for a split tab
// is "it or one neighbour is active" (offsets.h SLOTCONTROLLER_vtbl_IsActiveTab),
// which in a grown split lit a sliding pair.
using IsActive_t = bool(__fastcall*)(void*);
inline constinit IsActive_t o_is_active = nullptr;
inline bool __fastcall h_is_active(void* tab) {
  const bool isPreviewTab =
      (g_previewTab != nullptr) && tab == edge::TabObjectOfView(g_previewTab);
  if (isPreviewTab) {
    return false;
  }
  if (edge::IsTabObjectInSplit(tab)) {
    return edge::IsTheActiveTabObject(tab);
  }
  return o_is_active(tab);
}

struct DetachLayout {
  size_t slot = 0;
  size_t runStart = 0;  // its split's slots: [runStart, runEnd)
  size_t runEnd = 0;
};

// The slot count when there is no such tab.
inline size_t SlotOfTab(const BoundsList& list, int tabIndex) {
  int tabsSeen = 0;
  for (size_t iIndex = 0; iIndex < list.count; iIndex++) {
    if (list.TabAt(iIndex)) {
      const bool isWantedTab = tabsSeen == tabIndex;
      if (isWantedTab) {
        return iIndex;
      }
      tabsSeen++;
    }
  }
  return list.count;
}

// How far along the list's axis a rect reaches: its top in a vertical list, its
// right edge in a horizontal strip.
inline int ReachOf(const Rect& rect, bool isVertical) {
  return isVertical ? rect.y : rect.x + rect.width;
}

struct RunRects {
  std::vector<Rect> before;
  int left = 0;
  int right = 0;
  int reach = 0;  // the furthest ReachOf any of them has
};

inline RunRects MeasureRun(const BoundsList& list, const DetachLayout& detach,
                           bool isVertical) {
  RunRects run;
  run.before.assign(list.rects + detach.runStart, list.rects + detach.runEnd);
  run.left = run.before.front().x;
  run.right = run.left;
  run.reach = ReachOf(run.before.front(), isVertical);
  for (const Rect& rect : run.before) {
    run.left = std::min(run.left, rect.x);
    run.right = std::max(run.right, rect.x + rect.width);
    run.reach = std::max(run.reach, ReachOf(rect, isVertical));
  }
  return run;
}

inline void CloseUp(const BoundsList& list, const DetachLayout& detach,
                    const RunRects& run) {
  size_t next = 0;
  for (size_t iSlot = detach.runStart; iSlot < detach.runEnd; iSlot++) {
    const bool isOtherSlot = iSlot != detach.slot;
    if (isOtherSlot) {
      list.RectAt(iSlot) = run.before[next++];
    }
  }
}

// Returns how far the shifted tabs then reach, starting from `reach`.
inline int ShiftRemaining(const BoundsList& list, const DetachLayout& detach,
                          int offset, bool isVertical, int reach) {
  for (size_t iSlot = detach.runStart; iSlot < detach.runEnd; iSlot++) {
    const bool isDetachedSlot = iSlot == detach.slot;
    if (isDetachedSlot) {
      continue;
    }
    Rect& rect = list.RectAt(iSlot);
    (isVertical ? rect.y : rect.x) += offset;
    reach = std::max(reach, ReachOf(rect, isVertical));
  }
  return reach;
}

// A vertical list: the leaving tab takes a full row, after the split's rows if it
// was the split's last tab (in the freed row when the last row held it alone),
// else before them, which pushes the others down a row. Returns the reach.
inline int PlaceDetachedVertical(const BoundsList& list,
                                 const DetachLayout& detach,
                                 const RunRects& run, bool isLast,
                                 Rect& detached) {
  const Rect first = run.before.front();
  const Rect last = run.before.back();
  const bool hasFollowing = detach.runEnd < list.count;
  const int rowGap = hasFollowing
                         ? list.RectAt(detach.runEnd).y - (last.y + last.height)
                         : kDefaultRowGap;
  const int pitch = last.height + std::max(rowGap, 0);
  detached.x = run.left;
  detached.width = run.right - run.left;
  if (!isLast) {
    return ShiftRemaining(list, detach, pitch, true, first.y);
  }
  const bool isLastRowFree = run.before[run.before.size() - 2].y != last.y;
  detached.y = isLastRowFree ? last.y : last.y + pitch;
  return detached.y;
}

// A horizontal strip: the leaving tab takes a slot a gap away from the split's
// others, after them if it was the split's last tab, else before them, which
// pushes the others along. Returns the reach.
inline int PlaceDetachedHorizontal(const BoundsList& list,
                                   const DetachLayout& detach,
                                   const RunRects& run, bool isLast,
                                   Rect& detached) {
  const Rect first = run.before.front();
  if (isLast) {
    detached.x = run.before.back().x + kPreviewGapDip;
    return detached.x + detached.width;
  }
  const int offset = first.width + kPreviewGapDip;
  return ShiftRemaining(list, detach, offset, false, first.x + first.width);
}

// The leaving tab stands after the others if it was the split's last tab, else
// before them: the tab list sizes itself from the last tab's rect, so that tab
// must stay the furthest on.
inline void LayOutDetached(const BoundsList& list, const DetachLayout& detach,
                           bool isVertical) {
  const RunRects run = MeasureRun(list, detach, isVertical);
  CloseUp(list, detach, run);
  const bool isLast = detach.slot == detach.runEnd - 1;
  Rect detached = run.before.front();
  const int newReach =
      isVertical ? PlaceDetachedVertical(list, detach, run, isLast, detached)
                 : PlaceDetachedHorizontal(list, detach, run, isLast, detached);
  list.RectAt(detach.slot) = detached;
  const int shift = newReach - run.reach;
  for (size_t i = detach.runEnd; i < list.count; i++) {
    (isVertical ? list.RectAt(i).y : list.RectAt(i).x) += shift;
  }
}

// A pair is Edge's to take apart, so only a grown split gets the preview.
inline void ApplyDetachPreview(void* helper, void* result) {
  const BoundsList list{helper, edge::IdealBoundsRects(result),
                        edge::IdealBoundsCount(result)};
  const bool hasRectPerSlot =
      (list.rects != nullptr) && list.count == edge::TabLayoutSlotCount(helper);
  if (!hasRectPerSlot) {
    return;
  }
  for (size_t i = 0; i < list.count && !g_listView; i++) {
    void* firstTab = list.TabAt(i);
    g_listView = firstTab ? edge::ViewParent(firstTab) : nullptr;
  }
  const bool hasNoPreviewTab = g_previewTabIndex < 0;
  if (hasNoPreviewTab) {
    return;
  }
  DetachLayout detach;
  detach.slot = SlotOfTab(list, g_previewTabIndex);
  const bool isPastEnd = detach.slot >= list.count;
  if (isPastEnd) {
    return;
  }
  void* tab = list.TabAt(detach.slot);
  detach.runStart = detach.slot;
  while (detach.runStart > 0 && list.TabAt(detach.runStart - 1) &&
         edge::IsTabViewInSameSplit(tab, list.TabAt(detach.runStart - 1))) {
    detach.runStart--;
  }
  const size_t length = SplitRunLength(list, detach.runStart);
  detach.runEnd = detach.runStart + length;
  const bool isGrownSplit = length > static_cast<size_t>(kPairedMembers);
  if (!isGrownSplit) {
    return;
  }
  LayOutDetached(list, detach, edge::IsVerticalTabView(tab));
  SetPreviewTab(edge::IsEdgeTabView(tab) ? tab : nullptr);
}

// `kNoDetachPreview` ends the preview. Pass `isRelayoutWanted` false when the real
// change is about to relayout anyway.
inline void SetDetachPreview(int tabIndex, bool isRelayoutWanted = true) {
  const bool isPreview = tabIndex == g_previewTabIndex;
  if (isPreview) {
    return;
  }
  g_previewTabIndex = tabIndex;
  Log("[tabrows] detach preview of tab %d (list view %p, relayout %d)",
      tabIndex, g_listView, isRelayoutWanted ? 1 : 0);
  const bool shouldRelayout = (g_listView != nullptr) && isRelayoutWanted;
  if (shouldRelayout) {
    edge::InvalidateLayout(g_listView);
    edge::LayoutImmediately(g_listView);
  }
  const bool hasNoTab = tabIndex < 0;
  if (hasNoTab) {
    g_listView = nullptr;
    SetPreviewTab(nullptr);
  }
}

}  // namespace edgeplus::tabrows
