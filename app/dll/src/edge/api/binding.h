// binding.h — the way into msedge.dll, under every other edge/api header:
// its load address, an offsets.h entry as an address, a typed callable or a
// hook switch, a patched code byte, a field of an Edge object, its vtable and
// whether memory is readable. offsets.h holds the raw numbers. On x64 the
// `__fastcall` tags are documentation, not behaviour.
#pragma once
#include <windows.h>
#include <algorithm>
#include <array>
#include <atomic>
#include <cstdint>
#include <cstring>
#include <span>
#include <type_traits>
#include <vector>
#include "core/address.h"
#include "MinHook.h"
#include "core/log.h"
#include "edge/resolve/placement/translation.h"

namespace edgeplus::edge {

// msedge.dll's load address, set once by Bind().
inline constinit uintptr_t g_base = 0;

inline bool Bind(HMODULE module) {
  g_base = AddressOf(module);
  return g_base != 0;
}

// Where offsets.h's `rva` is in the running msedge.dll (translation.h): itself on
// the pinned build, else wherever its signature found it. kUnresolved when it was
// not found or its feature stood down.
inline uintptr_t Rva(uintptr_t pinnedRva) {
  return translation::Translate(pinnedRva);
}

// The address of an entry of offsets.h; null when it has no place in this build.
inline void* At(uintptr_t pinnedRva) {
  const uintptr_t rva = Rva(pinnedRva);
  const bool isResolved = rva != translation::kUnresolved;
  return isResolved ? FromAddress<void*>(g_base + rva) : nullptr;
}

// A function of offsets.h as a typed pointer: where the running build has it,
// or, for an entry it could not place, a stub that does nothing and returns a
// zero value (null, false, 0). A feature with an unplaced entry stands down
// (resolve.h), so the stub runs only when code shared between features reaches
// an entry of one that stood down; it is logged once, never a crash.
template <class Function>
struct UnresolvedStub;

template <class Result, class... Arguments>
struct UnresolvedStub<Result(__fastcall*)(Arguments...)> {
  static Result __fastcall Call(Arguments...) {
    static std::atomic<bool> isLogged{false};
    const bool isAlreadyLogged = isLogged.exchange(true);
    if (!isAlreadyLogged) {
      Log("[skip] a call to an Edge function this build has no place for");
    }
    if constexpr (!std::is_void_v<Result>) {
      return Result{};
    }
  }
};

template <class Function>
inline Function Callable(uintptr_t pinnedRva) {
  void* address = At(pinnedRva);
  if (!address) {
    return &UnresolvedStub<Function>::Call;
  }
  return PointerCast<Function>(address);
}

// MH_EnableHook for one entry of offsets.h. Never pass it At()'s answer
// directly: null is MinHook's MH_ALL_HOOKS, so an entry this build could not
// place would switch every hook instead of none.
inline MH_STATUS EnableHookAt(uintptr_t pinnedRva) {
  void* target = At(pinnedRva);
  return target ? MH_EnableHook(target) : MH_ERROR_NOT_CREATED;
}

// One detour of a feature's hook set: the entry it replaces, the detour, and
// where MinHook puts the original.
struct HookSite {
  uintptr_t rva;
  void* detour;
  void** original;
};

// A detour whose signature is not its original's does not compile.
template <class Function>
inline HookSite HookAt(uintptr_t pinnedRva, Function* detour,
                       Function** original) {
  return {pinnedRva, PointerCast<void*>(detour), PointerCast<void**>(original)};
}

// Every function hooked for the split (hooks.h Install), as MinHook knows it:
// the split's switch turns these off and no other feature's
// (split/control/config_apply.h).
inline constinit std::vector<void*> g_splitHookTargets;

// Switches every hook of the set on; true when all of them are on.
inline bool EnableHooks(std::span<const HookSite> sites) {
  bool isEveryHookOn = true;
  for (const HookSite& site : sites) {
    const bool isHookOn = EnableHookAt(site.rva) == MH_OK;
    isEveryHookOn = isEveryHookOn && isHookOn;
  }
  return isEveryHookOn;
}

// Creates the feature's hooks, stopping at the first that fails, then switches
// them on; logs as `feature`.
inline bool InstallHooks(std::span<const HookSite> sites, const char* feature) {
  const bool isHooked = std::ranges::all_of(sites, [](const HookSite& site) {
    return MH_CreateHook(At(site.rva), site.detour, site.original) == MH_OK;
  });
  if (!isHooked) {
    Log("[err] %s hooks failed", feature);
    return false;
  }
  const bool isEnabled = EnableHooks(sites);
  Log("[ok] %s hooks installed (%d)", feature, static_cast<int>(isEnabled));
  return isEnabled;
}

inline constexpr uint8_t kNopOpcode = 0x90;
// SetWebContentsAtIndex's `cmp index, 2` becomes `cmp index, 0xff`.
inline constexpr uint8_t kLiftedIndexCap = 0xff;

// Overwrite the code at an entry of offsets.h with `replacement` (the safety
// patches on Edge's 2-pane CHECKs) and return the bytes that were there, for
// the log; all zero when the entry has no place in this build.
template <size_t ByteCount>
inline std::array<uint8_t, ByteCount> PatchCode(
    uintptr_t pinnedRva, const std::array<uint8_t, ByteCount>& replacement) {
  std::array<uint8_t, ByteCount> previousBytes{};
  void* address = At(pinnedRva);
  if (!address) {
    return previousBytes;
  }
  std::memcpy(previousBytes.data(), address, ByteCount);
  DWORD oldProtection = 0;
  if (VirtualProtect(address, ByteCount, PAGE_EXECUTE_READWRITE,
                     &oldProtection)) {
    std::memcpy(address, replacement.data(), ByteCount);
    VirtualProtect(address, ByteCount, oldProtection, &oldProtection);
    FlushInstructionCache(GetCurrentProcess(), address, ByteCount);
  }
  return previousBytes;
}

// Typed lvalue at object+offset. The one place raw pointer arithmetic on Edge
// objects lives; callers read/write fields by name via the Mcv*/Container*
// helpers of the other edge/api headers.
template <class T>
inline T& Field(void* object, uintptr_t offset) {
  return *FromAddress<T*>(AddressOf(object) + offset);
}
// The same field of an object we may only read.
template <class T>
inline const T& Field(const void* object, uintptr_t offset) {
  return *FromAddress<const T*>(AddressOf(object) + offset);
}

// The part of an Edge object at `offset`: a base or a member handed on whole.
inline void* SubobjectAt(void* object, uintptr_t offset) {
  return static_cast<uint8_t*>(object) + offset;
}
inline const void* SubobjectAt(const void* object, uintptr_t offset) {
  return static_cast<const uint8_t*>(object) + offset;
}

// The function in `object`'s vtable at `slotOffset`. offsets.h records a vtable
// slot as the byte offset the disassembly indexes it by, not as a slot number.
template <PointerType Function>
inline Function VirtualFunction(void* object, uintptr_t slotOffset) {
  return Field<Function>(Field<void*>(object, 0), slotOffset);
}

// Where `object`'s vtable sits in msedge.dll, to name its class from the PDB.
inline uintptr_t VtableRva(void* object) {
  return Field<uintptr_t>(object, 0) - g_base;
}

// Whether `object`'s vtable is one of `pinnedVtables` (offsets.h vftable
// entries; a class has one per base it overrides through).
inline bool HasVtable(void* object, std::span<const uintptr_t> pinnedVtables) {
  const uintptr_t vtable = VtableRva(object);
  return std::ranges::any_of(pinnedVtables, [vtable](uintptr_t pinnedVtable) {
    return vtable == Rva(pinnedVtable);
  });
}
inline bool HasVtable(void* object, uintptr_t pinnedVtable) {
  return HasVtable(object, std::span<const uintptr_t>(&pinnedVtable, 1));
}

inline bool IsReadable(const void* address, size_t size) {
  MEMORY_BASIC_INFORMATION info{};
  const bool isQueried = VirtualQuery(address, &info, sizeof(info)) != 0;
  const uint8_t* end = PointerCast<const uint8_t*>(address) + size;
  const uint8_t* regionEnd =
      PointerCast<const uint8_t*>(info.BaseAddress) + info.RegionSize;
  const bool isMapped = info.State == MEM_COMMIT &&
                        (info.Protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0;
  return isQueried && isMapped && end <= regionEnd;
}

}  // namespace edgeplus::edge
