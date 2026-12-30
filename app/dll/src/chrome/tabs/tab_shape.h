// tab_shape.h — the tab's outline under the Cyberpunk skin: a plain rectangle,
// the Cyberpunk kit's tab control (controls.css .c-tabs); a horizontal tab
// loses its flared feet. Edge outlines a tab (fill, hover, press, the selected
// tab's frame) in EdgeTabStyleViews::GetPath, as one rounded rectangle for a
// vertical tab and four arcs for a horizontal one; squaring the outline shapes
// the tab in whatever colour Edge paints it, so nothing is painted over the
// fill except a split group's (SplitTabView::OnPaint). The same outline,
// through GetPath, is what the horizontal strip's drop shadow follows. UI
// thread only.
#pragma once
#include <windows.h>
#include <intrin.h>
#include <utility>
#include "edge/api/binding.h"
#include "edge/api/ui/canvas.h"
#include "edge/api/tabs/tab_objects.h"
#include "edge/api/ui/views.h"
#include "edge/geom.h"
#include "layout/state.h"
#include "chrome/tabs/tab_edge.h"

namespace edgeplus::tab_shape {

// The Cyberpunk skin's switch: this outline, and the selected tab's frame and
// colours (cyberpunk_skin.h).
inline constinit bool g_isCyberpunkSkinOn = false;

// The tab GetPath is outlining right now, so the Skia calls it makes can be told
// from every other.
inline constinit void* g_outlinedTab = nullptr;

using GetPath_t = void*(__fastcall*)(void*, void*, int, float, const int*);
inline constinit GetPath_t o_get_path = nullptr;

// Whether GetPath is outlining the active tab for the horizontal strip's drop
// shadow, which then outlines it as a tab of its own (h_is_left_split_tab,
// h_is_right_split_tab).
inline constinit bool g_isOutliningShadow = false;

// Also the drop shadow (EdgeTabStrip::UpdateDropShadow). Edge shadows the
// active tab's split as one outline: the active tab's open outline, the seam
// side left off, extended by its split neighbour's (TabStrip::GetTabsInSplit,
// one neighbour only), which in a split grown past two draws a stray diagonal
// across both tabs. Only the focused pane's tab paints as active, so only it is
// shadowed: the neighbour's outline comes back empty and the active tab's is
// a whole tab's, which Edge closes.
inline void* __fastcall h_get_path(void* styleViews, void* outPath,
                                   int pathType, float scale,
                                   const int* isUnscaled) {
  const void* caller = _ReturnAddress();
  const bool isSplitNeighbourShadow =
      SplitActive() &&
      caller ==
          edge::At(edge155::rva::
                       EdgeTabStrip_UpdateDropShadow_splitMemberPath_return);
  if (isSplitNeighbourShadow) {
    return edge::ConstructEmptyPath(outPath);
  }
  g_isOutliningShadow =
      SplitActive() &&
      caller ==
          edge::At(
              edge155::rva::EdgeTabStrip_UpdateDropShadow_activeTabPath_return);
  g_outlinedTab =
      g_isCyberpunkSkinOn ? edge::TabViewOfStyleViews(styleViews) : nullptr;
  void* result = o_get_path(styleViews, outPath, pathType, scale, isUnscaled);
  g_outlinedTab = nullptr;
  g_isOutliningShadow = false;
  return result;
}

// EdgeTabStyleViews::IsLeftSplitTab / IsRightSplitTab(Tab*): whether GetPath
// outlines a tab as its split's first member (no trailing arc, a square right
// side) or a later one (no leading foot). Neither while it outlines the
// shadowed tab; and while we shape the outline no tab takes the first member's
// square-sided branch, since every member comes out square anyway.
using IsSplitSide_t = bool(__fastcall*)(void*);
inline constinit IsSplitSide_t o_is_left_split_tab = nullptr;
inline constinit IsSplitSide_t o_is_right_split_tab = nullptr;

inline bool __fastcall h_is_left_split_tab(void* tabObject) {
  const bool isOwnOutline = g_isOutliningShadow || (g_outlinedTab != nullptr);
  if (isOwnOutline) {
    return false;
  }
  return o_is_left_split_tab(tabObject);
}

inline bool __fastcall h_is_right_split_tab(void* tabObject) {
  if (g_isOutliningShadow) {
    return false;
  }
  return o_is_right_split_tab(tabObject);
}

using SetRectXY_t = void(__fastcall*)(void*, const void*, float, float);
inline constinit SetRectXY_t o_set_rect_xy = nullptr;

// SkRRect::setRectXY, for the calls that build a vertical tab's outline and the
// one around the info bars: the bounds are Edge's, every corner square.
inline void __fastcall h_set_rect_xy(void* roundedRect, const void* skRect,
                                     float radiusX, float radiusY) {
  const bool isTabOutline =
      (g_outlinedTab != nullptr) &&
      _ReturnAddress() ==
          edge::At(edge155::rva::EdgeTabStyleViews_GetPath_setRectXY_return);
  const bool isInfoBarOutline =
      g_isCyberpunkSkinOn &&
      _ReturnAddress() ==
          edge::At(edge155::rva::
                       InfoBarContainerView_OnPaintBorder_setRectXY_return);
  const bool isSquared = isTabOutline || isInfoBarOutline;
  if (!isSquared) {
    o_set_rect_xy(roundedRect, skRect, radiusX, radiusY);
    return;
  }
  edge::SetRoundedRectRadii(roundedRect, skRect, tab_edge::CornerRadii{});
}

using ArcTo_t = void*(__fastcall*)(void*, uint64_t, float, int, uint8_t,
                                   uint64_t);
inline constinit ArcTo_t o_arc_to = nullptr;

// The four arcs of a horizontal tab's outline in EdgeTabStyleViews::GetPath, in
// the order it draws them (offsets.h), told apart by their return address.
enum class OutlineArc {
  kNone,
  kLeftFoot,
  kTopLeft,
  kTopRight,
  kRightFoot,
  kBottomRight
};

inline OutlineArc ArcOfCaller(const void* caller) {
  const std::pair<uintptr_t, OutlineArc> arcs[] = {
      {edge155::rva::EdgeTabStyleViews_GetPath_leftFoot_return,
       OutlineArc::kLeftFoot},
      {edge155::rva::EdgeTabStyleViews_GetPath_topLeftArc_return,
       OutlineArc::kTopLeft},
      {edge155::rva::EdgeTabStyleViews_GetPath_topRightArc_return,
       OutlineArc::kTopRight},
      {edge155::rva::EdgeTabStyleViews_GetPath_rightFoot_return,
       OutlineArc::kRightFoot},
      {edge155::rva::EdgeTabStyleViews_GetPath_bottomRightArc_return,
       OutlineArc::kBottomRight}};
  for (const auto& [rva, arc] : arcs) {
    const bool isFromCaller = caller == edge::At(rva);
    if (isFromCaller) {
      return arc;
    }
  }
  return OutlineArc::kNone;
}

// SkPath::arcTo, for the calls in GetPath that round a horizontal tab's
// outline. With no radius an arc is a straight line to its end, so moving each
// end to its corner squares it: the flared feet end level with the tab's bottom
// and every corner meets both its sides. Every point is relative to where
// Edge's own arc ends. A right-to-left UI needs nothing more: GetPath builds
// the same outline left to right whatever the direction and Edge flips the
// canvas it paints on.
inline void* __fastcall h_arc_to(void* path, uint64_t radii, float rotation,
                                 int arcSize, uint8_t direction, uint64_t end) {
  const OutlineArc corner =
      g_outlinedTab ? ArcOfCaller(_ReturnAddress()) : OutlineArc::kNone;
  const bool isOutlineArc = corner != OutlineArc::kNone;
  if (!isOutlineArc) {
    return o_arc_to(path, radii, rotation, arcSize, direction, end);
  }
  const PointF radius = UnpackPoint(radii);
  PointF target = UnpackPoint(end);
  switch (corner) {
    case OutlineArc::kLeftFoot:
      // The arc ends on the left side, one radius above the bottom.
      target.y += radius.y;
      break;
    case OutlineArc::kTopLeft:
      // The arc ends on the top, one radius in from the left side.
      target.x -= radius.x;
      break;
    case OutlineArc::kTopRight:
      // The arc ends on the right side, one radius below the top.
      target.y -= radius.y;
      break;
    case OutlineArc::kRightFoot:
      // The foot flares one radius out past the right side.
      target.x -= radius.x;
      break;
    case OutlineArc::kBottomRight:
      // The arc ends one radius in from the right side.
      target.x += radius.x;
      break;
    case OutlineArc::kNone:
      break;
  }
  return o_arc_to(path, PackPoint(PointF{}), rotation, arcSize, direction,
                  PackPoint(target));
}

using DrawRoundRect_t = void(__fastcall*)(void*, const Rect*, int, const void*);
inline constinit DrawRoundRect_t o_draw_round_rect = nullptr;

// Canvas::DrawRoundRect, for the one call that paints a split group's rounded
// fill (SplitTabView::OnPaint): the same paint then goes over the leading
// corners it rounded.
inline void __fastcall h_draw_round_rect(void* canvas, const Rect* rect,
                                         int radius, const void* flags) {
  const bool isSplitGroupFill =
      g_isCyberpunkSkinOn &&
      _ReturnAddress() ==
          edge::At(edge155::rva::SplitTabView_OnPaint_DrawRoundRect_return);
  o_draw_round_rect(canvas, rect, radius, flags);
  if (isSplitGroupFill) {
    const tab_edge::Side leading =
        tab_edge::LeadingSide(edge::IsUiRightToLeft());
    edge::CanvasDrawRect(canvas, tab_edge::LeadingStrip(*rect, leading, radius),
                         flags);
  }
}

}  // namespace edgeplus::tab_shape
