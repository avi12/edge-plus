// split_members.h — an existing split's members: one added (the split is
// dissolved and re-created), one closed or left, and splits dissolved. UI
// thread only.
#pragma once
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <span>
#include <vector>
#include "edge/api/split/split_model.h"
#include "edge/api/tabs/tab_strip.h"
#include "split/split_data.h"
#include "split/split_create.h"

namespace edgeplus::split_data {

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
  OptionalSplitId split = {};
  edge::TabGetSplit(active, &split);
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
  const SplitSettings settings = ReadSettings(tsm, split.token);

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
  int memberIndices[kMemberBufferSize + 1];
  int indexCount = 0;
  for (int i = 0; i < memberCount; i++) {
    const int memberIndex = edge::GetIndexOfTabRecursive(root, memberTabs[i]);
    const bool isMemberFound = memberIndex >= 0;
    if (!isMemberFound) {
      Log("[grow] lost member %d after remove", i);
      return false;
    }
    memberIndices[indexCount] = memberIndex;
    indexCount++;
  }
  const int newTabIndex = edge::GetIndexOfTabRecursive(root, newTab);
  const bool isNewTabFound = newTabIndex >= 0;
  if (!isNewTabFound) {
    Log("[grow] lost new tab after remove");
    return false;
  }
  memberIndices[indexCount] = newTabIndex;
  indexCount++;
  std::sort(memberIndices, memberIndices + indexCount);
  const int anchor = memberIndices[0];
  uint8_t splitId[16] = {};
  edge::CreateRandomToken(splitId);
  uint8_t outId[16] = {};
  edge::SplitIndexVec splitIndices = edge::MakeIndexVec(
      std::span(memberIndices).first(static_cast<size_t>(indexCount)));
  Log("[grow] AddToSplitImpl n=%d anchor=%d (was %d members)", indexCount,
      anchor, memberCount);
  uint8_t visual[16] = {};
  std::memcpy(visual, settings.visual, sizeof(visual));
  // Past two panes the DLL lays them out; Edge faults building a split of
  // more than two members one above the other (AddToSplitImpl).
  SetLayout(visual, SplitLayout::kColumns);
  const bool isAdded =
      SafeAddToSplit(tsm, outId, splitId, &splitIndices, anchor, visual,
                     AddToSplitFlag::kNewSplit);
  if (isAdded) {
    RestoreLinkMode(tsm, outId, settings);
  }
  Log("[grow] AddToSplitImpl %s (now %d panes)", isAdded ? "done" : "FAILED",
      indexCount);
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
  OptionalSplitId split = {};
  edge::TabGetSplit(active, &split);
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
  OptionalSplitId split = {};
  edge::TabGetSplit(active, &split);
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
  const SplitSettings settings = ReadSettings(tsm, split.token);

  edge::RemoveSplitImpl(tsm, split.token, kTransactionalRemove);
  const bool isClosing = fate == MemberFate::kClose;
  if (isClosing) {
    edge::CloseTabAt(tsm,
                     edge::GetIndexOfTabRecursive(root, memberTabs[closing]));
  }

  const int remaining = memberCount - 1;
  const bool isStillSplit = remaining >= kMinSplitMembers;
  if (isStillSplit) {
    int memberIndices[kMemberBufferSize];
    int indexCount = 0;
    for (int i = 0; i < memberCount; i++) {
      const bool isClosingMember = i == closing;
      if (isClosingMember) {
        continue;
      }
      const int memberIndex = edge::GetIndexOfTabRecursive(root, memberTabs[i]);
      const bool isNotMember = memberIndex < 0;
      if (isNotMember) {
        Log("[close] lost member %d after the close", i);
        return 0;
      }
      memberIndices[indexCount] = memberIndex;
      indexCount++;
    }
    std::sort(memberIndices, memberIndices + indexCount);
    uint8_t splitId[16] = {};
    edge::CreateRandomToken(splitId);
    uint8_t outId[16] = {};
    edge::SplitIndexVec splitIndices = edge::MakeIndexVec(
        std::span(memberIndices).first(static_cast<size_t>(indexCount)));
    uint8_t visual[16] = {};
    std::memcpy(visual, settings.visual, sizeof(visual));
    const bool isResplit =
        SafeAddToSplit(tsm, outId, splitId, &splitIndices, memberIndices[0],
                       visual, AddToSplitFlag::kNewSplit);
    if (!isResplit) {
      Log("[close] re-split of %d members FAILED", indexCount);
      return 0;
    }
    RestoreLinkMode(tsm, outId, settings);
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
  OptionalSplitId split = {};
  edge::TabGetSplit(active, &split);
  if (!split.hasValue) {
    Log("[collapse] active tab is not in a split");
    return false;
  }
  edge::RemoveSplitImpl(tsm, split.token, kTransactionalRemove);
  Log("[collapse] dissolved split; active tab fills the window");
  return true;
}

// By value, so splits can be collected before any is dissolved: dissolving one
// shifts tab indices, but never another's id.
struct SplitToken {
  uint8_t bytes[16];
};

inline bool IsSameToken(const SplitToken& token, const uint8_t* other) {
  return std::memcmp(token.bytes, other, sizeof(token.bytes)) == 0;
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
  std::vector<SplitToken> grownSplits;
  const int tabCount = edge::TabCount(tsm);
  for (int i = 0; i < tabCount; i++) {
    void* tab = edge::GetTabAtIndexRecursive(root, i);
    OptionalSplitId split = {};
    edge::TabGetSplit(tab, &split);
    if (!split.hasValue) {
      continue;
    }
    const bool isSeen = std::any_of(grownSplits.begin(), grownSplits.end(),
                                    [&](const SplitToken& seen) {
                                      return IsSameToken(seen, split.token);
                                    });
    if (isSeen) {
      continue;
    }
    const bool isGrownSplit =
        edge::SplitMembers(tsm, split.token).Count() > kMinSplitMembers;
    if (isGrownSplit) {
      SplitToken token = {};
      std::memcpy(token.bytes, split.token, sizeof(token.bytes));
      grownSplits.push_back(token);
    }
  }
  for (SplitToken& token : grownSplits) {
    edge::RemoveSplitImpl(tsm, token.bytes, kTransactionalRemove);
  }
  if (!grownSplits.empty()) {
    Log("[breakup] dissolved %zu grown split(s) into tabs", grownSplits.size());
  }
  return static_cast<int>(grownSplits.size());
}

}  // namespace edgeplus::split_data
