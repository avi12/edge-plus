// tabrows_bounds.h — one tab list layout pass's rects, and the run of slots a
// split holds in them.
#pragma once
#include <algorithm>
#include <cstddef>
#include "edge/api/tabs/tab_layout.h"
#include "edge/api/tabs/tab_objects.h"
#include "split/split_data.h"

namespace edgeplus::tabrows {

inline constexpr int kPairedMembers = split_data::kMinSplitMembers;
inline constexpr int kNoDetachPreview = -1;

// --- the ideal bounds of a split bigger than a pair -------------------------

// The gap between rows when nothing follows the split to measure it from.
inline constexpr int kDefaultRowGap = 4;

// One layout pass's rects; a slot that holds no tab has a null tab view.
struct BoundsList {
  void* helper = nullptr;
  Rect* rects = nullptr;
  size_t count = 0;

  [[nodiscard]] void* TabAt(size_t index) const {
    return edge::TabLayoutSlotTab(helper, index);
  }
  [[nodiscard]] Rect& RectAt(size_t index) const {
    return rects[index];
  }
};

inline bool Overlaps(const Rect& first, const Rect& second) {
  return first.x < second.x + second.width &&
         second.x < first.x + first.width &&
         first.y < second.y + second.height &&
         second.y < first.y + first.height;
}

// The left and right edges that slots [start, end) span between them.
struct RowSpan {
  int left = 0;
  int right = 0;
};
inline RowSpan SpanOf(const BoundsList& list, size_t start, size_t end) {
  RowSpan span{list.RectAt(start).x, list.RectAt(start).x};
  for (size_t i = start; i < end; i++) {
    const Rect& rect = list.RectAt(i);
    span.left = std::min(span.left, rect.x);
    span.right = std::max(span.right, rect.x + rect.width);
  }
  return span;
}

inline size_t SplitRunLength(const BoundsList& list, size_t start) {
  void* first = list.TabAt(start);
  const bool isSplitTab = (first != nullptr) && edge::IsTabViewInSplit(first);
  if (!isSplitTab) {
    return 1;
  }
  size_t length = 1;
  while (start + length < list.count) {
    void* next = list.TabAt(start + length);
    const bool isSameSplit =
        (next != nullptr) && edge::IsTabViewInSameSplit(first, next);
    if (!isSameSplit) {
      break;
    }
    length++;
  }
  return length;
}

inline bool IsPiledUp(const BoundsList& list, size_t start, size_t length) {
  for (size_t i = start; i < start + length; i++) {
    for (size_t j = i + 1; j < start + length; j++) {
      if (Overlaps(list.RectAt(i), list.RectAt(j))) {
        return true;
      }
    }
  }
  return false;
}

}  // namespace edgeplus::tabrows
