// split_members.h — an existing split's members: one added (the split is
// dissolved and re-created), one closed or left, and splits dissolved. UI
// thread only.
#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <span>
#include <vector>
#include "edge/api/split/split_model.h"
#include "edge/api/tabs/tab_strip.h"
#include "layout/state.h"
#include "split/split_data.h"
#include "split/split_create.h"

namespace edgeplus::split_data {

// Each tab's strip index once a dissolve has moved them; false if one is gone.
inline bool IndicesAfterDissolve(void* root, std::span<void* const> tabs,
                                 std::span<int, kMemberBufferSize> outIndices) {
  for (size_t i = 0; i < tabs.size(); i++) {
    outIndices[i] = edge::GetIndexOfTabRecursive(root, tabs[i]);
    const bool isLost = outIndices[i] < 0;
    if (isLost) {
      Log("[split] lost tab %zu of %zu after the dissolve", i, tabs.size());
      return false;
    }
  }
  return true;
}

// The tabs at `memberIndices` split again under a fresh id, as they were.
inline bool Resplit(void* tsm, std::span<int> memberIndices,
                    SplitSettings& settings) {
  uint8_t outId[16] = {};
  const bool isAdded =
      AddAsNewSplit(tsm, memberIndices, settings.visual, outId);
  if (isAdded) {
    RestoreLinkMode(tsm, outId, settings);
  }
  return isAdded;
}

// Add `newTab` (a TabModel*; null: a free background tab) to the active split,
// or make a 2-pane split if the active tab is not in one. Edge has no append
// (UpdateTabInSplit only replaces a member), so the split is dissolved and
// re-created under a fresh id with every old member plus the new tab, keeping
// its orientation and ratio.
inline bool GrowSplit(void* tsm, void* newTab = nullptr) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  const bool hasActiveTab =
      (tsm != nullptr) && (root != nullptr) && (active != nullptr);
  if (!hasActiveTab) {
    Log("[grow] tsm=%p root=%p active=%p", tsm, root, active);
    return false;
  }
  edge::OptionalSplitId split = edge::TabSplitId(active);
  if (!split.hasValue) {
    Log("[grow] active tab not split yet - creating a 2-pane split");
    if (newTab) {
      return CreateSplitWith(tsm, newTab, SplitLayout::kColumns, false);
    }
    return CreateSplitN(tsm, kMinSplitMembers);
  }

  const edge::SplitMembers members(tsm, split.token);
  const int memberCount = members.Count();
  const bool isGrowableCount =
      memberCount >= kMinSplitMembers && memberCount <= kMaxGrowMembers;
  if (!isGrowableCount) {
    Log("[grow] unexpected member count %d", memberCount);
    return false;
  }
  void* memberTabs[kMemberBufferSize];
  for (int i = 0; i < memberCount; i++) {
    memberTabs[i] = members.TabAt(i);
  }
  SplitSettings settings = ReadSettings(tsm, split.token);

  if (!newTab) {
    const int freeTabIndex = FindFreeTab(tsm, root, active);
    const bool hasFreeTab = freeTabIndex >= 0;
    if (!hasFreeTab) {
      Log("[grow] no free background tab to add");
      return false;
    }
    newTab = edge::GetTabAtIndexRecursive(root, freeTabIndex);
  }
  const bool isNewTabFree = IsFreeTab(newTab, active);
  if (!isNewTabFree) {
    Log("[grow] the new tab %p is not a free background tab", newTab);
    return false;
  }
  PlaceAfterMembers(
      tsm, root, std::span(memberTabs).first(static_cast<size_t>(memberCount)),
      newTab);

  // Dissolving moves tabs: every index is re-resolved after it.
  edge::RemoveSplitImpl(tsm, split.token, kTransactionalRemove);
  memberTabs[memberCount] = newTab;
  const int indexCount = memberCount + 1;
  int memberIndices[kMemberBufferSize];
  const bool hasEveryTab = IndicesAfterDissolve(
      root, std::span(memberTabs).first(static_cast<size_t>(indexCount)),
      memberIndices);
  if (!hasEveryTab) {
    return false;
  }
  // Past two panes the DLL lays them out; Edge faults building a split of
  // more than two members one above the other (AddToSplitImpl).
  SetLayout(settings.visual, SplitLayout::kColumns);
  const bool isAdded = Resplit(
      tsm, std::span(memberIndices).first(static_cast<size_t>(indexCount)),
      settings);
  Log("[grow] AddToSplitImpl n=%d anchor=%d %s (was %d members)", indexCount,
      memberIndices[0], isAdded ? "done" : "FAILED", memberCount);
  return isAdded;
}

inline int MemberShowing(void* tsm, void* root,
                         std::span<void* const> memberTabs,
                         const void* contents) {
  const int memberCount = static_cast<int>(memberTabs.size());
  for (int i = 0; i < memberCount; i++) {
    const int tabIndex = edge::GetIndexOfTabRecursive(root, memberTabs[i]);
    const bool isShowingContents =
        tabIndex >= 0 && edge::TabWebContentsAt(tsm, tabIndex) == contents;
    if (isShowingContents) {
      return i;
    }
  }
  return -1;
}

// The active split's pages in member order, the order the feeder gives the
// panes (member i in pane i). Returns how many were written; 0 when unsplit.
inline int ActiveSplitContents(void* tsm,
                               std::span<void*, kMemberBufferSize> out) {
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  if (!active) {
    return 0;
  }
  edge::OptionalSplitId split = edge::TabSplitId(active);
  if (!split.hasValue) {
    return 0;
  }
  const edge::SplitMembers members(tsm, split.token);
  const int count = std::min(members.Count(), kMemberBufferSize);
  for (int i = 0; i < count; i++) {
    out[i] = edge::TabContents(members.TabAt(i));
  }
  return count;
}

