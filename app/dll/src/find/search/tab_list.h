// tab_list.h - a browser window's tabs by id, as the enhanced find reads them.
#pragma once
#include <string>
#include "core/address.h"
#include "edge/api/split/split_view.h"
#include "edge/api/tabs/tab_strip.h"

namespace edgeplus::tab_list {

inline std::string TabIdOf(void* contents) {
  return std::to_string(AddressOf(contents));
}

// Null if it was closed.
inline void* FindTab(void* mcv, const std::string& tabId) {
  void* tsm = edge::McvTabStripModel(mcv);
  const int count = tsm ? edge::TabCount(tsm) : 0;
  for (int i = 0; i < count; i++) {
    void* contents = edge::TabWebContentsAt(tsm, i);
    const bool isWantedTab =
        (contents != nullptr) && TabIdOf(contents) == tabId;
    if (isWantedTab) {
      return contents;
    }
  }
  return nullptr;
}

inline void* ActiveContents(void* mcv) {
  void* tsm = edge::McvTabStripModel(mcv);
  void* tab = tsm ? edge::ActiveTab(tsm) : nullptr;
  return tab ? edge::TabContents(tab) : nullptr;
}

}  // namespace edgeplus::tab_list
