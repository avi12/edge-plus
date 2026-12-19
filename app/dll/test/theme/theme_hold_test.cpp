// Unit tests for theme_hold.h.
#include "check.h"
#include "theme/theme_hold.h"

namespace edgeplus::theme_hold {

using test::Check;

namespace {

constexpr std::string_view kHeld = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
constexpr std::string_view kOther = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

void RunChecks() {
  Check(ShouldKeepOff(kHeld, kHeld, false),
        "Edge making the held theme active is stopped");
  Check(!ShouldKeepOff(kHeld, kOther, false), "any other theme goes through");
  Check(!ShouldKeepOff(kHeld, kHeld, true),
        "Edge+ switching to the held theme itself is let through");
  Check(!ShouldKeepOff({}, kHeld, false),
        "with nothing held, nothing is stopped");
  Check(!ShouldKeepOff({}, {}, false), "an empty id is never held");
}

}  // namespace

}  // namespace edgeplus::theme_hold

int main() {
  return edgeplus::test::RunAll({&edgeplus::theme_hold::RunChecks});
}
