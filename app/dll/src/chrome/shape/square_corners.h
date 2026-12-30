// square_corners.h — the Cyberpunk skin squares Edge's dialog buttons and the
// bar that says things under the toolbar (an InfoBarView, "... started debugging
// this browser"). Edge asks its layout provider for a corner's radius by what is
// being drawn, so the skin answers for those two; the outline around the bars is
// the one shape that does not ask it, and is squared as tab_shape.h squares a
// tab's. What is on screen already changes when Edge next draws it anew.
// UI thread.
#pragma once
#include <intrin.h>
#include "chrome/tabs/tab_shape.h"
#include "edge/api/binding.h"
#include "edge/geom.h"
#include "edge/offsets.h"

namespace edgeplus::square_corners {

// views::ShapeContextTokens: only those the skin squares.
enum class CornerOf : int {
  kButton = 2,
  kInfoBar = 27,
};

[[nodiscard]] constexpr bool IsSquared(CornerOf corner) noexcept {
  return corner == CornerOf::kButton || corner == CornerOf::kInfoBar;
}

using GetCornerRadius_t = int(__fastcall*)(void*, CornerOf, const Size*);
inline constinit GetCornerRadius_t o_get_corner_radius = nullptr;

inline int __fastcall h_get_corner_radius(void* layoutProvider, CornerOf corner,
                                          const Size* size) {
  const bool isSquare = tab_shape::g_isCyberpunkSkinOn && IsSquared(corner);
  return isSquare ? 0 : o_get_corner_radius(layoutProvider, corner, size);
}

}  // namespace edgeplus::square_corners
