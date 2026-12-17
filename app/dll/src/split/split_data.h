// split_data.h — grow the native split's DATA MODEL by one member, the way Edge
// itself does it (RemoveSplitImpl + AddToSplitImpl, docs/re/split-grow-impl.md),
// so Edge feeds and controls every pane; split_view_detours.h renders them.
// UI thread only.
#pragma once
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <span>
#include "edge/api/binding.h"
#include "edge/api/split/split_model.h"
#include "edge/api/split/split_view.h"
#include "edge/api/tabs/tab_strip.h"

namespace edgeplus::split_data {

// Edge's CreateSplit rejects a member vector of size 1, so a split is at least
// two tabs.
inline constexpr int kMinSplitMembers = 2;
// The most members CreateSplitN builds, and the most a split may already have
// for GrowSplit to grow it.
inline constexpr int kMaxCreateMembers = 6;
inline constexpr int kMaxGrowMembers = 7;
inline constexpr int kMemberBufferSize = 8;
// SplitTabVisualData's ratio as Edge's own default ctor sets it.
inline constexpr double kEvenSplitRatio = 0.5;
inline constexpr int kStackScanSlots = 400;
inline constexpr int kMaxLoggedReturnAddresses = 14;

// RemoveSplitImpl's flag as Edge's UpdateTabInSplitImpl passes it: the
// transactional remove, every member back to a standalone tab.
inline constexpr int kTransactionalRemove = 1;

// AddToSplitImpl's last argument, forwarded to NotifySplitTabCreated: what its
// two Edge callers pass (docs/re/split-grow-impl.md).
enum class AddToSplitFlag : int {
  kNewSplit = 0,      // AddToNewSplit
  kRebuiltSplit = 1,  // UpdateTabInSplitImpl, re-adding under the same id
};

inline void LogFault(const char* primitive,
                     const EXCEPTION_POINTERS* exceptionInfo) {
  const auto faultAddress = reinterpret_cast<uintptr_t>(
      exceptionInfo->ExceptionRecord->ExceptionAddress);
  Log("[split] %s faulted code=0x%lx at rva 0x%llx", primitive,
      exceptionInfo->ExceptionRecord->ExceptionCode,
      static_cast<unsigned long long>(faultAddress - edge::g_base));
}

// A bad argument can int3/ud2 and kill the browser. No C++ objects here, so
// __try is legal.
inline bool SafeUpdateTabInSplit(void* tsm, void* splitMember, void* newTab,
                                 int type) {
  const EXCEPTION_POINTERS* exceptionInfo = nullptr;
  __try {
    edge::UpdateTabInSplit(tsm, splitMember, newTab, type);
    return true;
  } __except (exceptionInfo = GetExceptionInformation(),
              EXCEPTION_EXECUTE_HANDLER) {
    LogFault("UpdateTabInSplit", exceptionInfo);
    return false;
  }
}

inline bool SafeAddToSplit(void* tsm, void* outId, void* splitId,
                           edge::SplitIndexVec* indices, int anchor,
                           void* visual, AddToSplitFlag flag) {
  const EXCEPTION_POINTERS* exceptionInfo = nullptr;
  __try {
    edge::AddToSplitImpl(tsm, outId, splitId, indices, anchor, visual,
                         static_cast<int>(flag));
    return true;
  } __except (exceptionInfo = GetExceptionInformation(),
              EXCEPTION_EXECUTE_HANDLER) {
    LogFault("AddToSplitImpl", exceptionInfo);
    // Log the msedge.dll return addresses on the faulting stack, so the call
    // chain can be resolved offline.
    const uintptr_t moduleStart = edge::g_base;
    const uintptr_t moduleEnd = edge::g_base + 0x0c000000;
    const auto* stackSlots =
        reinterpret_cast<const uintptr_t*>(exceptionInfo->ContextRecord->Rsp);
    int loggedCount = 0;
    for (int i = 0;
         i < kStackScanSlots && loggedCount < kMaxLoggedReturnAddresses; i++) {
      const uintptr_t slotValue = stackSlots[i];
      const bool isInsideMsedge =
          slotValue >= moduleStart && slotValue < moduleEnd;
      if (isInsideMsedge) {
        Log("[split]   stack[%d] rva 0x%llx", i,
            static_cast<unsigned long long>(slotValue - edge::g_base));
        loggedCount++;
      }
    }
    return false;
  }
}

// AddToSplitImpl as a new split: the tabs at `memberIndices` (sorted here, as
// Edge wants them) under a fresh id, anchored on the first. The id it gets goes
// to `outId`.
inline bool AddAsNewSplit(void* tsm, std::span<int> memberIndices, void* visual,
                          void* outId) {
  std::sort(memberIndices.begin(), memberIndices.end());
  uint8_t splitId[16] = {};
  edge::CreateRandomToken(splitId);
  edge::SplitIndexVec splitIndices = edge::MakeIndexVec(memberIndices);
  return SafeAddToSplit(tsm, outId, splitId, &splitIndices,
                        memberIndices.front(), visual,
                        AddToSplitFlag::kNewSplit);
}

// SplitTabVisualData is 16 bytes, {int layout @+0, double ratio @+8}; zeroed
// with an even ratio it is what Edge's default ctor builds.
inline void SetEvenRatio(uint8_t* visual) {
  *reinterpret_cast<double*>(visual + 8) = kEvenSplitRatio;
}

// SplitTabLayout, the visual's layout and the split view's orientation
// (MCV_orientation): 0 lays the members side by side, any other value one
// above the other.
enum class SplitLayout : int32_t {
  kColumns = 0,
  kRows = 1,
};

inline void SetLayout(uint8_t* visual, SplitLayout layout) {
  *reinterpret_cast<int32_t*>(visual) = static_cast<int32_t>(layout);
}

// What a split keeps when it is re-created under a new id: its visual
// (orientation and ratio, handed to AddToSplitImpl) and Edge's per-split
// "open left links to the right" toggle, which a NEW split would take from a
// pref instead.
struct SplitSettings {
  uint8_t visual[16] = {};
  bool isLinkMode = false;
};

inline SplitSettings ReadSettings(void* tsm, void* splitToken) {
  SplitSettings settings;
  void* splitData = edge::GetSplitData(tsm, splitToken);
  if (!splitData) {
    SetEvenRatio(settings.visual);
    return settings;
  }
  // SplitTabData+8 is the live visual: keep its orientation and ratio.
  std::memcpy(settings.visual, reinterpret_cast<uint8_t*>(splitData) + 8,
              sizeof(settings.visual));
  settings.isLinkMode =
      edge::Field<bool>(splitData, edge155::off::SPLITDATA_link_mode);
  return settings;
}

inline void RestoreLinkMode(void* tsm, void* newSplitToken,
                            const SplitSettings& settings) {
  if (void* splitData = edge::GetSplitData(tsm, newSplitToken)) {
    edge::Field<bool>(splitData, edge155::off::SPLITDATA_link_mode) =
        settings.isLinkMode;
  }
}

inline bool IsLinkModeOn(void* tsm, void* splitTab) {
  edge::OptionalSplitId split = edge::TabSplitId(splitTab);
  void* splitData =
      split.hasValue ? edge::GetSplitData(tsm, split.token) : nullptr;
  return (splitData != nullptr) &&
         edge::Field<bool>(splitData, edge155::off::SPLITDATA_link_mode);
}

inline int MemberCountOf(void* tsm, void* tab) {
  edge::OptionalSplitId split = edge::TabSplitId(tab);
  return split.hasValue ? edge::SplitMembers(tsm, split.token).Count() : 0;
}

// `mcv` (null when unknown) shows a split of more than Edge's two panes.
inline bool IsGrownSplit(void* mcv) {
  return (mcv != nullptr) && edge::McvActiveSplitPanes(mcv) > kMinSplitMembers;
}

inline bool IsFreeTab(void* tab, void* active) {
  return (tab != nullptr) && tab != active && !edge::TabIsSplit(tab);
}

// Searches from the strip's tail; -1 when none.
inline int FindFreeTab(void* tsm, void* root, void* active) {
  const int tabCount = edge::TabCount(tsm);
  for (int i = tabCount - 1; i >= 0; i--) {
    void* tab = edge::GetTabAtIndexRecursive(root, i);
    if (IsFreeTab(tab, active)) {
      return i;
    }
  }
  return -1;
}

}  // namespace edgeplus::split_data
