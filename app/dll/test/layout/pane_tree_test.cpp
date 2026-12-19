// Unit tests for pane_tree.h.
#include "check.h"
#include "layout/tree/pane_edits.h"
#include "layout/tree/pane_tree.h"

namespace edgeplus {

using test::Check;

namespace {

void RunChecks() {
  // Leaf count: what LiveTree compares against the panes it must tile.
  {
    Check(LeafCount(MakeLeaf(0)) == 1, "a leaf tiles one pane");
    Check(LeafCount(FlatTree(4, Axis::kHorizontal)) == 4,
          "a flat split tiles its count");
    Node tree = FlatTree(2, Axis::kHorizontal);
    SplitPane(tree, 1, Direction::kDown, 2);
    Check(LeafCount(tree) == 3, "a nested split counts every leaf");
  }

  {
    Node tree = MakeLeaf(0);
    SplitPane(tree, 0, Direction::kUp, 1);
    Pair pair;
    Check(ReadPair(tree, pair), "a pane added above makes a pair");
    Check(pair.axis == Axis::kVertical && pair.isSecondLeafFirst,
          "the new pane on top, one above the other");
  }

  {
    Node tree = MakeLeaf(0);
    SplitPane(tree, 0, Direction::kRight, 1);
    Pair pair;
    Check(ReadPair(tree, pair), "a pane added right makes a pair");
    Check(pair.axis == Axis::kHorizontal && !pair.isSecondLeafFirst,
          "the new pane second, side by side");
  }

  {
    const Node tree = FlatTree(3, Axis::kHorizontal);
    Pair pair;
    Check(!ReadPair(tree, pair), "three panes are no pair");
  }
}

}  // namespace

}  // namespace edgeplus

int main() {
  return edgeplus::test::RunAll({&edgeplus::RunChecks});
}
