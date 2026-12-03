// split_create.h — a new split built from unsplit tabs, through Edge's own
// primitives (split_data.h). UI thread only.
#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <span>
#include "edge/api/split/split_model.h"
#include "edge/api/tabs/tab_strip.h"
#include "split/split_data.h"

namespace edgeplus::split_data {

// The active tab + one background tab: AddToNewSplit's size==1 branch adds the
// active tab itself.
inline bool CreateSplit(void* tsm) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  const bool hasActiveTab =
      (tsm != nullptr) && (root != nullptr) && (active != nullptr);
  if (!hasActiveTab) {
    Log("[create] tsm=%p root=%p active=%p", tsm, root, active);
    return false;
  }
  if (edge::TabIsSplit(active)) {
    Log("[create] active tab already in a split");
    return false;
  }
  const int freeTabIndex = FindFreeTab(tsm, root, active);
  const bool hasFreeTab = freeTabIndex >= 0;
  if (!hasFreeTab) {
    Log("[create] no free background tab");
    return false;
  }
  edge::SplitIndexVec splitIndices =
      edge::MakeIndexVec(std::span(&freeTabIndex, 1));
  uint8_t visual[16] = {};
  SetEvenRatio(visual);
  uint8_t outId[16] = {};
  edge::AddToNewSplit(tsm, outId, &splitIndices, visual);
  Log("[create] AddToNewSplit with bg tab %d", freeTabIndex);
  return true;
}

// Diagnostic: AddToSplitImpl directly with `requestedPanes` standalone tabs.
inline bool CreateSplitN(void* tsm, int requestedPanes) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  const bool canCreateSplit = (tsm != nullptr) && (root != nullptr) &&
                              (active != nullptr) && !edge::TabIsSplit(active);
  if (!canCreateSplit) {
    Log("[createN] bad state tsm=%p root=%p active=%p", tsm, root, active);
    return false;
  }
  const int targetPanes =
      std::clamp(requestedPanes, kMinSplitMembers, kMaxCreateMembers);
  const int tabCount = edge::TabCount(tsm);
  int memberIndices[kMemberBufferSize];
  int memberCount = 0;
  const int activeIndex = edge::GetIndexOfTabRecursive(root, active);
  const bool isActiveInStrip = activeIndex >= 0;
  if (isActiveInStrip) {
    memberIndices[memberCount] = activeIndex;
    memberCount++;
  }
  for (int i = 0; i < tabCount && memberCount < targetPanes; i++) {
    void* tab = edge::GetTabAtIndexRecursive(root, i);
    if (IsFreeTab(tab, active)) {
      memberIndices[memberCount] = i;
      memberCount++;
    }
  }
  const bool hasEnoughMembers = memberCount >= kMinSplitMembers;
  if (!hasEnoughMembers) {
    Log("[createN] not enough free tabs (%d)", memberCount);
    return false;
  }
  std::sort(memberIndices, memberIndices + memberCount);
  const int anchor = memberIndices[0];
  uint8_t splitId[16] = {};
  edge::CreateRandomToken(splitId);
  uint8_t visual[16] = {};
  SetEvenRatio(visual);
  uint8_t outId[16] = {};
  edge::SplitIndexVec splitIndices = edge::MakeIndexVec(
      std::span(memberIndices).first(static_cast<size_t>(memberCount)));
  Log("[createN] AddToSplitImpl n=%d anchor=%d idx=[%d,%d,%d]", memberCount,
      anchor, memberIndices[0], memberCount > 1 ? memberIndices[1] : -1,
      memberCount > 2 ? memberIndices[2] : -1);
  const bool isAdded =
      SafeAddToSplit(tsm, outId, splitId, &splitIndices, anchor, visual,
                     AddToSplitFlag::kNewSplit);
  Log("[createN] AddToSplitImpl %s (%d panes)", isAdded ? "done" : "FAILED",
      memberCount);
  // Even after a fault, log whether the data model got the split: tells a
  // data-model fault from a synchronous view-refresh fault.
  void* activeAfter = edge::ActiveTab(tsm);
  OptionalSplitId splitAfter = {};
  if (activeAfter) {
    edge::TabGetSplit(activeAfter, &splitAfter);
  }
  if (splitAfter.hasValue) {
    Log("[createN] post: data model split has %d members",
        edge::SplitMembers(tsm, splitAfter.token).Count());
  } else {
    Log("[createN] post: active tab not in a split");
  }
  return isAdded;
}

