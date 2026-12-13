// unplaced.h — the entries a port has not placed yet (the tool and the DLL read this list).
#pragma once
#include <cstdint>

// --- entries the port to 159.0.4402.55 has not placed yet (docs/re/port-4402-55.md) ---
// Their values above are still 157.0.4341.60's, so the build is not trusted with
// them: signatures.g.h marks each unplaced, the features that call one stand down,
// and edge::At gives null for it. Delete a name from here once it is found.
namespace edgeplus::edge155::unplaced {
inline constexpr uintptr_t kRvas[] = {
    0  // sentinel: no entry is unplaced, and an empty array does not compile
};
}  // namespace edgeplus::edge155::unplaced
