// Unit tests for geom.h.
#include <cstdio>
#include "edge/geom.h"

namespace edgeplus {

static_assert(Union(Rect{0, 0, 10, 10}, Rect{20, 5, 10, 10}) ==
                  Rect{0, 0, 30, 15},
              "the union spans both rects");
static_assert(Union(Rect{}, Rect{4, 4, 2, 2}) == Rect{4, 4, 2, 2},
              "an empty rect adds nothing");
static_assert(Union(Rect{4, 4, 2, 2}, Rect{}) == Rect{4, 4, 2, 2},
              "an empty rect adds nothing, either side");
static_assert(GrowVertically(Rect{0, 10, 5, 20}, 3) == Rect{0, 7, 5, 26},
              "growing reaches above and below, never sideways");
static_assert(Contains(GrowVertically(Rect{0, 10, 5, 20}, 3), Point{2, 8}) &&
                  !Contains(Rect{0, 10, 5, 20}, Point{2, 8}),
              "a point just above the rows is within reach");
static_assert(ChangeBetween(Rect{8, 170, 288, 389}, Rect{959, 169, 288, 390}) ==
                  Rect{951, -1, 0, 1},
              "a change says how far a rect moved and grew");
static_assert(Changed(Rect{8, 170, 288, 400},
                      ChangeBetween(Rect{8, 170, 288, 389},
                                    Rect{959, 169, 288, 390})) ==
                  Rect{959, 169, 288, 401},
              "a rect that grew keeps its place, and grows");

}  // namespace edgeplus

int main() {
  std::printf("OK: 7 checks passed\n");
  return 0;
}