// Edge orders a split's members, and so the panes it feeds, by strip index, and
// a grown split's new pane is its last: so the new member must come last.
inline void PlaceAfterMembers(void* tsm, void* root,
                              std::span<void* const> memberTabs, void* newTab) {
  int lastMemberIndex = -1;
  for (void* memberTab : memberTabs) {
    lastMemberIndex = std::max(lastMemberIndex,
                               edge::GetIndexOfTabRecursive(root, memberTab));
  }
  const int newTabIndex = edge::GetIndexOfTabRecursive(root, newTab);
  const bool isFound = lastMemberIndex >= 0 && newTabIndex >= 0;
  if (!isFound) {
    return;
  }
  // Moving a tab from before the split shifts the members down by one.
  const int afterMembers =
      newTabIndex < lastMemberIndex ? lastMemberIndex : lastMemberIndex + 1;
  const bool isPlaced = newTabIndex == afterMembers;
  if (isPlaced) {
    return;
  }
  Log("[grow] moving the new tab %d -> %d (after the split)", newTabIndex,
      afterMembers);
  edge::MoveTabTo(tsm, newTabIndex, afterMembers);
}

// The unsplit active tab and `newTab` (null: a free background tab) as a new
// split laid out `layout`. Edge orders a split's members, and so its panes, by
// strip index: `isNewTabFirst` puts the new tab before the active one, on the
// left or on top.
inline bool CreateSplitWith(void* tsm, void* newTab, SplitLayout layout,
                            bool isNewTabFirst) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  const bool canCreateSplit =
      (root != nullptr) && (active != nullptr) && !edge::TabIsSplit(active);
  if (!canCreateSplit) {
    Log("[create] tsm=%p root=%p active=%p", tsm, root, active);
    return false;
  }
  if (!newTab) {
    newTab = edge::TabModelAt(tsm, FindFreeTab(tsm, root, active));
  }
  if (!IsFreeTab(newTab, active)) {
    Log("[create] the new tab %p is not a free background tab", newTab);
    return false;
  }
  const int newTabIndex = edge::GetIndexOfTabRecursive(root, newTab);
  const int activeIndex = edge::GetIndexOfTabRecursive(root, active);
  // Moving the new tab to the active tab's index puts it on the other side.
  const bool isOnWrongSide = (newTabIndex < activeIndex) != isNewTabFirst;
  if (isOnWrongSide) {
    edge::MoveTabTo(tsm, newTabIndex, activeIndex);
  }
  int memberIndices[kMinSplitMembers] = {
      edge::GetIndexOfTabRecursive(root, active),
      edge::GetIndexOfTabRecursive(root, newTab)};
  const bool hasBothMembers = memberIndices[0] >= 0 && memberIndices[1] >= 0;
  if (!hasBothMembers) {
    Log("[create] lost a tab after placing the new one");
    return false;
  }
  std::sort(std::begin(memberIndices), std::end(memberIndices));
  uint8_t splitId[16] = {};
  edge::CreateRandomToken(splitId);
  uint8_t visual[16] = {};
  SetEvenRatio(visual);
  SetLayout(visual, layout);
  uint8_t outId[16] = {};
  edge::SplitIndexVec splitIndices =
      edge::MakeIndexVec(std::span(memberIndices));
  const bool isAdded =
      SafeAddToSplit(tsm, outId, splitId, &splitIndices, memberIndices[0],
                     visual, AddToSplitFlag::kNewSplit);
  Log("[create] AddToSplitImpl [%d,%d] layout %d, new tab %s: %s",
      memberIndices[0], memberIndices[1], static_cast<int>(layout),
      isNewTabFirst ? "first" : "second", isAdded ? "done" : "FAILED");
  return isAdded;
}

}  // namespace edgeplus::split_data
