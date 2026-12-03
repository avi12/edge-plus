// tabrows.h — how the tab list shows a split's tabs. Edge's tab strip layout
// (TabStripLayoutHelper, shared by the horizontal strip and the vertical list)
// draws a split as ONE row of two tabs; every member after the pair is given the
// second half's rect and they pile up there. Also a hit-test dump of the views
// under a point (channel kDumpTabRows). UI thread only.
//
// A piled-up split is spread over rows that mirror its panes (layout/tree/tab_grid.h):
// the rows and columns of its pane layout tree, so 3 panes side by side are one
// row of 3 tabs and a 2x2 split two rows of 2, however narrow the list. A flat
// split (no tree of its own) is one row, wrapped by width only when a tab would
// get under kMinSlotWidth. A dragged split is drawn the same way.
#pragma once
#include <algorithm>
#include "edge/api/tabs/tab_layout.h"
#include "edge/api/tabs/tab_objects.h"
#include "core/log.h"
#include "layout/tree/pane_tree.h"
#include "layout/tree/tab_grid.h"
#include "layout/state.h"
#include "chrome/tabs/rows/tabrows_bounds.h"
#include "chrome/tabs/rows/tabrows_detach.h"

namespace edgeplus::tabrows {

// The grid of the split whose first tab view is `tabView`: its panes' own rows
// and columns, with member i as pane i (Edge feeds its panes in strip order); a
// flat split's panes already follow strip order.
inline tab_grid::TabGrid GridOfSplit(void* tabView, size_t length,
                                     int rowWidth) {
  const Node* tree = TreeOfSplit(edge::TabViewSplitToken(tabView));
  const bool isTreeOfRun =
      (tree != nullptr) && std::cmp_equal(LeafCount(*tree), length);
  return isTreeOfRun
             ? tab_grid::GridOfTree(*tree)
             : tab_grid::GridOfFlatSplit(static_cast<int>(length), rowWidth);
}

// Places the run's tabs on `grid`'s rows within [rowLeft, rowRight).
inline void SpreadRun(const BoundsList& list, size_t start,
                      const tab_grid::TabGrid& grid, int rowLeft, int rowRight,
                      int rowPitch) {
  const Rect first = list.RectAt(start);
  const int rowWidth = rowRight - rowLeft;
  int placed = 0;
  for (size_t iRow = 0; iRow < grid.rowSizes.size(); iRow++) {
    const int slots = grid.rowSizes[iRow];
    for (int iSlot = 0; iSlot < slots; iSlot++) {
      const int position = placed + iSlot;
      const int member = grid.order.empty() ? position : grid.order[position];
      Rect& rect = list.RectAt(start + static_cast<size_t>(member));
      rect.x = rowLeft + rowWidth * iSlot / slots;
      rect.width = rowLeft + rowWidth * (iSlot + 1) / slots - rect.x;
      rect.y = first.y + static_cast<int>(iRow) * rowPitch;
      rect.height = first.height;
    }
    placed += slots;
  }
}

// Spreads a piled-up split over as many rows as it needs, at the strip's own row
// pitch, and pushes every later tab down. The container's preferred height is
// computed from these rects too, so this fixes both.
inline void SpreadPiledSplits(void* helper, void* result) {
  const BoundsList list{helper, edge::IdealBoundsRects(result),
                        edge::IdealBoundsCount(result)};
  const bool hasRectPerSlot =
      (list.rects != nullptr) && list.count == edge::TabLayoutSlotCount(helper);
  if (!hasRectPerSlot) {
    return;
  }
  int pushedDown = 0;
  for (size_t iIndex = 0; iIndex < list.count;) {
    const bool isPushedDown = pushedDown != 0;
    if (isPushedDown) {
      list.RectAt(iIndex).y += pushedDown;
    }
    const size_t length = SplitRunLength(list, iIndex);
    const bool isPiledSplit = length > static_cast<size_t>(kPairedMembers) &&
                              IsPiledUp(list, iIndex, length);
    if (!isPiledSplit) {
      iIndex += length;
      continue;
    }
    int rowLeft = list.RectAt(iIndex).x;
    int rowRight = rowLeft;
    for (size_t i = iIndex; i < iIndex + length; i++) {
      const Rect& rect = list.RectAt(i);
      rowLeft = std::min(rowLeft, rect.x);
      rowRight = std::max(rowRight, rect.x + rect.width);
    }
    const int rowHeight = list.RectAt(iIndex).height;
    const bool hasFollowingTab = iIndex + length < list.count;
    const int gap = hasFollowingTab
                        ? list.RectAt(iIndex + length).y -
                              (list.RectAt(iIndex).y + rowHeight) - pushedDown
                        : kDefaultRowGap;
    const int rowPitch = rowHeight + std::max(gap, 0);
    const tab_grid::TabGrid grid =
        GridOfSplit(list.TabAt(iIndex), length, rowRight - rowLeft);
    const int rows = static_cast<int>(grid.rowSizes.size());
    SpreadRun(list, iIndex, grid, rowLeft, rowRight, rowPitch);
    pushedDown += (rows - 1) * rowPitch;
    Log("[tabrows] spread a %zu-pane split over %d row(s), %d on the first",
        length, rows, grid.rowSizes.front());
    iIndex += length;
  }
}

// --- a split's tabs being dragged ---------------------------------------------

// EdgeTabDragContextImpl::CalculateBoundsForDraggedViews draws a dragged split
// as a pair too, and a grown split's later members each on a row of their own:
// they are spread over rows as the strip spreads them, at the pitch Edge put
// between its rows.
inline void SpreadDraggedSplit(void* views, void* bounds) {
  const size_t count = edge::DraggedViewCount(views);
  const bool isOneRectPerView = edge::RectVectorCount(bounds) == count;
  const bool isUnpaired =
      !isOneRectPerView || count <= static_cast<size_t>(kPairedMembers);
  if (isUnpaired) {
    return;
  }
  void* const* tabViews = edge::DraggedViews(views);
  const bool isSplitTab =
      edge::IsEdgeTabView(tabViews[0]) && edge::IsTabViewInSplit(tabViews[0]);
  if (!isSplitTab) {
    return;
  }
  for (size_t i = 1; i < count; i++) {
    const bool isSameSplit =
        edge::IsTabViewInSameSplit(tabViews[0], tabViews[i]);
    if (!isSameSplit) {
      return;
    }
  }
  const BoundsList list{nullptr, edge::RectVectorBegin(bounds), count};
  int rowLeft = list.RectAt(0).x;
  int rowRight = rowLeft;
  int top = list.RectAt(0).y;
  int rowPitch = 0;
  for (size_t i = 0; i < count; i++) {
    const Rect& rect = list.RectAt(i);
    rowLeft = std::min(rowLeft, rect.x);
    rowRight = std::max(rowRight, rect.x + rect.width);
    top = std::min(top, rect.y);
  }
  for (size_t i = 0; i < count; i++) {
    const int below = list.RectAt(i).y - top;
    const bool isNearerRow = below > 0 && (rowPitch == 0 || below < rowPitch);
    if (isNearerRow) {
      rowPitch = below;
    }
  }
  const int rowHeight = list.RectAt(0).height;
  const bool hasNoPitch = rowPitch == 0;
  if (hasNoPitch) {
    rowPitch = rowHeight + kDefaultRowGap;
  }
  list.RectAt(0).y = top;
  SpreadRun(list, 0, GridOfSplit(tabViews[0], count, rowRight - rowLeft),
            rowLeft, rowRight, rowPitch);
}

using DraggedBounds_t = void*(__fastcall*)(void*, void*, void*);
inline constinit DraggedBounds_t o_dragged_bounds = nullptr;
inline void* __fastcall h_dragged_bounds(void* context, void* bounds,
                                         void* views) {
  void* result = o_dragged_bounds(context, bounds, views);
  SpreadDraggedSplit(views, bounds);
  return result;
}

// TabStripLayoutHelper::CalculateIdealBounds(this, out, optional<int> width):
// fixed up before the helper stores the bounds or sizes the container from them.
using CalculateIdealBounds_t = void*(__fastcall*)(void*, void*, uint64_t);
inline constinit CalculateIdealBounds_t o_calculate_ideal_bounds = nullptr;
inline void* __fastcall h_calculate_ideal_bounds(void* helper, void* out,
                                                 uint64_t availableWidth) {
  void* result = o_calculate_ideal_bounds(helper, out, availableWidth);
  SpreadPiledSplits(helper, out);
  ApplyDetachPreview(helper, out);
  return result;
}

}  // namespace edgeplus::tabrows