// What happens to the tab of the member that leaves a split.
enum class MemberFate : uint8_t {
  kClose,
  kKeepAsTab,
};

// Take the member showing `closingContents` out of the active split. Edge
// removes a member only by dissolving the whole split, so the rest are re-split
// under a fresh id with the same visual. Returns how many members remain (1: the
// split is gone), or 0 if nothing was done.
inline int CloseMember(void* tsm, const void* closingContents,
                       const void* activeContents,
                       MemberFate fate = MemberFate::kClose) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  const bool hasActiveTab =
      (tsm != nullptr) && (root != nullptr) && (active != nullptr);
  if (!hasActiveTab) {
    return 0;
  }
  edge::OptionalSplitId split = edge::TabSplitId(active);
  if (!split.hasValue) {
    return 0;
  }
  const edge::SplitMembers members(tsm, split.token);
  const int memberCount = members.Count();
  const bool isKnownSize =
      memberCount >= kMinSplitMembers && memberCount <= kMemberBufferSize;
  if (!isKnownSize) {
    Log("[close] unexpected member count %d", memberCount);
    return 0;
  }
  void* memberTabs[kMemberBufferSize];
  for (int i = 0; i < memberCount; i++) {
    memberTabs[i] = members.TabAt(i);
  }
  const std::span<void* const> liveMemberTabs =
      std::span(memberTabs).first(static_cast<size_t>(memberCount));
  const int closing = MemberShowing(tsm, root, liveMemberTabs, closingContents);
  const int activating =
      MemberShowing(tsm, root, liveMemberTabs, activeContents);
  const bool hasBothMembers =
      closing >= 0 && activating >= 0 && closing != activating;
  if (!hasBothMembers) {
    Log("[close] member not found (closing=%d activating=%d)", closing,
        activating);
    return 0;
  }
  SplitSettings settings = ReadSettings(tsm, split.token);

  edge::RemoveSplitImpl(tsm, split.token, kTransactionalRemove);
  const bool isClosing = fate == MemberFate::kClose;
  if (isClosing) {
    edge::CloseTabAt(tsm,
                     edge::GetIndexOfTabRecursive(root, memberTabs[closing]));
  }

  const int remaining = memberCount - 1;
  const bool isStillSplit = remaining >= kMinSplitMembers;
  if (isStillSplit) {
    void* remainingTabs[kMemberBufferSize];
    std::remove_copy(liveMemberTabs.begin(), liveMemberTabs.end(),
                     remainingTabs, memberTabs[closing]);
    int memberIndices[kMemberBufferSize];
    const size_t remainingCount = static_cast<size_t>(remaining);
    const bool isResplit =
        IndicesAfterDissolve(root,
                             std::span(remainingTabs).first(remainingCount),
                             memberIndices) &&
        Resplit(tsm, std::span(memberIndices).first(remainingCount), settings);
    if (!isResplit) {
      Log("[close] re-split of %d members FAILED", remaining);
      return 0;
    }
  }
  edge::ActivateTabAt(
      tsm, edge::GetIndexOfTabRecursive(root, memberTabs[activating]));
  Log("[close] closed member %d of %d; %d remain", closing, memberCount,
      remaining);
  return remaining;
}

// Every member becomes a standalone tab again; nothing is closed.
inline bool CollapseSplit(void* tsm) {
  void* active = tsm ? edge::ActiveTab(tsm) : nullptr;
  if (!active) {
    Log("[collapse] no active tab");
    return false;
  }
  edge::OptionalSplitId split = edge::TabSplitId(active);
  if (!split.hasValue) {
    Log("[collapse] active tab is not in a split");
    return false;
  }
  edge::RemoveSplitImpl(tsm, split.token, kTransactionalRemove);
  Log("[collapse] dissolved split; active tab fills the window");
  return true;
}

// Dissolve every split of more than two panes into standalone tabs, leaving
// Edge's own two-pane splits alone, so no grown split outlives the DLL and
// renders broken under stock Edge. Returns how many were dissolved.
inline int BreakUpGrownSplits(void* tsm) {
  void* root = tsm ? edge::RootCollection(tsm) : nullptr;
  if (!root) {
    return 0;
  }
  // Collect first, dissolve after: RemoveSplitImpl moves tabs.
  // By value: dissolving one split shifts tab indices, but never another's id.
  std::vector<SplitKey> grownSplits;
  const int tabCount = edge::TabCount(tsm);
  for (int i = 0; i < tabCount; i++) {
    void* tab = edge::GetTabAtIndexRecursive(root, i);
    edge::OptionalSplitId split = edge::TabSplitId(tab);
    if (!split.hasValue) {
      continue;
    }
    const SplitKey key = KeyOf(split.token);
    const bool isSeen =
        std::ranges::find(grownSplits, key) != grownSplits.end();
    if (isSeen) {
      continue;
    }
    const bool isGrownSplit =
        edge::SplitMembers(tsm, split.token).Count() > kMinSplitMembers;
    if (isGrownSplit) {
      grownSplits.push_back(key);
    }
  }
  for (SplitKey& key : grownSplits) {
    edge::RemoveSplitImpl(tsm, key.data(), kTransactionalRemove);
  }
  if (!grownSplits.empty()) {
    Log("[breakup] dissolved %zu grown split(s) into tabs", grownSplits.size());
  }
  return static_cast<int>(grownSplits.size());
}

}  // namespace edgeplus::split_data
