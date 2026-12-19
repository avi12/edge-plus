// Unit tests for menu_border_insets.h.
#include "check.h"
#include "chrome/menu/menu_border_insets.h"

namespace edgeplus::menu_border_insets {

using test::Check;

namespace {

void RunChecks() {
  const Insets menuAsEdgeSizesIt{0, 12, 28, 12};
  Check(WithRoomForTopLine(menuAsEdgeSizesIt) == Insets{1, 12, 28, 12},
        "a top with no room is given the line's pixel, the other sides stay");

  const Insets roomyTop{9, 12, 28, 12};
  Check(WithRoomForTopLine(roomyTop) == roomyTop,
        "a top that already has room keeps Edge's answer");

  const Insets exactlyOnePixel{1, 0, 0, 0};
  Check(WithRoomForTopLine(exactlyOnePixel) == exactlyOnePixel,
        "a top of exactly the line's thickness is left alone");

  const Insets negativeTop{-3, 4, 5, 6};
  Check(WithRoomForTopLine(negativeTop) == Insets{1, 4, 5, 6},
        "a negative top is raised to the line's pixel");

  const int toolbarBubbleArrow = 1;
  const int siteInfoBubbleArrow = 0;
  const int webCaptureToolbarArrow = 10;
  const int menuArrow = 16;
  struct Case {
    int arrow;
    bool isHungFromAnchor;
    const char* what;
  };
  const Case cases[] = {
      {toolbarBubbleArrow, true, "a bubble hung below a toolbar button"},
      {siteInfoBubbleArrow, true, "a bubble hung below the site-info icon"},
      {static_cast<int>(BubbleArrow::kTopCenter), true,
       "a bubble hung below its anchor's centre"},
      {webCaptureToolbarArrow, false, "a floating bubble"},
      {menuArrow, false, "a menu: top-level, submenu or context"},
  };
  for (const Case& each : cases) {
    Check(IsHangingBelowAnchor(each.arrow) == each.isHungFromAnchor, each.what);
    Check(WantsTopLine(each.arrow) != each.isHungFromAnchor, each.what);
  }
}

}  // namespace

}  // namespace edgeplus::menu_border_insets

int main() {
  return edgeplus::test::RunAll({&edgeplus::menu_border_insets::RunChecks});
}
