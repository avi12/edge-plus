// tabrows_dump.h — a hit-test dump of the views under a point (channel
// kDumpTabRows). UI thread only.
#pragma once
#include <cstddef>
#include "edge/api/binding.h"
#include "edge/api/ui/views.h"
#include "core/log.h"

namespace edgeplus::tabrows {

// --- diagnostic: the views under a point -----------------------------------

inline constexpr int kMaxDepth = 64;
inline constexpr size_t kMaxChildrenListed = 12;
// The point probed by the dump: inside the first row of the vertical tab list.
inline constexpr int kProbeX = 60;
inline constexpr int kProbeY = 104;

// Logs each view's vtable (name it with tools/re/symbols.py), so the class that
// draws a row can be found without RTTI. `origin` is `view`'s parent's position.
inline void Walk(void* view, int depth, Point origin, Point probe, int* found) {
  const bool isTooDeep = depth > kMaxDepth;
  if (isTooDeep) {
    return;
  }
  const Rect bounds = edge::ViewBounds(view);
  const Point position{origin.x + bounds.x, origin.y + bounds.y};
  const bool isUnderProbe =
      probe.x >= position.x && probe.x < position.x + bounds.width &&
      probe.y >= position.y && probe.y < position.y + bounds.height;
  if (!isUnderProbe) {
    return;
  }
  const size_t count = edge::ViewChildCount(view);
  Log("[tabrows] depth %d view %p vtable %#llx at %d,%d %dx%d children %zu",
      depth, view, static_cast<unsigned long long>(edge::VtableRva(view)),
      position.x, position.y, bounds.width, bounds.height, count);
  (*found)++;
  const bool shouldListChildren = count >= 2 && count <= kMaxChildrenListed;
  for (size_t i = 0; shouldListChildren && i < count; i++) {
    void* child = edge::ViewChildAt(view, i);
    const Rect childBounds = edge::ViewBounds(child);
    Log("[tabrows]   child %zu vtable %#llx visible=%d at %d,%d %dx%d", i,
        static_cast<unsigned long long>(edge::VtableRva(child)),
        edge::ViewGetVisible(child) ? 1 : 0, childBounds.x, childBounds.y,
        childBounds.width, childBounds.height);
  }
  for (size_t i = 0; i < count; i++) {
    Walk(edge::ViewChildAt(view, i), depth + 1, position, probe, found);
  }
}

inline void Dump(void* anyView) {
  if (!anyView) {
    return;
  }
  int found = 0;
  Walk(edge::ViewRoot(anyView), 0, Point{0, 0}, Point{kProbeX, kProbeY},
       &found);
  Log("[tabrows] %d view(s) under %d,%d", found, kProbeX, kProbeY);
}

}  // namespace edgeplus::tabrows
