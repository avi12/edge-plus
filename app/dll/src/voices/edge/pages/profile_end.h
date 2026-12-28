// profile_end.h — the detour that closes our hidden pages (claude.ai,
// chatgpt.com) before their profile goes: an InPrivate window that closes, or
// Edge that quits. A page that outlives its browser context takes Edge down.
#pragma once
#include <array>
#include "edge/api/binding.h"
#include "edge/api/page/scripts.h"
#include "edge/offsets.h"
#include "voices/edge/online_voices.h"

namespace edgeplus::voices::service_pages {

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

}  // namespace edgeplus::voices::service_pages
