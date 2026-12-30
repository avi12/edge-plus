// in_flight.h — what of ours Edge may still be inside or call later: detours that
// are running and callbacks it holds. The DLL unloads once there is none of
// either, so no thread returns or jumps into freed code.
#pragma once
#include <windows.h>
#include <atomic>

namespace edgeplus::edge {

// What of ours Edge holds and may call: callbacks (callback.h), and objects it was
// given the address of (HeldByEdge).
inline constinit std::atomic<int> g_liveCallbacks{0};

// The first member of an object whose address Edge has: as long as it lives, the
// DLL stays.
struct HeldByEdge {
  HeldByEdge() {
    g_liveCallbacks++;
  }
  ~HeldByEdge() {
    g_liveCallbacks--;
  }
  HeldByEdge(const HeldByEdge&) = delete;
  HeldByEdge& operator=(const HeldByEdge&) = delete;
  HeldByEdge(HeldByEdge&&) = delete;
  HeldByEdge& operator=(HeldByEdge&&) = delete;
};

// Detours that count themselves while they run (RunningDetour): a hot one that a
// thread may be inside as the DLL unloads.
inline constinit std::atomic<int> g_runningDetours{0};

struct RunningDetour {
  RunningDetour() {
    g_runningDetours++;
  }
  ~RunningDetour() {
    g_runningDetours--;
  }
  RunningDetour(const RunningDetour&) = delete;
  RunningDetour& operator=(const RunningDetour&) = delete;
  RunningDetour(RunningDetour&&) = delete;
  RunningDetour& operator=(RunningDetour&&) = delete;
};

inline constexpr DWORD kDrainStepMs = 20;

// Whether `count` reached zero within `timeoutMs`.
[[nodiscard]] inline bool WaitForZero(const std::atomic<int>& count,
                                      DWORD timeoutMs) {
  for (DWORD iWaited = 0; iWaited < timeoutMs; iWaited += kDrainStepMs) {
    const bool hasNone = count == 0;
    if (hasNone) {
      return true;
    }
    Sleep(kDrainStepMs);
  }
  return count == 0;
}

// Whether Edge let go of everything of ours within `timeoutMs`.
[[nodiscard]] inline bool WaitForCallbacks(DWORD timeoutMs) {
  return WaitForZero(g_liveCallbacks, timeoutMs);
}

// Whether no counted detour is running within `timeoutMs`, the hooks being
// off. A step first: a thread MinHook let go of at a detour's first
// instruction has counted itself by then.
[[nodiscard]] inline bool WaitForRunningDetours(DWORD timeoutMs) {
  Sleep(kDrainStepMs);
  return WaitForZero(g_runningDetours, timeoutMs);
}

}  // namespace edgeplus::edge
