// tree_text.h — a pane tree as text and as a leaf order, for the layout tests'
// checks.
#pragma once
#include <cstddef>
#include <cstdio>
#include <string>
#include <vector>
#include "layout/tree/pane_layout.h"
#include "layout/tree/pane_tree.h"

namespace edgeplus::test {

// H[0(1) 1(1) V[2(1) 3(1)](1)] — axis, leaves and slot weights.
inline std::string Dump(const Node& node) {
  if (node.isLeaf) {
    return std::to_string(node.leaf);
  }
  std::string text = node.axis == Axis::kHorizontal ? "H[" : "V[";
  for (size_t i = 0; i < node.children.size(); i++) {
    char weightText[32];
    std::snprintf(weightText, sizeof(weightText), "(%.3g)", node.weights[i]);
    const bool hasPreviousChild = i > 0;
    if (hasPreviousChild) {
      text += " ";
    }
    text += Dump(node.children[i]) + weightText;
  }
  return text + "]";
}

// 0:[0,0,200,200] 1:[200,0,200,200] — each leaf's rect as x, y, width, height.
inline std::string Layout(const Node& root, int width, int height) {
  std::vector<LeafRect> leaves;
  LayoutTree(root, Rect{0, 0, width, height}, 0, leaves);
  std::string text;
  for (const LeafRect& leafRect : leaves) {
    char buffer[64];
    std::snprintf(buffer, sizeof(buffer), "%d:[%d,%d,%d,%d] ", leafRect.leaf,
                  leafRect.rect.x, leafRect.rect.y, leafRect.rect.width,
                  leafRect.rect.height);
    text += buffer;
  }
  return text;
}

inline std::vector<int> Order(const Node& root) {
  std::vector<int> order;
  CollectLeaves(root, order);
  return order;
}

}  // namespace edgeplus::test
