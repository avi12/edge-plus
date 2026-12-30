// profile_end.h — the detour by which what belongs to a profile ends before that
// does: what is asked of a service with its sign-in, and its lists of voices,
// whose id another profile may have later. An InPrivate window that closes stops
// what it says.
#pragma once
#include <array>
#include "edge/api/binding.h"
#include "edge/api/in_flight.h"
#include "edge/offsets.h"
#include "voices/edge/online_voices.h"

namespace edgeplus::voices::network {

using EndProfile_t = void(__fastcall*)(void*);
inline constinit EndProfile_t o_profile_destroyed = nullptr;

// `profile` is the content::BrowserContext, still whole. Edge can call it twice
// for one.
inline void __fastcall h_profile_destroyed(void* profile) {
  const edge::RunningDetour running;
  if (g_engine) {
    g_engine->EndProfile(profile);
  }
  o_profile_destroyed(profile);
}

inline std::array<edge::HookSite, 1> ProfileEndSites() {
  return {edge::HookAt(edge155::rva::Profile_MaybeSendDestroyedNotification,
                       h_profile_destroyed, &o_profile_destroyed)};
}

}  // namespace edgeplus::voices::network
